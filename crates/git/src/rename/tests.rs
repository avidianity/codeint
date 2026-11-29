use crate::tests::{TempRepo, repo_path as rp};
use crate::{DEFAULT_RENAME_THRESHOLD, Repository};

#[test]
fn detects_exact_rename_in_working_tree_and_between_commits() {
    let temp = TempRepo::init();
    let content = b"export function greet(name: string) {\n  return `hello ${name}`;\n}\n";
    temp.write_bytes("src/old.ts", content);
    temp.write_bytes("src/keep.ts", b"export const keep = 1;\n");
    let base_id = temp.commit_head("base");

    temp.remove("src/old.ts");
    temp.write_bytes("src/moved/new.ts", content);

    let repo = Repository::discover(temp.path()).expect("discover");
    let base = repo.commit(base_id).expect("base snapshot");
    let working = repo.working_tree().expect("working tree");

    let wt_renames = working
        .detect_renames_from(&base, DEFAULT_RENAME_THRESHOLD)
        .expect("detect renames");
    assert_eq!(wt_renames.len(), 1);
    assert_eq!(
        wt_renames.new_path_for(&rp("src/old.ts")),
        Some(&rp("src/moved/new.ts"))
    );
    assert_eq!(
        wt_renames.old_path_for(&rp("src/moved/new.ts")),
        Some(&rp("src/old.ts"))
    );
    assert!(wt_renames.is_renamed_source(&rp("src/old.ts")));
    assert!(wt_renames.is_renamed_destination(&rp("src/moved/new.ts")));

    let head_id = temp.commit_head("rename");
    let head = repo.commit(head_id).expect("head snapshot");
    let commit_renames = head
        .detect_renames_from(&base, DEFAULT_RENAME_THRESHOLD)
        .expect("detect commit renames");
    assert_eq!(commit_renames, wt_renames);
}

#[test]
fn respects_similarity_threshold_and_zero_disables_detection() {
    let temp = TempRepo::init();
    let original = (1..=10)
        .map(|i| format!("export const line_{i} = {i};\n"))
        .collect::<String>();
    let modified = (1..=7)
        .map(|i| format!("export const line_{i} = {i};\n"))
        .chain((8..=10).map(|i| format!("export const changed_{i} = {i} * 2;\n")))
        .collect::<String>();
    temp.write_bytes("src/a.ts", original.as_bytes());
    let base_id = temp.commit_head("base");

    temp.remove("src/a.ts");
    temp.write_bytes("src/b.ts", modified.as_bytes());

    let repo = Repository::discover(temp.path()).expect("discover");
    let base = repo.commit(base_id).expect("base snapshot");
    let working = repo.working_tree().expect("working tree");

    let at_50 = working
        .detect_renames_from(&base, 50)
        .expect("threshold 50");
    assert_eq!(at_50.new_path_for(&rp("src/a.ts")), Some(&rp("src/b.ts")));

    let at_95 = working
        .detect_renames_from(&base, 95)
        .expect("threshold 95");
    assert!(at_95.is_empty());

    let at_100 = working
        .detect_renames_from(&base, 100)
        .expect("threshold 100");
    assert!(at_100.is_empty());

    let disabled = working.detect_renames_from(&base, 0).expect("threshold 0");
    assert!(disabled.is_empty());
}

#[test]
fn pairs_duplicate_exact_blobs_deterministically_preferring_same_basename() {
    let temp = TempRepo::init();
    let body = b"export const shared = 42;\n";
    temp.write_bytes("a/util.ts", body);
    temp.write_bytes("b/helper.ts", body);
    let base_id = temp.commit_head("base");

    temp.remove("a/util.ts");
    temp.remove("b/helper.ts");
    temp.write_bytes("x/helper.ts", body);
    temp.write_bytes("y/util.ts", body);

    let repo = Repository::discover(temp.path()).expect("discover");
    let base = repo.commit(base_id).expect("base");
    let working = repo.working_tree().expect("working");

    let renames = working.detect_renames_from(&base, 50).expect("renames");
    assert_eq!(renames.len(), 2);
    assert_eq!(
        renames.new_path_for(&rp("a/util.ts")),
        Some(&rp("y/util.ts"))
    );
    assert_eq!(
        renames.new_path_for(&rp("b/helper.ts")),
        Some(&rp("x/helper.ts"))
    );
}

#[test]
fn skips_empty_files_and_handles_binary_files_safely() {
    let temp = TempRepo::init();
    temp.write_bytes("a/empty.ts", b"");
    temp.write_bytes("a/exact.bin", b"\x00\x01\x02\x03exact");
    temp.write_bytes("a/changed.bin", b"\x00\x01\x02\x03old-binary-content");
    let base_id = temp.commit_head("base");

    temp.remove("a/empty.ts");
    temp.remove("a/exact.bin");
    temp.remove("a/changed.bin");
    temp.write_bytes("b/empty.ts", b"");
    temp.write_bytes("b/exact.bin", b"\x00\x01\x02\x03exact");
    temp.write_bytes("b/changed.bin", b"\x00\x01\x02\x03new-binary-content");

    let repo = Repository::discover(temp.path()).expect("discover");
    let base = repo.commit(base_id).expect("base");
    let working = repo.working_tree().expect("working");

    let renames = working.detect_renames_from(&base, 50).expect("renames");
    assert_eq!(renames.len(), 1);
    assert_eq!(
        renames.new_path_for(&rp("a/exact.bin")),
        Some(&rp("b/exact.bin"))
    );
    assert!(!renames.is_renamed_source(&rp("a/empty.ts")));
    assert!(!renames.is_renamed_source(&rp("a/changed.bin")));
}
