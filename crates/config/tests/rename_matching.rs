use std::collections::BTreeMap;

use codeint_config::{
    Baseline, DEFAULT_RENAME_THRESHOLD, FindingAnchor, cli_schema, match_anchors_with_aliases,
    match_anchors_with_renames, remap_anchor_paths,
};
use codeint_model::SourceSet;

#[test]
fn remap_anchor_paths_rewrites_bounded_paths_without_clobbering_longer_extensions() {
    let renames = BTreeMap::from([("src/old.ts".to_owned(), "src/new.ts".to_owned())]);

    let exact = remap_anchor_paths(&FindingAnchor::id_only("src/old.ts"), &renames);
    assert_eq!(exact.id, "src/new.ts");

    let delimited = remap_anchor_paths(&FindingAnchor::id_only("src/old.ts:42:foo"), &renames);
    assert_eq!(delimited.id, "src/new.ts:42:foo");

    let longer_ext = remap_anchor_paths(&FindingAnchor::id_only("src/old.tsx:42:foo"), &renames);
    assert_eq!(longer_ext.id, "src/old.tsx:42:foo");
}

fn hash_anchor(id: &str, content: u64, after: Option<u64>) -> FindingAnchor {
    FindingAnchor::from_hashes(id.to_owned(), content, Some(0x10), after, Some(5))
}

#[test]
fn baseline_match_findings_with_renames_and_aliases_supports_v1_and_v2() {
    let renames = BTreeMap::from([("src/old.ts".to_owned(), "src/new.ts".to_owned())]);

    let v1_path_id = Baseline::parse(
        r#"{"schema_version": 1, "source_sets": {"production": {"ext": {"metric_version": 1, "findings": ["src/old.ts:10:rule"]}}}}"#,
    )
    .expect("v1 baseline");
    let matched_path = v1_path_id.match_findings_with_renames(
        Some(SourceSet::Production),
        "ext",
        &[FindingAnchor::id_only("src/new.ts:10:rule")],
        &renames,
    );
    assert_eq!(matched_path.matched_pairs, vec![(0, 0)]);

    let v1_hashed = Baseline::parse(
        r#"{"schema_version": 1, "source_sets": {"production": {"erosion": {"metric_version": 1, "findings": ["aaaaaaaaaaaaaaaa"]}}}}"#,
    )
    .expect("v1 hashed baseline");
    let matched_v1_alias = v1_hashed.match_findings_with_aliases(
        Some(SourceSet::Production),
        "erosion",
        &[hash_anchor("bbbbbbbbbbbbbbbb", 0x2222, Some(0x20))],
        &[Some(hash_anchor("aaaaaaaaaaaaaaaa", 0x1111, Some(0x20)))],
        &renames,
    );
    assert_eq!(matched_v1_alias.matched_pairs, vec![(0, 0)]);

    let v2_hashed = Baseline::parse(
        r#"{"schema_version": 2, "source_sets": {"production": {"erosion": {"metric_version": 1, "findings": [{"id": "aaaaaaaaaaaaaaaa", "content": "0000000000001111", "before": "0000000000000010", "line": 5}]}}}}"#,
    )
    .expect("v2 baseline");
    let matched_v2_alias = v2_hashed.match_findings_with_aliases(
        Some(SourceSet::Production),
        "erosion",
        &[hash_anchor("bbbbbbbbbbbbbbbb", 0x2222, None)],
        &[Some(hash_anchor("cccccccccccccccc", 0x1111, None))],
        &renames,
    );
    assert_eq!(matched_v2_alias.matched_pairs, vec![(0, 0)]);

    let direct_match = match_anchors_with_renames(
        &[FindingAnchor::id_only("src/old.ts:1")],
        &[FindingAnchor::id_only("src/new.ts:1")],
        &renames,
    );
    assert_eq!(direct_match.matched_pairs, vec![(0, 0)]);

    let alias_fallback = match_anchors_with_aliases(
        &[FindingAnchor::id_only("old_hash")],
        &[FindingAnchor::id_only("new_hash")],
        &[Some(FindingAnchor::id_only("old_hash"))],
        &renames,
    );
    assert_eq!(alias_fallback.matched_pairs, vec![(0, 0)]);
}

#[test]
fn cli_schema_exposes_diff_rename_threshold_with_default_fifty() {
    let schema = cli_schema();
    let diff = schema
        .commands
        .iter()
        .find(|command| command.name == "diff")
        .expect("diff command in schema");
    let flag = diff
        .flags
        .iter()
        .find(|flag| flag.long.as_deref() == Some("--rename-threshold"))
        .expect("--rename-threshold flag on diff");
    assert!(flag.takes_value);
    assert_eq!(
        flag.default_value.as_deref(),
        Some(DEFAULT_RENAME_THRESHOLD.to_string().as_str())
    );
}
