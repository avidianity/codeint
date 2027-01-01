use std::collections::BTreeMap;

use crate::baseline::{Baseline, BaselineEntry};
use crate::finding_anchor::{CloneLineAnchor, FindingAnchor};
use crate::ratchet::{DEFAULT_RATCHET_PATH, Ratchet, RatchetEntry};
use crate::state_check::{StateCheckViolation, compare_state};

fn ratchet_with(production: &[(&str, f64, u32)], dependencies: &[(&str, f64, u32)]) -> Ratchet {
    let mut ratchet = Ratchet::default();
    for &(metric, ceiling, metric_version) in production {
        ratchet.source_sets.production.insert(
            metric.to_owned(),
            RatchetEntry {
                ceiling,
                metric_version,
            },
        );
    }
    for &(metric, ceiling, metric_version) in dependencies {
        ratchet.dependencies.insert(
            metric.to_owned(),
            RatchetEntry {
                ceiling,
                metric_version,
            },
        );
    }
    ratchet
}

fn baseline_with(
    production: &[(&str, u32, Vec<FindingAnchor>)],
    dependencies: &[(&str, u32, Vec<FindingAnchor>)],
) -> Baseline {
    let mut baseline = Baseline::default();
    for (metric, metric_version, findings) in production {
        baseline.source_sets.production.insert(
            (*metric).to_owned(),
            BaselineEntry {
                metric_version: *metric_version,
                findings: findings.clone(),
            },
        );
    }
    for (metric, metric_version, findings) in dependencies {
        baseline.dependencies.insert(
            (*metric).to_owned(),
            BaselineEntry {
                metric_version: *metric_version,
                findings: findings.clone(),
            },
        );
    }
    baseline
}

fn current_versions(entries: &[(&str, u32)]) -> BTreeMap<String, u32> {
    entries
        .iter()
        .map(|&(metric, version)| (metric.to_owned(), version))
        .collect()
}

fn compare_ratchet_only(
    base: &Ratchet,
    head: &Ratchet,
    versions: &BTreeMap<String, u32>,
) -> crate::state_check::StateCheckComparison {
    compare_state(
        DEFAULT_RATCHET_PATH,
        Some(base),
        Some(head),
        None,
        None,
        &BTreeMap::new(),
        versions,
    )
}

fn default_versions() -> BTreeMap<String, u32> {
    current_versions(&[
        ("erosion", 1),
        ("duplication", 2),
        ("verbosity", 2),
        ("hazards", 1),
        ("function_size", 1),
        ("unused_dependencies", 1),
    ])
}

#[test]
fn first_time_adoption_and_absent_files_pass() {
    let renames = BTreeMap::new();
    let versions = default_versions();
    let head_ratchet = ratchet_with(&[("erosion", 0.2, 1)], &[]);
    let head_baseline = baseline_with(&[("erosion", 1, vec![FindingAnchor::id_only("a")])], &[]);

    assert!(
        compare_state(
            DEFAULT_RATCHET_PATH,
            None,
            None,
            None,
            None,
            &renames,
            &versions,
        )
        .passed()
    );
    assert!(
        compare_state(
            DEFAULT_RATCHET_PATH,
            None,
            Some(&head_ratchet),
            None,
            Some(&head_baseline),
            &renames,
            &versions,
        )
        .passed()
    );
}

#[test]
fn ratchet_deletion_entry_removal_and_ceiling_raise_are_reported() {
    let renames = BTreeMap::new();
    let versions = default_versions();
    let base = ratchet_with(
        &[("erosion", 0.15, 1), ("duplication", 0.10, 2)],
        &[("unused_dependencies", 0.05, 1)],
    );

    let deleted = compare_state(
        "custom/ratchet.json",
        Some(&base),
        None,
        None,
        None,
        &renames,
        &versions,
    );
    assert_eq!(
        deleted.violations,
        vec![StateCheckViolation::RatchetFileDeleted {
            path: "custom/ratchet.json".to_owned(),
        }]
    );

    let head = ratchet_with(
        &[("erosion", 0.25, 1), ("verbosity", 0.30, 2)],
        &[("unused_dependencies", 0.02, 1)],
    );
    let compared = compare_ratchet_only(&base, &head, &versions);
    assert_eq!(
        compared.violations,
        vec![
            StateCheckViolation::RatchetEntryRemoved {
                source_set: Some("production".to_owned()),
                metric: "duplication".to_owned(),
                base_ceiling: 0.10,
                metric_version: 2,
            },
            StateCheckViolation::RatchetCeilingRaised {
                source_set: Some("production".to_owned()),
                metric: "erosion".to_owned(),
                base_ceiling: 0.15,
                head_ceiling: 0.25,
                metric_version: 1,
            },
        ]
    );
}

#[test]
fn ratchet_tightening_new_entries_and_metric_version_upgrades_pass() {
    let renames = BTreeMap::new();
    let versions = default_versions();
    let base = ratchet_with(&[("erosion", 0.15, 1), ("duplication", 0.10, 1)], &[]);
    let head = ratchet_with(
        &[
            ("erosion", 0.10, 1),
            ("duplication", 0.45, 2),
            ("verbosity", 0.20, 2),
        ],
        &[("unused_dependencies", 0.05, 1)],
    );
    let compared = compare_state(
        DEFAULT_RATCHET_PATH,
        Some(&base),
        Some(&head),
        None,
        None,
        &renames,
        &versions,
    );
    assert!(
        compared.passed(),
        "unexpected violations: {:?}",
        compared.violations
    );
}

#[test]
fn baseline_removal_finding_removal_and_metric_version_upgrade_pass() {
    let renames = BTreeMap::new();
    let versions = default_versions();
    let f1 = FindingAnchor::from_hashes("id-1".to_owned(), 0x11, Some(0x1), Some(0x2), Some(10));
    let f2 = FindingAnchor::from_hashes("id-2".to_owned(), 0x22, Some(0x3), Some(0x4), Some(20));
    let f3 = FindingAnchor::from_hashes("id-3".to_owned(), 0x33, Some(0x5), Some(0x6), Some(30));

    let base = baseline_with(
        &[
            ("erosion", 1, vec![f1.clone(), f2.clone()]),
            ("duplication", 1, vec![f1.clone()]),
        ],
        &[],
    );
    assert!(
        compare_state(
            DEFAULT_RATCHET_PATH,
            None,
            None,
            Some(&base),
            None,
            &renames,
            &versions,
        )
        .passed()
    );

    let head = baseline_with(
        &[
            ("erosion", 1, vec![f1.clone()]),
            ("duplication", 2, vec![f2, f3]),
            ("verbosity", 2, Vec::new()),
        ],
        &[],
    );
    let compared = compare_state(
        DEFAULT_RATCHET_PATH,
        None,
        None,
        Some(&base),
        Some(&head),
        &renames,
        &versions,
    );
    assert!(
        compared.passed(),
        "unexpected violations: {:?}",
        compared.violations
    );
}

#[test]
fn forged_downgraded_and_unmatched_metric_version_changes_do_not_exempt_loosening() {
    let renames = BTreeMap::new();
    let versions = current_versions(&[("erosion", 4), ("duplication", 4)]);
    let f1 = anchor("id-1", 0x11, Some(10));
    let f2 = anchor("id-2", 0x22, Some(20));

    for (base_ver, head_ver) in [(4, 999), (4, 3), (1, 2), (5, 4)] {
        let base_ratchet = ratchet_with(&[("erosion", 0.10, base_ver)], &[]);
        let head_ratchet = ratchet_with(&[("erosion", 0.90, head_ver)], &[]);
        let base_baseline = baseline_with(&[("erosion", base_ver, vec![f1.clone()])], &[]);
        let head_baseline =
            baseline_with(&[("erosion", head_ver, vec![f1.clone(), f2.clone()])], &[]);

        let compared = compare_state(
            DEFAULT_RATCHET_PATH,
            Some(&base_ratchet),
            Some(&head_ratchet),
            Some(&base_baseline),
            Some(&head_baseline),
            &renames,
            &versions,
        );
        assert_eq!(
            compared.violations,
            vec![
                StateCheckViolation::RatchetCeilingRaised {
                    source_set: Some("production".to_owned()),
                    metric: "erosion".to_owned(),
                    base_ceiling: 0.10,
                    head_ceiling: 0.90,
                    metric_version: head_ver,
                },
                baseline_added("erosion", 1, 2, &["id-2"], head_ver),
            ],
            "failed for version transition {base_ver} -> {head_ver}"
        );
    }

    let unknown_base_ratchet = ratchet_with(&[("custom_unknown", 0.10, 1)], &[]);
    let unknown_head_ratchet = ratchet_with(&[("custom_unknown", 0.90, 2)], &[]);
    let unknown_compared =
        compare_ratchet_only(&unknown_base_ratchet, &unknown_head_ratchet, &versions);
    assert_eq!(
        unknown_compared.violations,
        vec![StateCheckViolation::RatchetCeilingRaised {
            source_set: Some("production".to_owned()),
            metric: "custom_unknown".to_owned(),
            base_ceiling: 0.10,
            head_ceiling: 0.90,
            metric_version: 2,
        }]
    );
}

#[test]
fn baseline_added_findings_swapped_finding_and_new_metric_key_fail() {
    let renames = BTreeMap::new();
    let f1 = FindingAnchor::from_hashes("id-1".to_owned(), 0x11, None, None, Some(10));
    let f2 = FindingAnchor::from_hashes("id-2".to_owned(), 0x22, None, None, Some(20));
    let f3 = FindingAnchor::from_hashes("id-3".to_owned(), 0x33, None, None, Some(30));

    let base = baseline_with(&[("erosion", 1, vec![f1.clone()])], &[]);
    let head = baseline_with(
        &[
            ("erosion", 1, vec![f2.clone()]),
            ("verbosity", 2, vec![f3.clone()]),
        ],
        &[],
    );
    let compared = compare_baselines(&base, &head, &renames);
    assert_eq!(
        compared.violations,
        vec![
            baseline_added("erosion", 1, 1, &["id-2"], 1),
            baseline_added("verbosity", 0, 1, &["id-3"], 2),
        ]
    );
}

fn compare_both(
    base_ratchet: &Ratchet,
    head_ratchet: &Ratchet,
    base_baseline: &Baseline,
    head_baseline: &Baseline,
) -> crate::StateCheckComparison {
    compare_state(
        DEFAULT_RATCHET_PATH,
        Some(base_ratchet),
        Some(head_ratchet),
        Some(base_baseline),
        Some(head_baseline),
        &BTreeMap::new(),
        &default_versions(),
    )
}

fn anchor(id: &str, hash: u64, line: Option<u32>) -> FindingAnchor {
    FindingAnchor::from_hashes(id.to_owned(), hash, None, None, line)
}

#[test]
fn first_time_metric_adoption_passes_when_absent_from_base_baseline_and_ratchet() {
    let base_ratchet = ratchet_with(&[("erosion", 0.15, 1)], &[]);
    let head_ratchet = ratchet_with(
        &[("erosion", 0.15, 1), ("function_size", 0.25, 1)],
        &[("unused_dependencies", 0.10, 1)],
    );
    let base_baseline = baseline_with(&[("erosion", 1, vec![anchor("id-1", 0x11, Some(10))])], &[]);
    let head_baseline = baseline_with(
        &[
            ("erosion", 1, vec![anchor("id-1", 0x11, Some(10))]),
            ("function_size", 1, vec![anchor("id-2", 0x22, Some(20))]),
        ],
        &[("unused_dependencies", 1, vec![anchor("dep-1", 0x33, None)])],
    );

    let compared = compare_both(&base_ratchet, &head_ratchet, &base_baseline, &head_baseline);
    assert!(
        compared.passed(),
        "unexpected violations: {:?}",
        compared.violations
    );
}

#[test]
fn adding_metric_to_baseline_still_fails_when_tracked_in_base_ratchet_or_absent_from_head_ratchet()
{
    let tracked_ratchet = ratchet_with(&[("erosion", 0.15, 1), ("function_size", 0.0, 1)], &[]);
    let erosion_only_ratchet = ratchet_with(&[("erosion", 0.15, 1)], &[]);
    let adopted_ratchet = ratchet_with(&[("erosion", 0.15, 1), ("function_size", 0.25, 1)], &[]);
    let base_baseline = baseline_with(&[("erosion", 1, vec![anchor("id-1", 0x11, Some(10))])], &[]);
    let head_baseline = baseline_with(
        &[
            ("erosion", 1, vec![anchor("id-1", 0x11, Some(10))]),
            ("function_size", 1, vec![anchor("id-2", 0x22, Some(20))]),
        ],
        &[],
    );
    let grown_head_baseline = baseline_with(
        &[
            (
                "erosion",
                1,
                vec![
                    anchor("id-1", 0x11, Some(10)),
                    anchor("id-3", 0x33, Some(30)),
                ],
            ),
            ("function_size", 1, vec![anchor("id-2", 0x22, Some(20))]),
        ],
        &[],
    );

    assert_eq!(
        compare_both(
            &tracked_ratchet,
            &tracked_ratchet,
            &base_baseline,
            &head_baseline
        )
        .violations,
        vec![baseline_added("function_size", 0, 1, &["id-2"], 1)]
    );
    assert_eq!(
        compare_both(
            &erosion_only_ratchet,
            &erosion_only_ratchet,
            &base_baseline,
            &head_baseline
        )
        .violations,
        vec![baseline_added("function_size", 0, 1, &["id-2"], 1)]
    );
    assert_eq!(
        compare_both(
            &erosion_only_ratchet,
            &adopted_ratchet,
            &base_baseline,
            &grown_head_baseline
        )
        .violations,
        vec![baseline_added("erosion", 1, 2, &["id-3"], 1)]
    );
}

fn compare_baselines(
    base: &Baseline,
    head: &Baseline,
    renames: &BTreeMap<String, String>,
) -> crate::StateCheckComparison {
    compare_state(
        DEFAULT_RATCHET_PATH,
        None,
        None,
        Some(base),
        Some(head),
        renames,
        &default_versions(),
    )
}

fn baseline_added(
    metric: &str,
    base_count: usize,
    head_count: usize,
    added_ids: &[&str],
    metric_version: u32,
) -> StateCheckViolation {
    StateCheckViolation::BaselineFindingsAdded {
        source_set: Some("production".to_owned()),
        metric: metric.to_owned(),
        base_count,
        head_count,
        added_count: added_ids.len(),
        added_ids: added_ids.iter().map(|id| (*id).to_owned()).collect(),
        metric_version,
    }
}

#[test]
fn baseline_matches_v1_and_v2_findings_across_file_renames() {
    let renames = BTreeMap::from([("src/old.ts".to_owned(), "src/new.ts".to_owned())]);
    let no_renames = BTreeMap::new();

    let v1_base = baseline_with(
        &[(
            "erosion",
            1,
            vec![FindingAnchor::id_only("src/old.ts:10:fn")],
        )],
        &[],
    );
    let v1_head = baseline_with(
        &[(
            "erosion",
            1,
            vec![FindingAnchor::id_only("src/new.ts:10:fn")],
        )],
        &[],
    );
    assert!(compare_baselines(&v1_base, &v1_head, &renames).passed());
    assert!(!compare_baselines(&v1_base, &v1_head, &no_renames).passed());

    let v2_base = baseline_with(
        &[(
            "hazards",
            1,
            vec![FindingAnchor::from_hashes(
                "src/old.ts:12:rule".to_owned(),
                0xaaaa,
                Some(0x10),
                Some(0x20),
                Some(12),
            )],
        )],
        &[],
    );
    let v2_head = baseline_with(
        &[(
            "hazards",
            1,
            vec![FindingAnchor::from_hashes(
                "src/new.ts:12:rule".to_owned(),
                0xbbbb,
                Some(0x10),
                Some(0x20),
                Some(12),
            )],
        )],
        &[],
    );
    assert!(compare_baselines(&v2_base, &v2_head, &renames).passed());
    assert!(!compare_baselines(&v2_base, &v2_head, &no_renames).passed());
}

#[test]
fn baseline_matches_opaque_hash_anchors_with_body_and_paths_across_renames() {
    let renames = BTreeMap::from([("src/legacy.ts".to_owned(), "src/moved.ts".to_owned())]);
    let no_renames = BTreeMap::new();

    let base_anchor = FindingAnchor::from_hashes(
        "1111111111111111".to_owned(),
        0xaaaa_aaaa_aaaa_aaaa,
        Some(0x10),
        Some(0x20),
        Some(1),
    )
    .with_body_and_paths(
        Some(0xdead_beef_cafe_0001),
        vec!["src/legacy.ts".to_owned()],
    );
    let moved_anchor = FindingAnchor::from_hashes(
        "2222222222222222".to_owned(),
        0xbbbb_bbbb_bbbb_bbbb,
        Some(0x10),
        Some(0x20),
        Some(1),
    )
    .with_body_and_paths(Some(0xdead_beef_cafe_0001), vec!["src/moved.ts".to_owned()]);
    let added_same_body = FindingAnchor::from_hashes(
        "3333333333333333".to_owned(),
        0xcccc_cccc_cccc_cccc,
        Some(0x30),
        Some(0x40),
        Some(40),
    )
    .with_body_and_paths(Some(0xdead_beef_cafe_0001), vec!["src/moved.ts".to_owned()]);
    let added_other_body = FindingAnchor::from_hashes(
        "4444444444444444".to_owned(),
        0xdddd_dddd_dddd_dddd,
        Some(0x50),
        Some(0x60),
        Some(60),
    )
    .with_body_and_paths(Some(0xdead_beef_cafe_0002), vec!["src/moved.ts".to_owned()]);

    let base = baseline_with(&[("erosion", 1, vec![base_anchor])], &[]);
    let head_moved = baseline_with(&[("erosion", 1, vec![moved_anchor.clone()])], &[]);
    assert!(compare_baselines(&base, &head_moved, &renames).passed());
    assert!(!compare_baselines(&base, &head_moved, &no_renames).passed());

    let head_with_duplicate = baseline_with(
        &[("erosion", 1, vec![moved_anchor.clone(), added_same_body])],
        &[],
    );
    let dup_check = compare_baselines(&base, &head_with_duplicate, &renames);
    assert_eq!(
        dup_check.violations,
        vec![baseline_added("erosion", 1, 2, &["3333333333333333"], 1)]
    );

    let head_with_new = baseline_with(&[("erosion", 1, vec![moved_anchor, added_other_body])], &[]);
    let new_check = compare_baselines(&base, &head_with_new, &renames);
    assert_eq!(
        new_check.violations,
        vec![baseline_added("erosion", 1, 2, &["4444444444444444"], 1)]
    );
}

fn clone_anchor(id: &str, content: u64, body: u64, lines: &[(&str, u32, u64)]) -> FindingAnchor {
    let mut paths: Vec<String> = lines
        .iter()
        .map(|(path, _, _)| (*path).to_owned())
        .collect();
    paths.sort();
    paths.dedup();
    let mut anchor = FindingAnchor::from_hashes(id.to_owned(), content, None, None, Some(1))
        .with_body_and_paths(Some(body), paths);
    anchor.clone_lines = lines
        .iter()
        .map(|&(path, occurrence, line)| CloneLineAnchor::new(path, occurrence, line))
        .collect();
    anchor.clone_lines.sort();
    anchor.clone_lines.dedup();
    anchor
}

#[test]
fn duplication_state_check_allows_rekeyed_and_shifted_entries_without_growth() {
    let renames = BTreeMap::new();
    let base_shifted = clone_anchor(
        "group-shifted",
        0x1001,
        0x2001,
        &[
            ("a.ts", 2, 0xaa),
            ("a.ts", 2, 0xbb),
            ("b.ts", 1, 0xaa),
            ("b.ts", 1, 0xbb),
        ],
    );
    let base_shrunk = clone_anchor(
        "group-shrunk",
        0x1002,
        0x2002,
        &[
            ("a.ts", 3, 0xcc),
            ("a.ts", 3, 0xdd),
            ("a.ts", 4, 0xee),
            ("b.ts", 2, 0xcc),
            ("b.ts", 2, 0xdd),
            ("b.ts", 2, 0xee),
        ],
    );
    let head_shifted = clone_anchor(
        "group-shifted",
        0x1001,
        0x2001,
        &[
            ("a.ts", 1, 0xaa),
            ("a.ts", 1, 0xbb),
            ("b.ts", 1, 0xaa),
            ("b.ts", 1, 0xbb),
        ],
    );
    let head_rekeyed = clone_anchor(
        "group-rekeyed",
        0x1003,
        0x2003,
        &[
            ("a.ts", 2, 0xcc),
            ("a.ts", 2, 0xdd),
            ("b.ts", 2, 0xcc),
            ("b.ts", 2, 0xdd),
        ],
    );

    let base = baseline_with(&[("duplication", 3, vec![base_shifted, base_shrunk])], &[]);
    let head = baseline_with(&[("duplication", 3, vec![head_shifted, head_rekeyed])], &[]);
    let compared = compare_baselines(&base, &head, &renames);
    assert!(
        compared.passed(),
        "unexpected violations: {:?}",
        compared.violations
    );
}

#[test]
fn duplication_state_check_rejects_new_fragment_or_growth_even_when_rekeyed() {
    let renames = BTreeMap::new();
    let base_combined = clone_anchor(
        "group-combined",
        0x3001,
        0x4001,
        &[
            ("a.ts", 1, 0x11),
            ("a.ts", 1, 0x22),
            ("a.ts", 1, 0x33),
            ("b.ts", 1, 0x11),
            ("b.ts", 1, 0x22),
            ("b.ts", 1, 0x33),
        ],
    );
    let base = baseline_with(&[("duplication", 3, vec![base_combined])], &[]);

    let head_new_file = clone_anchor(
        "group-new-file",
        0x3002,
        0x4002,
        &[("a.ts", 1, 0x11), ("new.ts", 1, 0x11)],
    );
    let with_new_file = baseline_with(&[("duplication", 3, vec![head_new_file])], &[]);
    let new_file_check = compare_baselines(&base, &with_new_file, &renames);
    assert_eq!(
        new_file_check.violations,
        vec![baseline_added("duplication", 1, 1, &["group-new-file"], 3)]
    );

    let split_first = clone_anchor(
        "group-split-1",
        0x3003,
        0x4003,
        &[("a.ts", 1, 0x11), ("b.ts", 1, 0x11)],
    );
    let split_second = clone_anchor(
        "group-split-2",
        0x3004,
        0x4004,
        &[("a.ts", 1, 0x22), ("b.ts", 1, 0x22)],
    );
    let with_split = baseline_with(&[("duplication", 3, vec![split_first, split_second])], &[]);
    let split_check = compare_baselines(&base, &with_split, &renames);
    assert_eq!(
        split_check.violations,
        vec![baseline_added(
            "duplication",
            1,
            2,
            &["group-split-1", "group-split-2"],
            3
        )]
    );
}
