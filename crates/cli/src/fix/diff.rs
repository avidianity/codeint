use std::fmt::Write;

const CONTEXT_LINES: usize = 3;

#[derive(Clone, Copy, PartialEq, Eq)]
enum DiffOp {
    Equal(usize, usize),
    Delete(usize),
    Insert(usize),
}

pub(crate) fn unified_diff(path: &str, original: &str, updated: &str) -> String {
    if original == updated {
        return String::new();
    }
    let old_lines = split_lines_preserving_empty(original);
    let new_lines = split_lines_preserving_empty(updated);
    let ops = compute_diff_ops(&old_lines, &new_lines);
    let hunks = build_hunks(&ops);
    if hunks.is_empty() {
        return String::new();
    }

    let mut out = String::new();
    let _ = writeln!(out, "--- a/{path}");
    let _ = writeln!(out, "+++ b/{path}");
    for (start_idx, end_idx) in hunks {
        let slice = &ops[start_idx..end_idx];
        let (old_start, old_count, new_start, new_count) = hunk_ranges(slice);
        let _ = writeln!(
            out,
            "@@ -{},{} +{},{} @@",
            old_start, old_count, new_start, new_count
        );
        for op in slice {
            match *op {
                DiffOp::Equal(old_idx, _) => {
                    let _ = writeln!(out, " {}", old_lines[old_idx]);
                }
                DiffOp::Delete(old_idx) => {
                    let _ = writeln!(out, "-{}", old_lines[old_idx]);
                }
                DiffOp::Insert(new_idx) => {
                    let _ = writeln!(out, "+{}", new_lines[new_idx]);
                }
            }
        }
    }
    out
}

fn split_lines_preserving_empty(text: &str) -> Vec<&str> {
    if text.is_empty() {
        return Vec::new();
    }
    text.lines().collect()
}

fn compute_diff_ops(old_lines: &[&str], new_lines: &[&str]) -> Vec<DiffOp> {
    let old_len = old_lines.len();
    let new_len = new_lines.len();

    let mut prefix = 0;
    while prefix < old_len && prefix < new_len && old_lines[prefix] == new_lines[prefix] {
        prefix += 1;
    }

    let mut suffix = 0;
    while suffix < old_len - prefix
        && suffix < new_len - prefix
        && old_lines[old_len - 1 - suffix] == new_lines[new_len - 1 - suffix]
    {
        suffix += 1;
    }

    let mid_old = &old_lines[prefix..old_len - suffix];
    let mid_new = &new_lines[prefix..new_len - suffix];

    let mut ops = Vec::with_capacity(old_len + new_len);
    for idx in 0..prefix {
        ops.push(DiffOp::Equal(idx, idx));
    }
    ops.extend(lcs_diff_ops(mid_old, mid_new, prefix, prefix));
    for idx in 0..suffix {
        ops.push(DiffOp::Equal(
            old_len - suffix + idx,
            new_len - suffix + idx,
        ));
    }
    ops
}

fn lcs_diff_ops(
    old_lines: &[&str],
    new_lines: &[&str],
    old_offset: usize,
    new_offset: usize,
) -> Vec<DiffOp> {
    let rows = old_lines.len();
    let cols = new_lines.len();
    let mut table = vec![0usize; (rows + 1) * (cols + 1)];
    let stride = cols + 1;
    for r in (0..rows).rev() {
        for c in (0..cols).rev() {
            table[r * stride + c] = if old_lines[r] == new_lines[c] {
                table[(r + 1) * stride + (c + 1)] + 1
            } else {
                table[(r + 1) * stride + c].max(table[r * stride + (c + 1)])
            };
        }
    }

    let mut ops = Vec::with_capacity(rows + cols);
    let mut r = 0;
    let mut c = 0;
    while r < rows && c < cols {
        if old_lines[r] == new_lines[c] {
            ops.push(DiffOp::Equal(old_offset + r, new_offset + c));
            r += 1;
            c += 1;
        } else if table[(r + 1) * stride + c] >= table[r * stride + (c + 1)] {
            ops.push(DiffOp::Delete(old_offset + r));
            r += 1;
        } else {
            ops.push(DiffOp::Insert(new_offset + c));
            c += 1;
        }
    }
    while r < rows {
        ops.push(DiffOp::Delete(old_offset + r));
        r += 1;
    }
    while c < cols {
        ops.push(DiffOp::Insert(new_offset + c));
        c += 1;
    }
    ops
}

fn build_hunks(ops: &[DiffOp]) -> Vec<(usize, usize)> {
    let change_indices: Vec<usize> = ops
        .iter()
        .enumerate()
        .filter_map(|(idx, op)| (!matches!(op, DiffOp::Equal(_, _))).then_some(idx))
        .collect();
    if change_indices.is_empty() {
        return Vec::new();
    }

    let mut hunks: Vec<(usize, usize)> = Vec::new();
    let mut start = change_indices[0].saturating_sub(CONTEXT_LINES);
    let mut end = (change_indices[0] + CONTEXT_LINES + 1).min(ops.len());
    for &idx in &change_indices[1..] {
        let next_start = idx.saturating_sub(CONTEXT_LINES);
        let next_end = (idx + CONTEXT_LINES + 1).min(ops.len());
        if next_start <= end {
            end = next_end;
        } else {
            hunks.push((start, end));
            start = next_start;
            end = next_end;
        }
    }
    hunks.push((start, end));
    hunks
}

fn hunk_ranges(slice: &[DiffOp]) -> (usize, usize, usize, usize) {
    let mut first_old = None;
    let mut first_new = None;
    let mut old_count = 0;
    let mut new_count = 0;
    for op in slice {
        match *op {
            DiffOp::Equal(old_idx, new_idx) => {
                first_old.get_or_insert(old_idx + 1);
                first_new.get_or_insert(new_idx + 1);
                old_count += 1;
                new_count += 1;
            }
            DiffOp::Delete(old_idx) => {
                first_old.get_or_insert(old_idx + 1);
                old_count += 1;
            }
            DiffOp::Insert(new_idx) => {
                first_new.get_or_insert(new_idx + 1);
                new_count += 1;
            }
        }
    }
    let old_start = if old_count == 0 {
        0
    } else {
        first_old.unwrap_or(1)
    };
    let new_start = if new_count == 0 {
        0
    } else {
        first_new.unwrap_or(1)
    };
    (old_start, old_count, new_start, new_count)
}
