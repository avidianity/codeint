use std::collections::BTreeSet;
use std::fs;
use std::path::PathBuf;
use std::process::Command;

use super::{LineRange, changed_line_ranges, matched_base_lines};
use crate::Repository;

struct ScratchDir(PathBuf);

impl ScratchDir {
    fn new(label: &str) -> ScratchDir {
        let path = std::env::temp_dir().join(format!(
            "codeint-git-changed-lines-{label}-{}",
            std::process::id()
        ));
        if path.exists() {
            fs::remove_dir_all(&path).expect("clean old scratch dir");
        }
        fs::create_dir_all(&path).expect("create scratch dir");
        ScratchDir(path)
    }
}

impl Drop for ScratchDir {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

#[test]
fn detects_inserted_modified_and_deleted_line_ranges() {
    let base = b"a\nb\nc\nd\ne\n";
    let head = b"a\nB\nc\nd\ninserted1\ninserted2\ne\n";
    assert_eq!(
        changed_line_ranges(base, head),
        vec![
            LineRange { start: 2, end: 2 },
            LineRange { start: 5, end: 6 },
        ]
    );

    let pure_deletion = b"a\ne\n";
    assert_eq!(changed_line_ranges(base, pure_deletion), Vec::new());

    let identical = b"a\nb\nc\nd\ne\n";
    assert_eq!(changed_line_ranges(base, identical), Vec::new());
}

#[test]
fn snapshot_changed_line_ranges_matches_added_modified_and_respects_exclusions() {
    let dir = ScratchDir::new("exclusions");
    let run = |args: &[&str]| {
        let status = Command::new("git")
            .args(args)
            .current_dir(&dir.0)
            .env("GIT_CONFIG_GLOBAL", "/dev/null")
            .env("GIT_CONFIG_NOSYSTEM", "1")
            .env("GIT_AUTHOR_NAME", "Tester")
            .env("GIT_AUTHOR_EMAIL", "tester@example.invalid")
            .env("GIT_COMMITTER_NAME", "Tester")
            .env("GIT_COMMITTER_EMAIL", "tester@example.invalid")
            .status()
            .expect("git");
        assert!(status.success(), "git {args:?} failed");
    };
    run(&["init", "-q", "--initial-branch", "main"]);
    fs::create_dir_all(dir.0.join("src")).expect("mkdir");
    fs::write(dir.0.join("src/kept.ts"), "line1\nline2\nline3\n").expect("write");
    fs::write(dir.0.join("src/shifted.ts"), "x\ny\n").expect("write");
    run(&["add", "."]);
    run(&["commit", "-q", "-m", "base"]);

    fs::write(
        dir.0.join("src/kept.ts"),
        "line1\nchanged2\nline3\nadded4\n",
    )
    .expect("write");
    fs::write(dir.0.join("src/shifted.ts"), "x\nchanged\n").expect("write");
    fs::write(dir.0.join("src/new.ts"), "one\ntwo\n").expect("write");

    let repo = Repository::discover(&dir.0).expect("discover");
    let base_commit = repo.resolve("main").expect("resolve main");
    let base_snapshot = repo.commit(base_commit).expect("base snapshot");
    let working = repo.working_tree().expect("working tree");

    let excluded = BTreeSet::from(["src/shifted.ts".to_owned()]);
    let ranges = working
        .changed_line_ranges_from(&base_snapshot, &excluded)
        .expect("changed lines");

    assert_eq!(
        ranges.get("src/kept.ts"),
        Some(&vec![
            LineRange { start: 2, end: 2 },
            LineRange { start: 4, end: 4 },
        ])
    );
    assert_eq!(
        ranges.get("src/new.ts"),
        Some(&vec![LineRange { start: 1, end: 2 }])
    );
    assert!(!ranges.contains_key("src/shifted.ts"));
}

#[test]
fn maps_unchanged_head_lines_to_exact_base_lines_across_insertions_and_deletions() {
    let base = b"header\ntest.skip('a', fn);\ntest('b', fn);\ntest('c', fn);\nfooter\n";
    let head = b"header\ntest('x', fn);\ntest('y', fn);\ntest.skip('a', fn);\nfooter\n";
    let matched = matched_base_lines(base, head);
    assert_eq!(matched, vec![Some(1), None, None, Some(2), Some(5)]);

    let base_uncomment = b"/*\ntest.only('a', fn);\n*/\nkept\n";
    let head_uncomment = b"test.only('a', fn);\nkept\n";
    assert_eq!(
        matched_base_lines(base_uncomment, head_uncomment),
        vec![Some(2), Some(4)]
    );

    let base_mid = b"a\nb\nc\nd\ne\n";
    let head_mid = b"a\nB\nc\nd\ninserted1\ninserted2\ne\n";
    let matched_mid = matched_base_lines(base_mid, head_mid);
    assert_eq!(
        matched_mid,
        vec![Some(1), None, Some(3), Some(4), None, None, Some(5)]
    );
    let ranges = changed_line_ranges(base_mid, head_mid);
    for (idx, base_line) in matched_mid.iter().enumerate() {
        let head_line = u32::try_from(idx + 1).expect("line fits u32");
        let in_ranges = ranges
            .iter()
            .any(|range| head_line >= range.start && head_line <= range.end);
        assert_eq!(base_line.is_none(), in_ranges);
    }
}
