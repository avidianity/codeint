use std::collections::{BTreeMap, BTreeSet};

use codeint_config::{
    Baseline, Budgets, FindingsShown, RegressionLimits, ReportFormat, read_configuration,
};
use codeint_model::{
    CodeModel, FileModel, ImportResolution, LanguageFacts, Metric, ReferenceRanges, RepoPath,
    RuntimeImport, SourceFile, SourceSet, language::FlaggedLine,
};
use codeint_report::{
    BaseCommit, CommitMeasurement, DiffReport, DiffReportOptions, Head, MeasuredLanguage, Report,
};
use serde_json::Value;

fn ts_model(file_specs: &[(&str, &[u32])], edges: &[(&str, &str)]) -> CodeModel {
    let files = file_specs
        .iter()
        .map(|(path, lines)| SourceFile {
            path: RepoPath::new(*path).expect("valid path"),
            model: FileModel {
                source_set: SourceSet::Production,
                source_lines: 20,
                functions: Vec::new(),
                tokens: Vec::new(),
                flagged_lines: lines
                    .iter()
                    .map(|&line| FlaggedLine {
                        line,
                        rule: "redundant-else".to_owned(),
                    })
                    .collect(),
                hazard_lines: Vec::new(),
                runtime_imports: Vec::new(),
                program_start: false,
                is_tooling_file: false,
                diagnostics: Vec::new(),
                scope_artifact: None,
            },
        })
        .collect();
    let runtime_imports = edges
        .iter()
        .map(|(from, to)| RuntimeImport {
            importer: RepoPath::new(*from).expect("valid importer"),
            specifier: (*to).to_owned(),
            resolution: ImportResolution::Resolved(vec![RepoPath::new(*to).expect("valid target")]),
        })
        .collect();
    CodeModel {
        files,
        runtime_imports,
        languages: vec![LanguageFacts {
            language: "typescript-javascript".to_owned(),
            has_coverage: false,
            has_hazard_rules: false,
            has_imports: true,
        }],
        ..CodeModel::default()
    }
}

fn diff_json(
    base_model: CodeModel,
    head_model: CodeModel,
    changed_files: BTreeSet<String>,
    renames: BTreeMap<String, String>,
    budgets: &Budgets,
    limits: &RegressionLimits,
    baseline: Option<&Baseline>,
) -> (Value, Vec<String>) {
    let report = DiffReport::compare_with_options(
        BaseCommit {
            git_ref: "main".to_owned(),
            merge_base: "abc".to_owned(),
        },
        Head::WorkingTree,
        CommitMeasurement::of(base_model),
        CommitMeasurement::of(head_model),
        DiffReportOptions {
            changed_files,
            renames,
            baseline,
            ..DiffReportOptions::new(FindingsShown::All, budgets, limits)
        },
    );
    let json = serde_json::from_str(&report.render(ReportFormat::Json).expect("render json"))
        .expect("valid json");
    (json, report.failure_messages())
}

#[test]
fn renamed_file_keeps_findings_unchanged_and_remaps_per_file_numerators() {
    let base_model = ts_model(
        &[("src/old.ts", &[2, 4]), ("src/peer.ts", &[])],
        &[("src/old.ts", "src/peer.ts"), ("src/peer.ts", "src/old.ts")],
    );
    let head_model = ts_model(
        &[("src/z_new.ts", &[2, 4]), ("src/peer.ts", &[])],
        &[
            ("src/z_new.ts", "src/peer.ts"),
            ("src/peer.ts", "src/z_new.ts"),
        ],
    );
    let changed = BTreeSet::from(["src/z_new.ts".to_owned(), "src/peer.ts".to_owned()]);
    let renames = BTreeMap::from([("src/old.ts".to_owned(), "src/z_new.ts".to_owned())]);
    let limits = RegressionLimits::default().with_per_file(true);
    let budgets = Budgets::default();

    let (with_renames, failures) = diff_json(
        base_model.clone(),
        head_model.clone(),
        changed.clone(),
        renames,
        &budgets,
        &limits,
        None,
    );
    assert!(
        failures.is_empty(),
        "expected no failures, got {failures:?}"
    );
    let verbosity = &with_renames["source_sets"]["production"]["verbosity"];
    assert_eq!(verbosity["unchanged"], 2);
    assert_eq!(verbosity["new"].as_array().expect("new").len(), 0);
    assert_eq!(verbosity["resolved"].as_array().expect("resolved").len(), 0);
    let cycles = &with_renames["source_sets"]["production"]["import_cycles"];
    assert_eq!(cycles["unchanged"], 1);
    assert_eq!(cycles["new"].as_array().expect("new").len(), 0);
    assert_eq!(cycles["resolved"].as_array().expect("resolved").len(), 0);

    let (without_renames, no_rename_failures) = diff_json(
        base_model,
        head_model,
        changed,
        BTreeMap::new(),
        &budgets,
        &limits,
        None,
    );
    assert!(!no_rename_failures.is_empty());
    let verbosity_no_rename = &without_renames["source_sets"]["production"]["verbosity"];
    assert_eq!(verbosity_no_rename["unchanged"], 0);
    assert_eq!(verbosity_no_rename["new"].as_array().expect("new").len(), 2);
}

#[test]
fn renamed_file_still_flags_newly_added_regression_against_old_file_numerator() {
    let base_model = ts_model(&[("src/old.ts", &[2])], &[]);
    let head_model = ts_model(&[("src/new.ts", &[2, 8])], &[]);
    let changed = BTreeSet::from(["src/new.ts".to_owned()]);
    let renames = BTreeMap::from([("src/old.ts".to_owned(), "src/new.ts".to_owned())]);
    let limits = RegressionLimits::default().with_per_file(true);
    let budgets = Budgets::default();

    let (json, failures) = diff_json(
        base_model, head_model, changed, renames, &budgets, &limits, None,
    );
    let verbosity = &json["source_sets"]["production"]["verbosity"];
    assert_eq!(verbosity["unchanged"], 1);
    assert_eq!(verbosity["new"].as_array().expect("new").len(), 1);
    assert!(
        failures
            .iter()
            .any(|msg| msg.contains("src/new.ts") && msg.contains("1 to 2")),
        "expected per-file regression from 1 to 2, got {failures:?}"
    );
}

#[test]
fn renamed_file_keeps_v1_and_v2_baseline_entries_hidden_during_diff() {
    let base_model = ts_model(&[("src/old.ts", &[2])], &[]);
    let head_model = ts_model(&[("src/new.ts", &[2])], &[]);
    let base_report = Report::summarize(
        vec![MeasuredLanguage {
            plugin: "typescript-javascript".to_owned(),
            model: base_model.clone(),
            reference_ranges: ReferenceRanges::default(),
            reference_range_note: None,
            has_imports: true,
            framework_profiles: Vec::new(),
            framework_profiles_by_package: BTreeMap::new(),
        }],
        Vec::new(),
        FindingsShown::All,
        &Budgets::default(),
    );
    let (v2_baseline, _) = Baseline::update(None, &base_report.baseline_metrics(), false);
    let old_id = v2_baseline
        .entry(Some(SourceSet::Production), Metric::Verbosity.key())
        .expect("verbosity entry")
        .findings[0]
        .id
        .clone();
    let v1_baseline = Baseline::parse(&format!(
        r#"{{"schema_version": 1, "source_sets": {{"production": {{"verbosity": {{"metric_version": {}, "findings": ["{old_id}"]}}}}}}}}"#,
        Metric::Verbosity.version()
    ))
    .expect("v1 baseline");

    let config_dir = std::env::temp_dir().join(format!(
        "codeint-report-rename-budget-{}",
        std::process::id()
    ));
    let _ = std::fs::remove_dir_all(&config_dir);
    std::fs::create_dir_all(&config_dir).expect("mkdir");
    std::fs::write(
        config_dir.join("codeint.json"),
        r#"{"budgets": {"production": {"verbosity": 0.0}}}"#,
    )
    .expect("write config");
    let budgets = read_configuration(&config_dir)
        .expect("read config")
        .budgets;
    let _ = std::fs::remove_dir_all(&config_dir);

    let limits = RegressionLimits::default();
    let renames = BTreeMap::from([("src/old.ts".to_owned(), "src/new.ts".to_owned())]);

    for baseline in [&v2_baseline, &v1_baseline] {
        let (_, failures) = diff_json(
            base_model.clone(),
            head_model.clone(),
            BTreeSet::new(),
            renames.clone(),
            &budgets,
            &limits,
            Some(baseline),
        );
        assert!(
            failures.is_empty(),
            "expected baseline to hide renamed finding, got {failures:?}"
        );
    }

    let (_, no_rename_failures) = diff_json(
        base_model,
        head_model,
        BTreeSet::new(),
        BTreeMap::new(),
        &budgets,
        &limits,
        Some(&v2_baseline),
    );
    assert!(
        no_rename_failures
            .iter()
            .any(|msg| msg.contains("verbosity")),
        "expected budget failure without rename mapping, got {no_rename_failures:?}"
    );
}
