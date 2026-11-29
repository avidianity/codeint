use std::collections::{BTreeMap, BTreeSet};

use crate::{GitError, Snapshot};

#[cfg(test)]
mod tests;

const MAX_MYERS_EDIT_DISTANCE: usize = 2048;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct LineRange {
    pub start: u32,
    pub end: u32,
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
}

pub(crate) fn changed_line_ranges(base_bytes: &[u8], head_bytes: &[u8]) -> Vec<LineRange> {
    let old_lines = split_lines(base_bytes);
    let new_lines = split_lines(head_bytes);
    let prefix = old_lines
        .iter()
        .zip(&new_lines)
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
    let old_mid = &old_tail[..old_tail.len() - suffix];
    let new_mid = &new_tail[..new_tail.len() - suffix];
    if new_mid.is_empty() {
        return Vec::new();
    }
    if old_mid.is_empty() {
        return range_from_bounds(prefix + 1, prefix + new_mid.len());
    }
    match myers_inserted_lines(old_mid, new_mid, prefix) {
        Some(lines) => collapse_line_numbers(&lines),
        None => range_from_bounds(prefix + 1, prefix + new_mid.len()),
    }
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

fn myers_inserted_lines(old: &[&[u8]], new: &[&[u8]], prefix: usize) -> Option<Vec<usize>> {
    let n = old.len();
    let m = new.len();
    let max_d = (n + m).min(MAX_MYERS_EDIT_DISTANCE);
    let offset = max_d as isize;
    let mut v = vec![0usize; 2 * max_d + 1];
    let mut trace: Vec<Vec<usize>> = Vec::new();

    for d in 0..=max_d {
        trace.push(v.clone());
        if advance_myers_round(old, new, d as isize, offset, &mut v) {
            return Some(backtrack_inserted_lines(&trace, n, m, offset, prefix));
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

fn backtrack_inserted_lines(
    trace: &[Vec<usize>],
    n: usize,
    m: usize,
    offset: isize,
    prefix: usize,
) -> Vec<usize> {
    let mut x = n;
    let mut y = m;
    let mut inserted = Vec::new();
    for (d, v) in trace.iter().enumerate().rev() {
        if d == 0 {
            break;
        }
        let d_isize = d as isize;
        let k = x as isize - y as isize;
        let index = (k + offset) as usize;
        let prev_k = if k == -d_isize || (k != d_isize && v[index - 1] < v[index + 1]) {
            k + 1
        } else {
            k - 1
        };
        let prev_x = v[(prev_k + offset) as usize];
        let prev_y = (prev_x as isize - prev_k) as usize;
        while x > prev_x && y > prev_y {
            x -= 1;
            y -= 1;
        }
        if prev_x == x && y > prev_y {
            inserted.push(prefix + y);
        }
        x = prev_x;
        y = prev_y;
    }
    inserted.reverse();
    inserted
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
