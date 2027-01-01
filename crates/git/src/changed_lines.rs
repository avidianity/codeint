use std::collections::{BTreeMap, BTreeSet};

use crate::{GitError, RenameMap, Snapshot};

#[cfg(test)]
mod tests;

const MAX_MYERS_EDIT_DISTANCE: usize = 2048;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct LineRange {
    pub start: u32,
    pub end: u32,
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct BaseFileEdits {
    pub changed_lines: Vec<LineRange>,
    pub insertions_after: Vec<u32>,
}

impl BaseFileEdits {
    fn is_empty(&self) -> bool {
        self.changed_lines.is_empty() && self.insertions_after.is_empty()
    }
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct BaseDiffEdits {
    pub edited_files: BTreeMap<String, BaseFileEdits>,
    pub deleted_files: BTreeSet<String>,
}

impl Snapshot {
    pub fn changed_line_ranges_from(
        &self,
        base: &Snapshot,
        excluded_paths: &BTreeSet<String>,
    ) -> Result<BTreeMap<String, Vec<LineRange>>, GitError> {
        let mut ranges_by_path = BTreeMap::new();
        for path in self.changed_files_from(base)? {
            if excluded_paths.contains(path.as_str()) {
                continue;
            }
            let head_bytes = self.read(&path)?;
            let ranges = if base.contains_file(&path) {
                let base_bytes = base.read(&path)?;
                changed_line_ranges(&base_bytes, &head_bytes)
            } else {
                whole_file_line_range(&head_bytes)
            };
            if !ranges.is_empty() {
                ranges_by_path.insert(path.as_str().to_owned(), ranges);
            }
        }
        Ok(ranges_by_path)
    }

    pub fn base_diff_edits_from(
        &self,
        base: &Snapshot,
        renames: &RenameMap,
    ) -> Result<BaseDiffEdits, GitError> {
        let mut edits = BaseDiffEdits::default();
        for base_path in base.files() {
            let head_path = renames
                .new_path_for(base_path)
                .or_else(|| self.contains_file(base_path).then_some(base_path));
            let Some(head_path) = head_path else {
                edits.deleted_files.insert(base_path.as_str().to_owned());
                continue;
            };
            let base_bytes = base.read(base_path)?;
            let head_bytes = self.read(head_path)?;
            if base_bytes == head_bytes {
                continue;
            }
            let file_edits = base_file_edits(&base_bytes, &head_bytes);
            if !file_edits.is_empty() {
                edits
                    .edited_files
                    .insert(base_path.as_str().to_owned(), file_edits);
            }
        }
        Ok(edits)
    }
}

pub(crate) fn base_file_edits(base_bytes: &[u8], head_bytes: &[u8]) -> BaseFileEdits {
    let old_lines = split_lines(base_bytes);
    let new_lines = split_lines(head_bytes);
    let (prefix, old_mid, new_mid) = trim_common_edges(&old_lines, &new_lines);
    if old_mid.is_empty() && new_mid.is_empty() {
        return BaseFileEdits::default();
    }
    if old_mid.is_empty() {
        let insertions_after = u32::try_from(prefix)
            .ok()
            .filter(|&line| line > 0)
            .into_iter()
            .collect();
        return BaseFileEdits {
            changed_lines: Vec::new(),
            insertions_after,
        };
    }
    if new_mid.is_empty() {
        return BaseFileEdits {
            changed_lines: range_from_bounds(prefix + 1, prefix + old_mid.len()),
            insertions_after: Vec::new(),
        };
    }
    match myers_trace(old_mid, new_mid) {
        Some((trace, offset)) => {
            backtrack_base_edits(&trace, old_mid.len(), new_mid.len(), offset, prefix)
        }
        None => BaseFileEdits {
            changed_lines: range_from_bounds(prefix + 1, prefix + old_mid.len()),
            insertions_after: Vec::new(),
        },
    }
}

pub fn changed_line_ranges(base_bytes: &[u8], head_bytes: &[u8]) -> Vec<LineRange> {
    let old_lines = split_lines(base_bytes);
    let new_lines = split_lines(head_bytes);
    let (prefix, old_mid, new_mid) = trim_common_edges(&old_lines, &new_lines);
    if new_mid.is_empty() {
        return Vec::new();
    }
    if old_mid.is_empty() {
        return range_from_bounds(prefix + 1, prefix + new_mid.len());
    }
    match myers_trace(old_mid, new_mid) {
        Some((trace, offset)) => {
            let lines =
                backtrack_inserted_lines(&trace, old_mid.len(), new_mid.len(), offset, prefix);
            collapse_line_numbers(&lines)
        }
        None => range_from_bounds(prefix + 1, prefix + new_mid.len()),
    }
}

pub fn matched_base_lines(base_bytes: &[u8], head_bytes: &[u8]) -> Vec<Option<u32>> {
    let old_lines = split_lines(base_bytes);
    let new_lines = split_lines(head_bytes);
    let mut matched = vec![None; new_lines.len()];
    let (prefix, old_mid, new_mid) = trim_common_edges(&old_lines, &new_lines);
    for (idx, slot) in matched.iter_mut().enumerate().take(prefix) {
        *slot = u32::try_from(idx + 1).ok();
    }
    let suffix = new_lines.len() - prefix - new_mid.len();
    for offset_idx in 0..suffix {
        let head_idx = prefix + new_mid.len() + offset_idx;
        let base_line = prefix + old_mid.len() + offset_idx + 1;
        matched[head_idx] = u32::try_from(base_line).ok();
    }
    if !old_mid.is_empty()
        && !new_mid.is_empty()
        && let Some((trace, offset)) = myers_trace(old_mid, new_mid)
    {
        fill_matched_snakes(
            &trace,
            old_mid.len(),
            new_mid.len(),
            offset,
            prefix,
            &mut matched,
        );
    }
    matched
}

fn fill_matched_snakes(
    trace: &[Vec<usize>],
    n: usize,
    m: usize,
    offset: isize,
    prefix: usize,
    matched: &mut [Option<u32>],
) {
    let mut x = n;
    let mut y = m;
    for (d, v) in trace.iter().enumerate().rev() {
        if d == 0 {
            break;
        }
        let (prev_x, prev_y) = myers_prev_point(v, d as isize, offset, x, y);
        while x > prev_x && y > prev_y {
            x -= 1;
            y -= 1;
            matched[prefix + y] = u32::try_from(prefix + x + 1).ok();
        }
        x = prev_x;
        y = prev_y;
    }
    while x > 0 && y > 0 {
        x -= 1;
        y -= 1;
        matched[prefix + y] = u32::try_from(prefix + x + 1).ok();
    }
}

fn trim_common_edges<'a>(
    old_lines: &'a [&'a [u8]],
    new_lines: &'a [&'a [u8]],
) -> (usize, &'a [&'a [u8]], &'a [&'a [u8]]) {
    let prefix = old_lines
        .iter()
        .zip(new_lines)
        .take_while(|(left, right)| left == right)
        .count();
    let old_tail = &old_lines[prefix..];
    let new_tail = &new_lines[prefix..];
    let suffix = old_tail
        .iter()
        .rev()
        .zip(new_tail.iter().rev())
        .take_while(|(left, right)| left == right)
        .count();
    (
        prefix,
        &old_tail[..old_tail.len() - suffix],
        &new_tail[..new_tail.len() - suffix],
    )
}

fn whole_file_line_range(bytes: &[u8]) -> Vec<LineRange> {
    let count = split_lines(bytes).len();
    if count == 0 {
        Vec::new()
    } else {
        range_from_bounds(1, count)
    }
}

fn split_lines(bytes: &[u8]) -> Vec<&[u8]> {
    if bytes.is_empty() {
        return Vec::new();
    }
    let mut lines: Vec<&[u8]> = bytes.split(|&byte| byte == b'\n').collect();
    if bytes.ends_with(b"\n") {
        lines.pop();
    }
    lines
}

fn range_from_bounds(start: usize, end: usize) -> Vec<LineRange> {
    let Ok(start) = u32::try_from(start) else {
        return Vec::new();
    };
    let end = u32::try_from(end).unwrap_or(u32::MAX);
    if start == 0 || end < start {
        return Vec::new();
    }
    vec![LineRange { start, end }]
}

fn myers_trace(old: &[&[u8]], new: &[&[u8]]) -> Option<(Vec<Vec<usize>>, isize)> {
    let max_d = (old.len() + new.len()).min(MAX_MYERS_EDIT_DISTANCE);
    let offset = max_d as isize;
    let mut v = vec![0usize; 2 * max_d + 1];
    let mut trace: Vec<Vec<usize>> = Vec::new();

    for d in 0..=max_d {
        trace.push(v.clone());
        if advance_myers_round(old, new, d as isize, offset, &mut v) {
            return Some((trace, offset));
        }
    }
    None
}

fn advance_myers_round(
    old: &[&[u8]],
    new: &[&[u8]],
    d: isize,
    offset: isize,
    v: &mut [usize],
) -> bool {
    let mut k = -d;
    while k <= d {
        let index = (k + offset) as usize;
        let start_x = choose_diagonal_x(v, k, d, index);
        let (x, y) = follow_snake(old, new, start_x, (start_x as isize - k) as usize);
        v[index] = x;
        if x >= old.len() && y >= new.len() {
            return true;
        }
        k += 2;
    }
    false
}

fn choose_diagonal_x(v: &[usize], k: isize, d: isize, index: usize) -> usize {
    if k == -d || (k != d && v[index - 1] < v[index + 1]) {
        v[index + 1]
    } else {
        v[index - 1] + 1
    }
}

fn follow_snake(old: &[&[u8]], new: &[&[u8]], mut x: usize, mut y: usize) -> (usize, usize) {
    while x < old.len() && y < new.len() && old[x] == new[y] {
        x += 1;
        y += 1;
    }
    (x, y)
}

enum MyersEdit {
    DeleteBase(usize),
    Insert { after_base: usize, head_line: usize },
}

fn backtrack_base_edits(
    trace: &[Vec<usize>],
    n: usize,
    m: usize,
    offset: isize,
    prefix: usize,
) -> BaseFileEdits {
    let mut deleted = Vec::new();
    let mut insertions = Vec::new();
    for edit in backtrack_myers_edits(trace, n, m, offset, prefix) {
        match edit {
            MyersEdit::DeleteBase(line) => deleted.push(line),
            MyersEdit::Insert { after_base, .. } => {
                if let Some(line) = u32::try_from(after_base).ok().filter(|&line| line > 0) {
                    insertions.push(line);
                }
            }
        }
    }
    insertions.sort_unstable();
    insertions.dedup();
    BaseFileEdits {
        changed_lines: collapse_line_numbers(&deleted),
        insertions_after: insertions,
    }
}

fn backtrack_inserted_lines(
    trace: &[Vec<usize>],
    n: usize,
    m: usize,
    offset: isize,
    prefix: usize,
) -> Vec<usize> {
    backtrack_myers_edits(trace, n, m, offset, prefix)
        .into_iter()
        .filter_map(|edit| match edit {
            MyersEdit::Insert { head_line, .. } => Some(head_line),
            MyersEdit::DeleteBase(_) => None,
        })
        .collect()
}

fn backtrack_myers_edits(
    trace: &[Vec<usize>],
    n: usize,
    m: usize,
    offset: isize,
    prefix: usize,
) -> Vec<MyersEdit> {
    let mut x = n;
    let mut y = m;
    let mut edits = Vec::new();
    for (d, v) in trace.iter().enumerate().rev() {
        if d == 0 {
            break;
        }
        let (prev_x, prev_y) = myers_prev_point(v, d as isize, offset, x, y);
        while x > prev_x && y > prev_y {
            x -= 1;
            y -= 1;
        }
        if prev_y == y && x > prev_x {
            edits.push(MyersEdit::DeleteBase(prefix + x));
        } else if prev_x == x && y > prev_y {
            edits.push(MyersEdit::Insert {
                after_base: prefix + x,
                head_line: prefix + y,
            });
        }
        x = prev_x;
        y = prev_y;
    }
    edits.reverse();
    edits
}

fn myers_prev_point(v: &[usize], d: isize, offset: isize, x: usize, y: usize) -> (usize, usize) {
    let k = x as isize - y as isize;
    let index = (k + offset) as usize;
    let prev_k = if k == -d || (k != d && v[index - 1] < v[index + 1]) {
        k + 1
    } else {
        k - 1
    };
    let prev_x = v[(prev_k + offset) as usize];
    let prev_y = (prev_x as isize - prev_k) as usize;
    (prev_x, prev_y)
}

fn collapse_line_numbers(lines: &[usize]) -> Vec<LineRange> {
    let mut ranges: Vec<LineRange> = Vec::new();
    for &line in lines {
        let Ok(line_u32) = u32::try_from(line) else {
            continue;
        };
        if let Some(last) = ranges.last_mut()
            && line_u32 == last.end.saturating_add(1)
        {
            last.end = line_u32;
            continue;
        }
        ranges.push(LineRange {
            start: line_u32,
            end: line_u32,
        });
    }
    ranges
}
