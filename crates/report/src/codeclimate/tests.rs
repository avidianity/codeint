use codeint_model::{Metric, SourceSet};

use super::{check_name_for, fingerprint_for, issues_from_sarif, severity_for};
use crate::sarif::{
    ListedDependencies, ListedExternalMetric, ListedFindings, ResultCategory, SarifLog,
};
use crate::{ExternalMetricFinding, HazardLineRow, ImportedDependencyRow, UnusedDependencyRow};

#[test]
fn maps_every_category_to_expected_check_name_and_severity() {
    let cases = [
        (
            ResultCategory::Hazard,
            "plain-text-secret",
            "codeint/hazards/plain-text-secret",
            "critical",
        ),
        (
            ResultCategory::Metric(Metric::Boundaries),
            "boundaries",
            "codeint/boundaries",
            "major",
        ),
        (
            ResultCategory::Metric(Metric::ImportCycles),
            "import_cycles",
            "codeint/import_cycles",
            "major",
        ),
        (
            ResultCategory::Metric(Metric::UnresolvedImports),
            "unresolved_imports",
            "codeint/unresolved_imports",
            "major",
        ),
        (
            ResultCategory::Metric(Metric::UnlistedDependencies),
            "unlisted_dependencies",
            "codeint/unlisted_dependencies",
            "major",
        ),
        (
            ResultCategory::Metric(Metric::DevInProductionDependencies),
            "dev_in_production_dependencies",
            "codeint/dev_in_production_dependencies",
            "major",
        ),
        (
            ResultCategory::Metric(Metric::Verbosity),
            "verbosity",
            "codeint/verbosity",
            "info",
        ),
        (
            ResultCategory::Metric(Metric::OrphanFiles),
            "orphan_files",
            "codeint/orphan_files",
            "info",
        ),
        (
            ResultCategory::Metric(Metric::UnusedDependencies),
            "unused_dependencies",
            "codeint/unused_dependencies",
            "info",
        ),
        (
            ResultCategory::Metric(Metric::UnusedOptionalDependencies),
            "unused_optional_dependencies",
            "codeint/unused_optional_dependencies",
            "info",
        ),
        (
            ResultCategory::Metric(Metric::TypeOnlyDependencies),
            "type_only_dependencies",
            "codeint/type_only_dependencies",
            "minor",
        ),
        (
            ResultCategory::Metric(Metric::TestOnlyDependencies),
            "test_only_dependencies",
            "codeint/test_only_dependencies",
            "minor",
        ),
        (
            ResultCategory::Metric(Metric::Erosion),
            "erosion",
            "codeint/erosion",
            "minor",
        ),
        (
            ResultCategory::Metric(Metric::CognitiveComplexity),
            "cognitive_complexity",
            "codeint/cognitive_complexity",
            "minor",
        ),
        (
            ResultCategory::Metric(Metric::Duplication),
            "duplication",
            "codeint/duplication",
            "minor",
        ),
        (
            ResultCategory::Metric(Metric::FileSize),
            "file_size",
            "codeint/file_size",
            "minor",
        ),
        (
            ResultCategory::Metric(Metric::FunctionSize),
            "function_size",
            "codeint/function_size",
            "minor",
        ),
        (
            ResultCategory::Metric(Metric::TestGap),
            "test_gap",
            "codeint/test_gap",
            "minor",
        ),
        (
            ResultCategory::Metric(Metric::Crap),
            "crap",
            "codeint/crap",
            "minor",
        ),
        (
            ResultCategory::External,
            "custom_check",
            "codeint/custom_check",
            "minor",
        ),
    ];

    for (category, rule_id, expected_check, expected_severity) in cases {
        assert_eq!(check_name_for(category, rule_id), expected_check);
        assert_eq!(severity_for(category), expected_severity);
    }
}

#[test]
fn fingerprint_uses_finding_id_or_deterministic_hex_fallback() {
    assert_eq!(
        fingerprint_for("abc123", "codeint/erosion", "src/a.ts", 1, "desc"),
        "abc123"
    );
    let first = fingerprint_for("", "codeint/custom", "src/a.ts", 4, "msg");
    let second = fingerprint_for("", "codeint/custom", "src/a.ts", 4, "msg");
    let other = fingerprint_for("", "codeint/custom", "src/a.ts", 5, "msg");
    assert_eq!(first, second);
    assert_ne!(first, other);
    assert_eq!(first.len(), 16);
    assert!(first.chars().all(|ch| ch.is_ascii_hexdigit()));
}

#[test]
fn sarif_conversion_preserves_literal_paths_hazards_and_dependencies() {
    let hazards = [HazardLineRow {
        id: "1234567890abcdef".to_owned(),
        path: "db/my query.sql".to_owned(),
        line: 7,
        rule: "select-star".to_owned(),
        owners: Vec::new(),
        actions: Vec::new(),
        auto_fixable: false,
        anchor: None,
    }];
    let external = [ExternalMetricFinding {
        id: String::new(),
        path: "src/ext.ts".to_owned(),
        line: 0,
        end_line: None,
        message: "External finding.".to_owned(),
        owners: Vec::new(),
        actions: Vec::new(),
        auto_fixable: false,
        anchor: None,
    }];
    let unused = [UnusedDependencyRow {
        id: "fedcba0987654321".to_owned(),
        package: "app".to_owned(),
        manifest: "package.json".to_owned(),
        dependency: "left-pad".to_owned(),
        kind: "runtime".to_owned(),
        owners: Vec::new(),
        actions: Vec::new(),
        auto_fixable: false,
        anchor: None,
    }];
    let unlisted = [ImportedDependencyRow {
        id: "0011223344556677".to_owned(),
        package: "app".to_owned(),
        manifest: "package.json".to_owned(),
        dependency: "lodash".to_owned(),
        importers: vec!["src/index.ts".to_owned()],
        owners: Vec::new(),
        actions: Vec::new(),
        auto_fixable: false,
        anchor: None,
    }];

    let listed = ListedFindings {
        hazards: &hazards,
        external_metrics: vec![ListedExternalMetric {
            key: "custom_check",
            name: "Custom",
            description: "Custom",
            findings: &external,
        }],
        ..ListedFindings::default()
    };
    let deps = ListedDependencies {
        unused: &unused,
        imported: [
            (Metric::UnlistedDependencies, &unlisted),
            (Metric::DevInProductionDependencies, &[]),
            (Metric::TypeOnlyDependencies, &[]),
            (Metric::TestOnlyDependencies, &[]),
        ],
        unused_optional: &[],
        catalogs_and_overrides: &[],
        unlisted_binaries: &[],
    };

    let log = SarifLog::listing(std::iter::once((SourceSet::Production, listed)), deps);
    let json = serde_json::to_value(issues_from_sarif(&log)).expect("serialize");
    let items = json.as_array().expect("array");
    assert_eq!(items.len(), 4);

    assert_eq!(items[0]["check_name"], "codeint/hazards/select-star");
    assert_eq!(items[0]["severity"], "critical");
    assert_eq!(items[0]["description"], "Hazard line: rule select-star.");
    assert_eq!(items[0]["location"]["path"], "db/my query.sql");
    assert_eq!(items[0]["location"]["lines"]["begin"], 7);
    assert_eq!(items[0]["fingerprint"], "1234567890abcdef");

    assert_eq!(items[1]["check_name"], "codeint/custom_check");
    assert_eq!(items[1]["location"]["lines"]["begin"], 1);
    assert_eq!(items[1]["fingerprint"].as_str().map(str::len), Some(16));

    assert_eq!(items[2]["check_name"], "codeint/unused_dependencies");
    assert_eq!(items[2]["severity"], "info");

    assert_eq!(items[3]["check_name"], "codeint/unlisted_dependencies");
    assert_eq!(items[3]["severity"], "major");
}
