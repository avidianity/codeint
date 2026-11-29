use std::num::NonZeroU32;

use codeint_model::{SourceSet, SourceSetModel};

use super::FileSize;
use crate::test_support::empty_source_file;

fn limit(lines: u32) -> NonZeroU32 {
    NonZeroU32::new(lines).expect("positive limit")
}

fn model_of(files: &[(&str, u32)]) -> SourceSetModel {
    SourceSetModel {
        files: files
            .iter()
            .map(|(name, lines)| empty_source_file(name, SourceSet::Production, *lines))
            .collect(),
        ..SourceSetModel::default()
    }
}

#[test]
fn a_file_at_the_limit_adds_no_excess_lines() {
    let size = FileSize::measure(&model_of(&[("a.ts", 10)]), limit(10));

    assert_eq!(size.excess_lines(), 0);
    assert!(size.oversized_files().is_empty());
    assert_eq!(size.ratio(), 0.0);
}

#[test]
fn a_file_over_the_limit_adds_only_its_lines_beyond_the_limit() {
    let size = FileSize::measure(&model_of(&[("a.ts", 11), ("b.ts", 9)]), limit(10));

    assert_eq!(size.excess_lines(), 1);
    assert_eq!(size.source_lines(), 20);
    assert_eq!(size.ratio(), 0.05);
}

#[test]
fn oversized_files_come_largest_excess_first_then_by_path() {
    let size = FileSize::measure(
        &model_of(&[("c.ts", 12), ("a.ts", 12), ("b.ts", 20), ("d.ts", 3)]),
        limit(10),
    );

    let listed: Vec<(&str, u32, u32)> = size
        .oversized_files()
        .iter()
        .map(|file| (file.path.as_str(), file.source_lines, file.excess_lines))
        .collect();
    assert_eq!(
        listed,
        vec![("b.ts", 20, 10), ("a.ts", 12, 2), ("c.ts", 12, 2)]
    );
}

#[test]
fn an_empty_model_has_a_zero_ratio() {
    let size = FileSize::measure(&model_of(&[]), limit(1));

    assert_eq!(size.ratio(), 0.0);
    assert_eq!(size.source_lines(), 0);
}

#[test]
fn the_finding_id_depends_on_the_path_only() {
    let small = FileSize::measure(&model_of(&[("a.ts", 11)]), limit(10));
    let grown = FileSize::measure(&model_of(&[("a.ts", 900)]), limit(10));
    let other = FileSize::measure(&model_of(&[("b.ts", 11)]), limit(10));

    assert_eq!(small.oversized_files()[0].id, grown.oversized_files()[0].id);
    assert_ne!(small.oversized_files()[0].id, other.oversized_files()[0].id);
    assert_eq!(
        small.oversized_files()[0].context,
        grown.oversized_files()[0].context
    );
}

#[test]
fn excess_lines_by_file_lists_only_oversized_files() {
    let size = FileSize::measure(&model_of(&[("a.ts", 15), ("b.ts", 4)]), limit(10));

    let by_file: Vec<(&str, u64)> = size
        .excess_lines_by_file()
        .map(|(path, lines)| (path.as_str(), lines))
        .collect();
    assert_eq!(by_file, vec![("a.ts", 5)]);
}
