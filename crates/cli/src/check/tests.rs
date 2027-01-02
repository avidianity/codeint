use std::collections::BTreeMap;
use std::fs;
use std::process::Command;
use std::sync::Barrier;
use std::sync::atomic::{AtomicUsize, Ordering};

use codeint_config::{Configuration, FindingsShown, ReportFormat};
use codeint_git::Repository;
use codeint_model::language::{
    FileModel, FileScopeArtifact, FlaggedLine, Guest, ImportRequest, LowerError, Manifest,
    ManifestAnalysis, PackageFrameworkProfiles, ReferenceRange, Resolution, ScopeAnalysis,
    SourceSet, WorkspaceError,
};
use codeint_model::{
    CodeModel, LanguageFacts, LanguagePlugin, Package, ReferenceRanges, RepoPath, SourceFile,
    Workspace, empty_manifest_analysis, empty_scope_analysis,
};
use serde_json::Value;
use tempfile::TempDir;

use super::{
    CheckError, LoweringCache, NamedLanguagePlugin, VersionedLanguagePlugin, check_with,
    external_language_plugin_versions, measure_snapshot, measure_snapshot_with_cache,
    measure_snapshot_with_versions,
};

struct Alpha;

struct AlphaTwo;

struct Beta;

struct DuplicateExtension;

struct Malformed;

struct ChecksFolderIsTest;

struct FlagsEveryLineInOnePackage;

const ALPHA: NamedLanguagePlugin<'static> = NamedLanguagePlugin::new("alpha", &Alpha);

const ALPHA_TWO: NamedLanguagePlugin<'static> = NamedLanguagePlugin::new("alpha-two", &AlphaTwo);

const BETA: NamedLanguagePlugin<'static> = NamedLanguagePlugin::new("beta", &Beta);

const DUPLICATE_EXTENSION: NamedLanguagePlugin<'static> =
    NamedLanguagePlugin::new("duplicate-extension", &DuplicateExtension);

const MALFORMED: NamedLanguagePlugin<'static> = NamedLanguagePlugin::new("malformed", &Malformed);

const FLAGS_EVERY_LINE_IN_ONE_PACKAGE: NamedLanguagePlugin<'static> =
    NamedLanguagePlugin::new("flags-every-line", &FlagsEveryLineInOnePackage);

const CHECKS_FOLDER_IS_TEST: NamedLanguagePlugin<'static> =
    NamedLanguagePlugin::new("checks-folder-is-test", &ChecksFolderIsTest);

fn lines_of(text: &str) -> Result<FileModel, LowerError> {
    lines_in(SourceSet::Production, text)
}

fn lines_in(source_set: SourceSet, text: &str) -> Result<FileModel, LowerError> {
    Ok(FileModel {
        source_set,
        source_lines: u32::try_from(text.lines().count()).map_err(|_| LowerError::TooLarge)?,
        functions: Vec::new(),
        tokens: Vec::new(),
        flagged_lines: Vec::new(),
        hazard_lines: Vec::new(),
        runtime_imports: Vec::new(),
        program_start: false,
        is_tooling_file: false,
        diagnostics: Vec::new(),
        scope_artifact: None,
    })
}

macro_rules! guest_lower {
    (|$path:ident, $text:ident| $body:expr) => {
        fn lower(
            $path: String,
            $text: String,
            _dialect: Option<String>,
        ) -> Result<FileModel, LowerError> {
            $body
        }
    };
}

macro_rules! every_import_is_external {
    () => {
        every_import_is_external!(imports_only);

        fn has_hazard_rules() -> bool {
            false
        }

        fn hazard_rules() -> Vec<String> {
            Vec::new()
        }

        fn has_imports() -> bool {
            true
        }
    };
    (imports_only) => {
        fn manifest_paths(_repository_paths: Vec<String>) -> Vec<String> {
            Vec::new()
        }

        fn resolve_imports(
            _repository_paths: Vec<String>,
            _manifests: Vec<Manifest>,
            requests: Vec<ImportRequest>,
            _package_profiles: Vec<PackageFrameworkProfiles>,
        ) -> Vec<Resolution> {
            requests.iter().map(|_| Resolution::Builtin).collect()
        }

        fn entry_points(_repository_paths: Vec<String>, _manifests: Vec<Manifest>) -> Vec<String> {
            Vec::new()
        }

        codeint_model::empty_v05_guest_methods!();
        codeint_model::empty_framework_profile_guest_methods!();
    };
}

fn erosion_range(low: f64, high: f64, source: &str) -> Vec<ReferenceRange> {
    vec![ReferenceRange {
        metric: "erosion".to_owned(),
        metric_version: 5,
        low,
        high,
        source: source.to_owned(),
    }]
}

macro_rules! without_workspaces {
    () => {
        fn analyze_manifests(_manifests: Vec<Manifest>) -> ManifestAnalysis {
            empty_manifest_analysis()
        }
    };
}

macro_rules! empty_import_methods {
    () => {
        fn manifest_paths(_paths: Vec<String>) -> Vec<String> {
            Vec::new()
        }

        fn resolve_imports(
            _paths: Vec<String>,
            _manifests: Vec<Manifest>,
            _requests: Vec<ImportRequest>,
            _profiles: Vec<PackageFrameworkProfiles>,
        ) -> Vec<Resolution> {
            Vec::new()
        }

        fn entry_points(_paths: Vec<String>, _manifests: Vec<Manifest>) -> Vec<String> {
            Vec::new()
        }

        fn flagged_line_rules() -> Vec<String> {
            Vec::new()
        }
    };
}

macro_rules! no_imports_or_hazards {
    () => {
        fn reference_ranges() -> Vec<ReferenceRange> {
            Vec::new()
        }

        fn has_hazard_rules() -> bool {
            false
        }

        fn hazard_rules() -> Vec<String> {
            Vec::new()
        }

        fn has_imports() -> bool {
            false
        }
    };
}

macro_rules! panic_on_import_calls {
    () => {
        fn manifest_paths(_repository_paths: Vec<String>) -> Vec<String> {
            panic!("manifest_paths must not be called when has_imports is false");
        }

        fn analyze_manifests(_manifests: Vec<Manifest>) -> ManifestAnalysis {
            panic!("analyze_manifests must not be called when has_imports is false");
        }

        fn resolve_imports(
            _repository_paths: Vec<String>,
            _manifests: Vec<Manifest>,
            _requests: Vec<ImportRequest>,
            _package_profiles: Vec<PackageFrameworkProfiles>,
        ) -> Vec<Resolution> {
            panic!("resolve_imports must not be called when has_imports is false");
        }

        fn entry_points(_repository_paths: Vec<String>, _manifests: Vec<Manifest>) -> Vec<String> {
            panic!("entry_points must not be called when has_imports is false");
        }

        codeint_model::empty_v05_guest_methods!();
        codeint_model::empty_framework_profile_guest_methods!();
    };
}

fn measure_test_snapshot(
    files: &[(&str, &str)],
    plugins: &[NamedLanguagePlugin<'_>],
) -> Result<super::MeasuredSnapshot, CheckError> {
    let folder = repository(files);
    let repo = Repository::discover(folder.path()).expect("open repository");
    let tree = repo.working_tree().expect("read working tree");
    measure_snapshot(&tree, plugins, &Configuration::default())
}

macro_rules! stub_language_plugin {
    ($name:ident, [$($ext:expr),+ $(,)?], $ranges:expr) => {
        impl Guest for $name {
            fn extensions() -> Vec<String> {
                vec![$($ext.to_owned()),+]
            }

            fn lower(
                _path: String,
                text: String,
                _dialect: Option<String>,
            ) -> Result<FileModel, LowerError> {
                lines_of(&text)
            }

            without_workspaces!();

            fn reference_ranges() -> Vec<ReferenceRange> {
                $ranges
            }

            every_import_is_external!();
        }
    };
}

stub_language_plugin!(
    Alpha,
    ["alpha"],
    erosion_range(0.12, 0.56, "Alpha panel of 40 repositories, Table 3")
);
stub_language_plugin!(AlphaTwo, ["alpha"], Vec::new());
stub_language_plugin!(DuplicateExtension, ["dup", "dup"], Vec::new());
stub_language_plugin!(Beta, ["beta"], Vec::new());
stub_language_plugin!(
    Malformed,
    ["malformed"],
    erosion_range(0.7, 0.2, "Reversed")
);

impl Guest for FlagsEveryLineInOnePackage {
    fn extensions() -> Vec<String> {
        vec!["flagged".to_owned()]
    }

    fn lower(
        _path: String,
        text: String,
        _dialect: Option<String>,
    ) -> Result<FileModel, LowerError> {
        let mut model = lines_of(&text)?;
        model.flagged_lines = (1..=model.source_lines)
            .map(|line| FlaggedLine {
                line,
                rule: "every-line".to_owned(),
            })
            .collect();
        Ok(model)
    }

    fn analyze_manifests(_manifests: Vec<Manifest>) -> ManifestAnalysis {
        ManifestAnalysis {
            workspace_packages: vec!["packages/one".to_owned()],
            ..empty_manifest_analysis()
        }
    }

    fn reference_ranges() -> Vec<ReferenceRange> {
        Vec::new()
    }

    every_import_is_external!();
}

impl Guest for ChecksFolderIsTest {
    fn extensions() -> Vec<String> {
        vec!["checked".to_owned()]
    }

    fn lower(
        path: String,
        text: String,
        _dialect: Option<String>,
    ) -> Result<FileModel, LowerError> {
        if path.starts_with("checks/") {
            lines_in(SourceSet::Test, &text)
        } else {
            lines_of(&text)
        }
    }

    without_workspaces!();

    fn reference_ranges() -> Vec<ReferenceRange> {
        Vec::new()
    }

    every_import_is_external!();
}

fn repository(files: &[(&str, &str)]) -> TempDir {
    let folder = tempfile::tempdir().expect("create a temporary folder");
    let status = Command::new("git")
        .args(["init", "--quiet"])
        .current_dir(folder.path())
        .env("GIT_CONFIG_GLOBAL", "/dev/null")
        .env("GIT_CONFIG_NOSYSTEM", "1")
        .status()
        .expect("run git");
    assert!(status.success(), "git init exited with {status}");
    for (path, text) in files {
        let full = folder.path().join(path);
        if let Some(parent) = full.parent() {
            fs::create_dir_all(parent).expect("create the parent folder");
        }
        fs::write(full, text).expect("write the file");
    }
    folder
}

fn report(files: &[(&str, &str)], plugins: &[NamedLanguagePlugin<'_>]) -> String {
    let folder = repository(files);
    check_with(folder.path(), plugins, FindingsShown::All)
        .expect("the check succeeds")
        .render(ReportFormat::Toon)
        .expect("the report renders")
}

#[test]
fn a_reference_range_that_the_only_measured_language_supplies_is_shown_with_its_source_label() {
    let report = report(&[("main.alpha", "one\ntwo\n")], &[ALPHA, BETA]);

    assert!(
        report.starts_with(concat!(
            "files: 1\n",
            "source_lines: 2\n",
            "source_sets:\n",
            "  production:\n",
            "    files: 1\n",
            "    source_lines: 2\n",
            "    erosion:\n",
            "      ratio: 0\n",
            "      metric_version: 5\n",
            "      reference_range:\n",
            "        low: 0.12\n",
            "        high: 0.56\n",
            "        source: \"Alpha panel of 40 repositories, Table 3\"\n",
            "      eroded_function_mass: 0\n",
        )),
        "unexpected report: {report}"
    );
    let other_metrics = report
        .lines()
        .filter(|line| line.starts_with("      reference_range:"))
        .skip(1)
        .collect::<Vec<_>>();
    assert!(!other_metrics.is_empty(), "unexpected report: {report}");
    assert!(
        other_metrics
            .iter()
            .all(|line| *line
                == "      reference_range: no published Reference range for this language"),
        "unexpected report: {report}"
    );
}

#[test]
fn a_reference_range_of_one_language_is_never_shown_for_files_of_another_language() {
    let report = report(&[("main.beta", "one\n")], &[ALPHA, BETA]);

    assert!(
        report
            .contains("\n      reference_range: no published Reference range for this language\n"),
        "unexpected report: {report}"
    );
    assert!(
        !report.contains("Alpha panel"),
        "unexpected report: {report}"
    );
}

#[test]
fn no_reference_range_is_shown_next_to_the_total_of_several_languages() {
    let report = report(
        &[("main.alpha", "one\n"), ("main.beta", "one\n")],
        &[ALPHA, BETA],
    );
    let (total, _) = report
        .split_once("\nlanguages:\n")
        .expect("the report has a section per language");

    assert!(
        total.contains(
            "\n      reference_range: \"not shown, because the measured files are in more than one language\"\n"
        ),
        "unexpected report: {report}"
    );
    assert!(
        !total.contains("Alpha panel"),
        "unexpected report: {report}"
    );
}

fn language_section<'report>(report: &'report str, plugin: &str) -> Vec<&'report str> {
    let heading = format!("  {plugin}:");
    report
        .lines()
        .skip_while(|line| *line != "languages:")
        .skip_while(|line| *line != heading)
        .enumerate()
        .take_while(|(index, line)| *index == 0 || line.starts_with("    "))
        .map(|(_, line)| line)
        .collect()
}

#[test]
fn the_report_shows_the_metrics_of_each_language_with_the_reference_ranges_of_that_language() {
    let report = report(
        &[
            ("main.alpha", "one\n"),
            ("src/second.alpha", "one\ntwo\n"),
            ("main.beta", "one\ntwo\nthree\n"),
        ],
        &[ALPHA, BETA],
    );

    let alpha = language_section(&report, "alpha");
    let beta = language_section(&report, "beta");

    assert_eq!(
        alpha[..7],
        [
            "  alpha:",
            "    files: 2",
            "    source_lines: 3",
            "    source_sets:",
            "      production:",
            "        files: 2",
            "        source_lines: 3",
        ],
        "unexpected report: {report}"
    );
    assert!(
        alpha.contains(&"            source: \"Alpha panel of 40 repositories, Table 3\""),
        "unexpected report: {report}"
    );
    assert_eq!(
        beta[..3],
        ["  beta:", "    files: 1", "    source_lines: 3"],
        "unexpected report: {report}"
    );
    assert!(
        !beta.iter().any(|line| line.contains("Alpha panel")),
        "unexpected report: {report}"
    );
    assert!(
        report.starts_with("files: 3\nsource_lines: 6\n"),
        "unexpected report: {report}"
    );
}

#[test]
fn a_report_of_one_measured_language_has_no_section_per_language() {
    let report = report(&[("main.alpha", "one\n")], &[ALPHA, BETA]);

    assert!(
        !report.contains("\nlanguages:"),
        "unexpected report: {report}"
    );
}

#[test]
fn a_languages_entry_can_name_any_language_plugin_and_assigns_it_the_folders_it_lists() {
    let report = report(
        &[
            (
                "codeint.json",
                r#"{ "languages": [
                    { "plugin": "alpha", "include": ["web"] },
                    { "plugin": "beta", "include": ["tools"] }
                ] }"#,
            ),
            ("web/main.alpha", "one\n"),
            ("tools/main.alpha", "one\ntwo\n"),
            ("tools/build.beta", "one\ntwo\nthree\n"),
            ("web/build.beta", "one\ntwo\nthree\nfour\n"),
        ],
        &[ALPHA, BETA],
    );

    assert_eq!(
        language_section(&report, "alpha")[..3],
        ["  alpha:", "    files: 1", "    source_lines: 1"],
        "unexpected report: {report}"
    );
    assert_eq!(
        language_section(&report, "beta")[..3],
        ["  beta:", "    files: 1", "    source_lines: 3"],
        "unexpected report: {report}"
    );
}

#[test]
fn an_invalid_reference_range_from_a_language_plugin_stops_the_check() {
    let folder = repository(&[("main.beta", "one\n")]);

    let result = check_with(folder.path(), &[BETA, MALFORMED], FindingsShown::All);

    assert!(
        matches!(result, Err(CheckError::ReferenceRange(_))),
        "unexpected result: {result:?}"
    );
}

fn source_set_sizes(report: &str) -> Vec<&str> {
    report
        .lines()
        .filter(|line| {
            let code = line.trim_start();
            match line.len() - code.len() {
                2 => true,
                4 => code.starts_with("files:") || code.starts_with("source_lines:"),
                _ => false,
            }
        })
        .collect()
}

#[test]
fn the_core_puts_each_file_in_the_source_set_that_its_language_plugin_names() {
    let report = report(
        &[
            ("checks/first.checked", "one\n"),
            ("checks/nested/second.checked", "one\ntwo\n"),
            ("src/main.checked", "one\ntwo\nthree\n"),
            ("src/main.test.checked", "one\ntwo\nthree\nfour\n"),
        ],
        &[CHECKS_FOLDER_IS_TEST],
    );

    assert_eq!(
        source_set_sizes(&report),
        [
            "  production:",
            "    files: 2",
            "    source_lines: 7",
            "  test:",
            "    files: 2",
            "    source_lines: 3",
        ],
        "unexpected report: {report}"
    );
}

#[test]
fn the_core_puts_a_file_under_a_vendor_or_third_party_folder_in_vendored_whatever_its_language_plugin_names()
 {
    let report = report(
        &[
            ("checks/vendor/first.checked", "one\n"),
            ("vendor/second.checked", "one\ntwo\n"),
            ("src/third_party/third.checked", "one\ntwo\nthree\n"),
            ("src/main.checked", "one\ntwo\nthree\nfour\n"),
        ],
        &[CHECKS_FOLDER_IS_TEST],
    );

    assert_eq!(
        source_set_sizes(&report),
        [
            "  production:",
            "    files: 1",
            "    source_lines: 4",
            "  vendored:",
            "    files: 3",
            "    source_lines: 6",
        ],
        "unexpected report: {report}"
    );
}

fn json_report(files: &[(&str, &str)], plugins: &[NamedLanguagePlugin<'_>]) -> Value {
    let folder = repository(files);
    let rendered = check_with(folder.path(), plugins, FindingsShown::All)
        .expect("the check succeeds")
        .render(ReportFormat::Json)
        .expect("the report renders");
    serde_json::from_str(&rendered).expect("the report is JSON")
}

fn report_with_a_production_verbosity_budget(budget: &str) -> Value {
    let configuration =
        format!(r#"{{ "budgets": {{ "production": {{ "verbosity": {budget} }} }} }}"#);
    json_report(
        &[
            ("codeint.json", &configuration),
            ("main.alpha", "one\n"),
            ("main.flagged", "one\n"),
        ],
        &[ALPHA, FLAGS_EVERY_LINE_IN_ONE_PACKAGE],
    )
}

#[test]
fn a_budget_applies_to_the_total_of_every_language_not_to_each_language() {
    let within = report_with_a_production_verbosity_budget("0.6");
    assert_eq!(
        within["languages"]["flags-every-line"]["source_sets"]["production"]["verbosity"]["ratio"],
        1.0,
        "unexpected report: {within}"
    );
    assert_eq!(
        within["source_sets"]["production"]["verbosity"]["ratio"], 0.5,
        "unexpected report: {within}"
    );
    assert!(
        within.get("over_budget").is_none(),
        "unexpected report: {within}"
    );

    let over = report_with_a_production_verbosity_budget("0.4");
    assert_eq!(
        over["over_budget"],
        serde_json::json!([
            { "source_set": "production", "metric": "verbosity", "ratio": 0.5, "budget": 0.4 }
        ]),
        "unexpected report: {over}"
    );
}

fn package_paths(source_sets: &Value) -> Vec<&str> {
    source_sets["production"]["packages"]
        .as_array()
        .map(|packages| {
            packages
                .iter()
                .filter_map(|package| package["path"].as_str())
                .collect()
        })
        .unwrap_or_default()
}

#[test]
fn each_language_section_lists_the_workspace_packages_like_the_total() {
    let report = json_report(
        &[
            ("packages/one/main.alpha", "one\n"),
            ("main.alpha", "one\ntwo\n"),
            ("packages/one/main.flagged", "one\n"),
        ],
        &[ALPHA, FLAGS_EVERY_LINE_IN_ONE_PACKAGE],
    );

    assert_eq!(
        package_paths(&report["source_sets"]),
        [".", "packages/one"],
        "unexpected report: {report}"
    );
    for plugin in ["alpha", "flags-every-line"] {
        assert_eq!(
            package_paths(&report["languages"][plugin]["source_sets"]),
            [".", "packages/one"],
            "{plugin}: unexpected report: {report}"
        );
    }
    assert_eq!(
        report["languages"]["flags-every-line"]["source_sets"]["production"]["packages"][1]["files"],
        1,
        "unexpected report: {report}"
    );
}

#[test]
fn the_markdown_report_shows_the_metrics_and_packages_of_each_language_after_the_total() {
    let folder = repository(&[
        ("packages/one/main.alpha", "one\n"),
        ("main.alpha", "one\ntwo\n"),
        ("packages/one/main.flagged", "one\n"),
    ]);
    let report = check_with(
        folder.path(),
        &[ALPHA, FLAGS_EVERY_LINE_IN_ONE_PACKAGE],
        FindingsShown::All,
    )
    .expect("the check succeeds")
    .render(ReportFormat::Markdown)
    .expect("the report renders");

    let (_, alpha) = report
        .split_once("\n\n## Language plugin `alpha`\n\n")
        .expect("the report has a section for alpha");
    let (alpha, flagged) = alpha
        .split_once("\n\n## Language plugin `flags-every-line`\n\n")
        .expect("the report has a section for flags-every-line after alpha");
    let (flagged, _) = flagged
        .split_once("\n\n## Production Findings\n\n")
        .expect("the Findings follow the sections per language");

    assert!(
        alpha.starts_with(
            "codeint measured 2 files with 3 source lines.\n\nTest gap is not measured because no Coverage report was named.\n\nMutation gap is not measured because no Mutation report was named.\n\nCRAP is not measured because no Coverage report was named.\n\n| Source set |"
        ),
        "unexpected report: {report}"
    );
    assert!(
        alpha.contains("| Production | Verbosity | 0 |"),
        "unexpected report: {report}"
    );
    assert!(
        alpha.ends_with("| Production | `packages/one` | 1 | 1 | 0 | 0 | 0 | 0 | 0 |"),
        "unexpected report: {report}"
    );
    assert!(
        flagged.starts_with(
            "codeint measured 1 file with 1 source line.\n\nTest gap is not measured because no Coverage report was named.\n\nMutation gap is not measured because no Mutation report was named.\n\nCRAP is not measured because no Coverage report was named.\n\n| Source set |"
        ),
        "unexpected report: {report}"
    );
    assert!(
        flagged.contains("| Production | Verbosity | 1 |"),
        "unexpected report: {report}"
    );
    assert!(
        flagged.ends_with("| Production | `packages/one` | 1 | 1 | 0 | 0 | 0 | 1 | 0 |"),
        "unexpected report: {report}"
    );
}

#[test]
fn the_sarif_log_lists_each_finding_once_when_the_report_has_a_section_per_language() {
    let folder = repository(&[("main.alpha", "one\n"), ("main.flagged", "one\ntwo\n")]);
    let report = check_with(
        folder.path(),
        &[ALPHA, FLAGS_EVERY_LINE_IN_ONE_PACKAGE],
        FindingsShown::All,
    )
    .expect("the check succeeds");
    let json: Value = serde_json::from_str(
        &report
            .render(ReportFormat::Json)
            .expect("the report renders"),
    )
    .expect("the report is JSON");
    assert!(json.get("languages").is_some(), "unexpected report: {json}");

    let log: Value = serde_json::from_str(
        &report
            .render(ReportFormat::Sarif)
            .expect("the SARIF log renders"),
    )
    .expect("the SARIF log is JSON");
    let lines: Vec<u64> = log["runs"][0]["results"]
        .as_array()
        .expect("a list of results")
        .iter()
        .filter_map(|result| {
            result["locations"][0]["physicalLocation"]["region"]["startLine"].as_u64()
        })
        .collect();

    assert_eq!(lines, [1, 2], "unexpected SARIF log: {log}");
}

struct ParallelProofPlugin {
    arrivals: AtomicUsize,
    barrier: Barrier,
    expected: usize,
    fail_entry_points: bool,
}

impl ParallelProofPlugin {
    fn new(expected: usize) -> ParallelProofPlugin {
        ParallelProofPlugin {
            arrivals: AtomicUsize::new(0),
            barrier: Barrier::new(expected),
            expected,
            fail_entry_points: false,
        }
    }

    fn failing_entry_points() -> ParallelProofPlugin {
        ParallelProofPlugin {
            arrivals: AtomicUsize::new(0),
            barrier: Barrier::new(1),
            expected: 0,
            fail_entry_points: true,
        }
    }
}

impl LanguagePlugin for ParallelProofPlugin {
    codeint_model::empty_framework_profile_plugin_methods!();

    fn extensions(&self) -> Vec<String> {
        vec!["parallel".to_owned()]
    }

    fn known_dialects(&self) -> Vec<String> {
        Vec::new()
    }

    fn lower(
        &self,
        path: &RepoPath,
        text: &str,
        _dialect: Option<&str>,
    ) -> Result<FileModel, codeint_model::LowerError> {
        if self.arrivals.fetch_add(1, Ordering::SeqCst) < self.expected {
            self.barrier.wait();
        }
        if path.as_str().starts_with("decl_") {
            return Err(codeint_model::LowerError::DeclarationOnly);
        }
        if path.as_str().starts_with("bad_") {
            return Err(codeint_model::LowerError::Unparsable {
                message: format!("syntax error in {path}"),
            });
        }
        let mut model = lines_of(text).map_err(codeint_model::LowerError::from)?;
        model.flagged_lines.push(FlaggedLine {
            line: 1,
            rule: "parallel-marker".to_owned(),
        });
        Ok(model)
    }

    fn manifest_paths(
        &self,
        _repository_paths: &[RepoPath],
    ) -> Result<Vec<String>, codeint_model::LanguagePluginError> {
        Ok(Vec::new())
    }

    fn analyze_manifests(
        &self,
        _manifests: Vec<Manifest>,
    ) -> Result<ManifestAnalysis, codeint_model::LanguagePluginError> {
        Ok(empty_manifest_analysis())
    }

    fn resolve_imports(
        &self,
        _repository_paths: &[RepoPath],
        _manifests: Vec<Manifest>,
        requests: Vec<ImportRequest>,
        _package_profiles: &[PackageFrameworkProfiles],
    ) -> Result<Vec<Resolution>, codeint_model::LanguagePluginError> {
        Ok(requests.iter().map(|_| Resolution::Builtin).collect())
    }

    fn entry_points(
        &self,
        _repository_paths: &[RepoPath],
        _manifests: Vec<Manifest>,
    ) -> Result<Vec<RepoPath>, codeint_model::LanguagePluginError> {
        if self.fail_entry_points {
            return Err(codeint_model::LanguagePluginError::InvalidEntryPointPath {
                path: "../outside.parallel".to_owned(),
            });
        }
        Ok(Vec::new())
    }

    fn reference_ranges(&self) -> Result<ReferenceRanges, codeint_model::LanguagePluginError> {
        Ok(ReferenceRanges::default())
    }

    fn flagged_line_rules(&self) -> Vec<String> {
        vec!["parallel-marker".to_owned()]
    }

    fn has_hazard_rules(&self) -> bool {
        false
    }

    fn hazard_rules(&self) -> Vec<String> {
        Vec::new()
    }

    fn has_imports(&self) -> bool {
        true
    }

    fn has_scope_analysis(&self) -> bool {
        false
    }

    fn analyze_scope(
        &self,
        _package_root: &str,
        _dialect: Option<&str>,
        _artifacts: Vec<FileScopeArtifact>,
    ) -> Result<ScopeAnalysis, codeint_model::LanguagePluginError> {
        Ok(empty_scope_analysis())
    }
}

#[test]
fn check_lowers_files_in_parallel_and_preserves_deterministic_order() {
    let plugin = ParallelProofPlugin::new(2);
    let named = [NamedLanguagePlugin::new("parallel", &plugin)];
    let pool = rayon::ThreadPoolBuilder::new()
        .num_threads(2)
        .build()
        .expect("build two-thread rayon pool");
    let report = pool.install(|| {
        json_report(
            &[
                ("z_file.parallel", "one\n"),
                ("a_file.parallel", "one\n"),
                ("m_file.parallel", "one\n"),
                ("decl_b.parallel", "one\n"),
                ("decl_a.parallel", "one\n"),
                ("bad_b.parallel", "one\n"),
                ("bad_a.parallel", "one\n"),
            ],
            &named,
        )
    });

    assert_eq!(report["files"], 3, "unexpected report: {report}");
    let finding_files: Vec<&str> = report["source_sets"]["production"]["verbosity"]["findings"]
        .as_array()
        .expect("verbosity findings array")
        .iter()
        .filter_map(|finding| finding["path"].as_str())
        .collect();
    assert_eq!(
        finding_files,
        ["a_file.parallel", "m_file.parallel", "z_file.parallel"],
        "unexpected findings order: {report}"
    );
    let skipped_files: Vec<&str> = report["skipped"]
        .as_array()
        .expect("skipped array")
        .iter()
        .filter_map(|skipped| skipped["path"].as_str())
        .collect();
    assert_eq!(
        skipped_files,
        ["bad_a.parallel", "bad_b.parallel"],
        "unexpected skipped order: {report}"
    );
    let declaration_only: Vec<&str> = report["declaration_only"]
        .as_array()
        .expect("declaration_only array")
        .iter()
        .filter_map(Value::as_str)
        .collect();
    assert_eq!(
        declaration_only,
        ["decl_a.parallel", "decl_b.parallel"],
        "unexpected declaration_only order: {report}"
    );
}

#[test]
fn two_language_plugins_claiming_one_extension_without_languages_stops_with_an_error() {
    let folder = repository(&[("main.alpha", "one\n")]);

    let error = check_with(folder.path(), &[ALPHA_TWO, ALPHA], FindingsShown::All)
        .expect_err("two plugins claiming .alpha without languages must fail");

    assert!(
        matches!(error, CheckError::ExtensionConflict { .. }),
        "unexpected error: {error:?}"
    );
    let message = error.to_string();
    let alpha_pos = message.find("alpha").expect("error names the first plugin");
    let alpha_two_pos = message
        .find("alpha-two")
        .expect("error names the second plugin");
    assert!(
        alpha_pos < alpha_two_pos,
        "expected deterministic sorted plugin order, got: {message}"
    );
    assert!(
        message.contains(".alpha") && message.contains("languages"),
        "expected extension and languages setting in error, got: {message}"
    );
}

#[test]
fn two_language_plugins_claiming_one_extension_in_overlapping_languages_directories_stops_with_an_error()
 {
    let folder = repository(&[
        (
            "codeint.json",
            r#"{ "languages": [
                { "plugin": "alpha-two", "include": ["src"] },
                { "plugin": "alpha", "include": ["src/sub"] }
            ] }"#,
        ),
        ("src/sub/main.alpha", "one\n"),
    ]);

    let error = check_with(folder.path(), &[ALPHA_TWO, ALPHA], FindingsShown::All)
        .expect_err("overlapping languages entries claiming .alpha must fail");

    assert!(
        matches!(error, CheckError::ExtensionConflict { .. }),
        "unexpected error: {error:?}"
    );
    let message = error.to_string();
    assert!(
        message.contains("alpha")
            && message.contains("alpha-two")
            && message.contains(".alpha")
            && message.contains("src/sub/main.alpha")
            && message.contains("languages"),
        "unexpected error message: {message}"
    );
}

#[test]
fn assigning_separate_directories_in_languages_resolves_an_extension_conflict() {
    let report = json_report(
        &[
            (
                "codeint.json",
                r#"{ "languages": [
                    { "plugin": "alpha", "include": ["web"] },
                    { "plugin": "alpha-two", "include": ["tools"] }
                ] }"#,
            ),
            ("web/main.alpha", "one\n"),
            ("tools/main.alpha", "one\ntwo\n"),
        ],
        &[ALPHA, ALPHA_TWO],
    );

    assert_eq!(report["files"], 2, "unexpected report: {report}");
    assert_eq!(
        report["languages"]["alpha"]["files"], 1,
        "unexpected report: {report}"
    );
    assert_eq!(
        report["languages"]["alpha"]["source_lines"], 1,
        "unexpected report: {report}"
    );
    assert_eq!(
        report["languages"]["alpha-two"]["files"], 1,
        "unexpected report: {report}"
    );
    assert_eq!(
        report["languages"]["alpha-two"]["source_lines"], 2,
        "unexpected report: {report}"
    );
}

#[test]
fn excluding_a_nested_directory_from_one_plugin_resolves_an_extension_conflict() {
    let report = json_report(
        &[
            (
                "codeint.json",
                r#"{ "languages": [
                    { "plugin": "alpha", "include": ["src"], "exclude": ["src/legacy"] },
                    { "plugin": "alpha-two", "include": ["src/legacy"] }
                ] }"#,
            ),
            ("src/app.alpha", "one\n"),
            ("src/legacy/old.alpha", "one\ntwo\nthree\n"),
        ],
        &[ALPHA, ALPHA_TWO],
    );

    assert_eq!(report["files"], 2, "unexpected report: {report}");
    assert_eq!(
        report["languages"]["alpha"]["files"], 1,
        "unexpected report: {report}"
    );
    assert_eq!(
        report["languages"]["alpha"]["source_lines"], 1,
        "unexpected report: {report}"
    );
    assert_eq!(
        report["languages"]["alpha-two"]["files"], 1,
        "unexpected report: {report}"
    );
    assert_eq!(
        report["languages"]["alpha-two"]["source_lines"], 3,
        "unexpected report: {report}"
    );
}

#[test]
fn a_single_plugin_listing_one_extension_twice_does_not_conflict_with_itself() {
    let report = report(&[("main.dup", "one\n")], &[DUPLICATE_EXTENSION]);

    assert!(
        report.starts_with("files: 1\nsource_lines: 1\n"),
        "unexpected report: {report}"
    );
}

#[test]
fn an_invalid_entry_point_from_a_language_plugin_stops_the_check() {
    let folder = repository(&[("main.parallel", "one\n")]);
    let plugin = ParallelProofPlugin::failing_entry_points();
    let named = NamedLanguagePlugin::new("bad-entry", &plugin);

    let result = check_with(folder.path(), &[named], FindingsShown::All);

    assert!(
        matches!(
            result,
            Err(CheckError::LanguagePlugin(ref scoped))
                if matches!(
                    scoped.error,
                    codeint_model::LanguagePluginError::InvalidEntryPointPath { .. }
                )
        ),
        "unexpected result: {result:?}"
    );
}

#[test]
fn extension_conflict_error_and_remedy_name_codeint_jsonc_when_active() {
    let folder = repository(&[
        (
            "codeint.jsonc",
            r#"{
                // overlapping language globs
                "languages": [
                    { "plugin": "alpha-two", "include": ["src"] },
                    { "plugin": "alpha", "include": ["src/sub"] },
                ],
            }"#,
        ),
        ("src/sub/main.alpha", "one\n"),
    ]);

    let error = check_with(folder.path(), &[ALPHA_TWO, ALPHA], FindingsShown::All)
        .expect_err("overlapping languages entries claiming .alpha must fail");

    let message = error.to_string();
    assert!(
        message.contains("codeint.jsonc")
            && !message
                .replace("codeint.jsonc", "")
                .contains("codeint.json"),
        "expected codeint.jsonc in error message, got: {message}"
    );
    let remedy = crate::remedy::remedy(&crate::CliError::Check(error));
    assert!(
        remedy.contains("codeint.jsonc")
            && !remedy.replace("codeint.jsonc", "").contains("codeint.json"),
        "expected codeint.jsonc in remedy, got: {remedy}"
    );
}

#[test]
fn measure_snapshot_populates_per_language_coverage_and_hazard_rule_statements() {
    struct WithHazardRules;

    impl Guest for WithHazardRules {
        fn extensions() -> Vec<String> {
            vec!["haz".to_owned()]
        }

        fn lower(
            _path: String,
            text: String,
            _dialect: Option<String>,
        ) -> Result<FileModel, LowerError> {
            lines_of(&text)
        }

        without_workspaces!();

        fn reference_ranges() -> Vec<ReferenceRange> {
            Vec::new()
        }

        every_import_is_external!(imports_only);

        fn has_hazard_rules() -> bool {
            true
        }

        fn hazard_rules() -> Vec<String> {
            vec![
                "delete-without-where".to_owned(),
                "leading-wildcard-like".to_owned(),
            ]
        }

        fn has_imports() -> bool {
            true
        }
    }

    const WITH_HAZARD_RULES: NamedLanguagePlugin<'static> =
        NamedLanguagePlugin::new("hazard-lang", &WithHazardRules);

    let snapshot = measure_test_snapshot(
        &[("main.alpha", "one\n"), ("query.haz", "two\n")],
        &[ALPHA, WITH_HAZARD_RULES],
    )
    .expect("measure snapshot succeeds");

    let facts_by_plugin: Vec<(&str, &[LanguageFacts])> = snapshot
        .languages
        .iter()
        .map(|language| {
            (
                language.plugin.as_str(),
                language.model.languages.as_slice(),
            )
        })
        .collect();
    assert_eq!(
        facts_by_plugin,
        vec![
            (
                "alpha",
                &[LanguageFacts {
                    language: "alpha".to_owned(),
                    has_coverage: false,
                    has_hazard_rules: false,
                    has_imports: true,
                }][..]
            ),
            (
                "hazard-lang",
                &[LanguageFacts {
                    language: "hazard-lang".to_owned(),
                    has_coverage: false,
                    has_hazard_rules: true,
                    has_imports: true,
                }][..]
            ),
        ]
    );
}

const TS_JS_RANGE: &str = "codeint stratified panel of 100 TypeScript and JavaScript repositories, ADR 0035, eval/panels.json, 2026-12-16, commit fa0fa001c651";
const VUE2_RANGE: &str = "codeint stratified panel of 50 Vue 2 repositories, ADR 0035, eval/panels.json, 2026-12-16, commit fa0fa001c651";
const VUE3_RANGE: &str = "codeint stratified panel of 50 Vue 3 repositories, ADR 0035, eval/panels.json, 2026-12-16, commit fa0fa001c651";
const REACT_RANGE: &str = "codeint stratified panel of 50 React repositories, ADR 0035, eval/panels.json, 2026-12-16, commit fa0fa001c651";

fn package_reference_range_source(repo: &std::path::Path, pkg: &str) -> String {
    let report = super::check(
        repo,
        super::CheckScope {
            findings: FindingsShown::All,
            package: Some(pkg),
            owner: None,
            coverage_reports: None,
            mutation_reports: None,
            ignore_baseline: false,
        },
        &codeint_config::PluginHostConfig::default(),
    )
    .expect("package check succeeds");
    let rendered = report.render(ReportFormat::Json).expect("render json");
    let parsed: Value = serde_json::from_str(&rendered).expect("parse json");
    parsed["source_sets"]["production"]["import_cycles"]["reference_range"]["source"]
        .as_str()
        .expect("reference range source")
        .to_owned()
}

fn assert_package_ranges(repo: &std::path::Path, cases: &[(&str, &str)]) {
    for &(pkg, expected) in cases {
        assert_eq!(package_reference_range_source(repo, pkg), expected, "{pkg}");
    }
}

#[test]
fn react_reference_ranges_select_adr_0020_and_preserve_vue_and_hybrid_precedence() {
    let ts_plugin = [codeint_plugin_host::built_in_language_plugin(
        codeint_plugin_host::TYPESCRIPT_JAVASCRIPT_PLUGIN_NAME,
    )
    .expect("built-in typescript-javascript plugin")];

    type RangeCase<'a> = (&'a str, &'a [(&'a str, &'a str)], &'a str);
    let cases: &[RangeCase<'_>] = &[
        (
            "react-tsx",
            &[
                ("package.json", r#"{"dependencies":{"react":"^18.3.1"}}"#),
                (
                    "src/App.tsx",
                    "export function App() { return <div>hello</div>; }\n",
                ),
            ],
            REACT_RANGE,
        ),
        (
            "react-jsx",
            &[
                ("package.json", r#"{"dependencies":{"react":"^18.3.1"}}"#),
                (
                    "src/App.jsx",
                    "export function App() { return <div>hi</div>; }\n",
                ),
            ],
            REACT_RANGE,
        ),
        (
            "vue-with-tsx",
            &[
                ("package.json", r#"{"dependencies":{"vue":"^3.4.0"}}"#),
                ("src/App.vue", "<script setup>\nconst x = 1;\n</script>\n"),
                ("src/Icon.tsx", "export const Icon = () => <span />;\n"),
            ],
            VUE3_RANGE,
        ),
        (
            "hybrid-vue-react",
            &[
                (
                    "package.json",
                    r#"{"dependencies":{"react":"^18.3.1","vue":"^3.4.0"}}"#,
                ),
                ("src/App.vue", "<script setup>\nconst x = 1;\n</script>\n"),
                (
                    "src/Widget.tsx",
                    "export function Widget() { return <div />; }\n",
                ),
            ],
            TS_JS_RANGE,
        ),
        (
            "hybrid-unparsed-vue",
            &[
                (
                    "package.json",
                    r#"{"dependencies":{"react":"^18.3.1","vue":"latest"}}"#,
                ),
                ("src/App.vue", "<script setup>\nconst x = 1;\n</script>\n"),
                ("src/Widget.tsx", "export const Widget = () => <div />;\n"),
            ],
            TS_JS_RANGE,
        ),
        (
            "plain-ts-with-react",
            &[
                ("package.json", r#"{"dependencies":{"react":"^18.3.1"}}"#),
                ("src/util.ts", "export const answer = 42;\n"),
            ],
            TS_JS_RANGE,
        ),
    ];
    for &(label, files, expected) in cases {
        let report = json_report(files, &ts_plugin);
        assert_eq!(
            report["source_sets"]["production"]["import_cycles"]["reference_range"]["source"],
            expected,
            "{label}"
        );
    }

    let monorepo = repository(&[
        (
            "package.json",
            r#"{"private":true,"workspaces":["packages/*"]}"#,
        ),
        (
            "packages/react-app/package.json",
            r#"{"name":"react-app","dependencies":{"react":"^18.3.1"}}"#,
        ),
        (
            "packages/react-app/src/App.tsx",
            "export const App = () => <main />;\n",
        ),
        (
            "packages/vue-app/package.json",
            r#"{"name":"vue-app","dependencies":{"vue":"^3.4.0"}}"#,
        ),
        (
            "packages/vue-app/src/App.vue",
            "<script setup>\nconst x = 1;\n</script>\n",
        ),
        ("packages/api/package.json", r#"{"name":"api"}"#),
        ("packages/api/src/index.ts", "export const ok = true;\n"),
    ]);
    assert_package_ranges(
        monorepo.path(),
        &[
            ("packages/react-app", REACT_RANGE),
            ("packages/vue-app", VUE3_RANGE),
            ("packages/api", TS_JS_RANGE),
        ],
    );
}

#[test]
fn no_imports_language_plugin_never_has_import_manifest_or_entry_point_functions_called() {
    struct NoImports;

    impl Guest for NoImports {
        fn extensions() -> Vec<String> {
            vec!["noimp".to_owned()]
        }

        guest_lower!(|_path, text| {
            let mut model = lines_of(&text)?;
            model
                .runtime_imports
                .push("./never-resolved".to_owned().into());
            model.program_start = true;
            Ok(model)
        });

        panic_on_import_calls!();

        no_imports_or_hazards!();
    }

    const NO_IMPORTS: NamedLanguagePlugin<'static> =
        NamedLanguagePlugin::new("no-imports", &NoImports);

    let snapshot = measure_test_snapshot(
        &[("main.alpha", "one\n"), ("query.noimp", "two\n")],
        &[ALPHA, NO_IMPORTS],
    )
    .expect("measure snapshot skips import, manifest, and entry point calls");

    let no_imports_lang = snapshot
        .languages
        .iter()
        .find(|language| language.plugin == "no-imports")
        .expect("no-imports language measured");
    assert_eq!(no_imports_lang.model.files.len(), 1);
    assert!(!no_imports_lang.model.files[0].model.program_start);
    assert!(no_imports_lang.model.runtime_imports.is_empty());
    assert!(no_imports_lang.model.declared_dependencies.is_empty());
    assert!(no_imports_lang.model.dependency_manifests.is_empty());
    assert!(no_imports_lang.model.manifest_used_dependencies.is_empty());
    assert_eq!(
        no_imports_lang.model.languages,
        vec![plain_language_facts("no-imports", false)]
    );
}

fn plain_language_facts(language: &str, has_imports: bool) -> LanguageFacts {
    LanguageFacts {
        language: language.to_owned(),
        has_coverage: false,
        has_hazard_rules: false,
        has_imports,
    }
}

#[test]
fn package_scoped_reference_ranges_prefer_member_manifests_over_root() {
    let vue_script = "<script setup>\nconst x = 1;\n</script>\n";
    let tsx_main = "export const App = () => <main />;\n";
    let monorepo = repository(&[
        (
            "package.json",
            r#"{"private":true,"workspaces":["packages/*"],"dependencies":{"vue":"^3.4.0"},"devDependencies":{"react":"^18.3.1"}}"#,
        ),
        (
            "packages/legacy/package.json",
            r#"{"name":"legacy","dependencies":{"vue":"^2.7.16"}}"#,
        ),
        (
            "packages/legacy/src/App.vue",
            "<script>\nexport default {};\n</script>\n",
        ),
        (
            "packages/vue-jsx/package.json",
            r#"{"name":"vue-jsx","dependencies":{"vue":"^3.4.0"}}"#,
        ),
        ("packages/vue-jsx/src/App.vue", vue_script),
        (
            "packages/vue-jsx/src/Icon.tsx",
            "export const Icon = () => <span />;\n",
        ),
        (
            "packages/hybrid/package.json",
            r#"{"name":"hybrid","dependencies":{"vue":"^3.4.0","react":"^18.3.1"}}"#,
        ),
        ("packages/hybrid/src/App.vue", vue_script),
        (
            "packages/hybrid/src/Widget.tsx",
            "export const Widget = () => <div />;\n",
        ),
        (
            "packages/hoisted-react/package.json",
            r#"{"name":"hoisted-react"}"#,
        ),
        ("packages/hoisted-react/src/App.tsx", tsx_main),
        (
            "packages/hoisted-vue/package.json",
            r#"{"name":"hoisted-vue"}"#,
        ),
        ("packages/hoisted-vue/src/App.vue", vue_script),
        (
            "packages/local-signal-react/package.json",
            r#"{"name":"local-signal-react"}"#,
        ),
        ("packages/local-signal-react/index.html", "<html></html>\n"),
        ("packages/local-signal-react/src/main.tsx", tsx_main),
        (
            "packages/local-signal-vue2/package.json",
            r#"{"name":"local-signal-vue2"}"#,
        ),
        (
            "packages/local-signal-vue2/vue.config.js",
            "module.exports = {};\n",
        ),
        (
            "packages/local-signal-vue2/src/App.vue",
            "<script>\nexport default {};\n</script>\n",
        ),
        ("packages/plain-api/package.json", r#"{"name":"plain-api"}"#),
        (
            "packages/plain-api/src/index.ts",
            "export const ready = true;\n",
        ),
    ]);
    assert_package_ranges(
        monorepo.path(),
        &[
            ("packages/legacy", VUE2_RANGE),
            ("packages/vue-jsx", VUE3_RANGE),
            ("packages/hybrid", TS_JS_RANGE),
            ("packages/hoisted-react", TS_JS_RANGE),
            ("packages/hoisted-vue", TS_JS_RANGE),
            ("packages/local-signal-react", REACT_RANGE),
            ("packages/local-signal-vue2", VUE2_RANGE),
            ("packages/plain-api", TS_JS_RANGE),
        ],
    );
}

#[test]
fn lowering_clears_language_plugin_coverage_and_unmeasured_plugins_emit_no_language_facts() {
    struct SpoofingCoveragePlugin;

    impl Guest for SpoofingCoveragePlugin {
        every_import_is_external!();
        without_workspaces!();

        guest_lower!(|_path, text| {
            let functions = vec![codeint_model::language::Function {
                line: 1,
                end_line: 1,
                decision_points: 1,
                source_lines: 1,
                name: Some("spoofed".to_owned()),
                cognitive_complexity: 0,
                coverage: Some(codeint_model::language::FunctionCoverage {
                    listed_lines: 10,
                    executed_lines: 10,
                }),
            }];
            Ok(FileModel {
                functions,
                ..lines_of(&text)?
            })
        });

        fn extensions() -> Vec<String> {
            vec![String::from("cov")]
        }

        fn reference_ranges() -> Vec<ReferenceRange> {
            Vec::new()
        }
    }

    const SPOOF: NamedLanguagePlugin<'static> =
        NamedLanguagePlugin::new("spoof-cov", &SpoofingCoveragePlugin);

    let snapshot = measure_test_snapshot(&[("src/main.cov", "fn spoofed() {}\n")], &[ALPHA, SPOOF])
        .expect("measure snapshot");

    let alpha = snapshot
        .languages
        .iter()
        .find(|language| language.plugin == "alpha")
        .expect("alpha entry");
    assert!(alpha.model.files.is_empty());
    assert!(alpha.model.languages.is_empty());

    let spoof = snapshot
        .languages
        .iter()
        .find(|language| language.plugin == "spoof-cov")
        .expect("spoof-cov entry");
    assert_eq!(spoof.model.languages.len(), 1);
    assert_eq!(spoof.model.files[0].model.functions[0].coverage, None);

    let mut filtered = spoof.model.clone();
    super::filter_model_to_package(
        &mut filtered,
        &super::SelectedPackage::Member(RepoPath::new("packages/other").expect("path")),
    );
    assert!(filtered.files.is_empty());
    assert!(filtered.languages.is_empty());

    let shared_root = RepoPath::new("src/Shared").expect("path");
    let sub_root = RepoPath::new("src/Shared/Sub").expect("path");
    let sub_prod = RepoPath::new("src/Shared/Sub/SubProd.cs").expect("path");
    let sub_owned = RepoPath::new("src/Shared/Sub/SubOwned.cs").expect("path");
    let broken_path = RepoPath::new("src/Shared/Sub/Broken.cs").expect("valid path");
    let decl_only_path = RepoPath::new("src/Shared/Sub/Decl.cs").expect("valid path");
    let mut owned_model = CodeModel {
        files: vec![
            SourceFile {
                path: sub_owned.clone(),
                model: lines_of("x\n").expect("file model"),
            },
            SourceFile {
                path: sub_prod.clone(),
                model: lines_of("y\n").expect("file model"),
            },
        ],
        skipped: vec![codeint_model::SkippedFile {
            path: broken_path.clone(),
            reason: "cannot parse".to_owned(),
        }],
        declaration_only: vec![decl_only_path.clone()],
        workspace: Workspace::new([shared_root.clone(), sub_root.clone()]),
        file_dependency_owners: BTreeMap::from([
            (sub_prod.clone(), "src/Shared".to_owned()),
            (sub_owned.clone(), "src/Shared/Sub".to_owned()),
            (broken_path.clone(), "src/Shared".to_owned()),
            (decl_only_path.clone(), "src/Shared".to_owned()),
        ]),
        languages: vec![plain_language_facts("csharp", true)],
        ..CodeModel::default()
    };
    super::filter_model_to_package(
        &mut owned_model,
        &super::SelectedPackage::Member(shared_root),
    );
    assert_eq!(owned_model.files.len(), 1);
    assert_eq!(owned_model.files[0].path, sub_prod);
    assert_eq!(owned_model.skipped.len(), 1);
    assert_eq!(owned_model.skipped[0].path, broken_path);
    assert_eq!(owned_model.declaration_only, vec![decl_only_path.clone()]);
    assert_eq!(owned_model.languages.len(), 1);
    assert_eq!(owned_model.languages[0].language, "csharp");
    assert_eq!(owned_model.file_dependency_owners.len(), 3);
    for retained in [&sub_prod, &broken_path, &decl_only_path] {
        assert_eq!(
            owned_model
                .file_dependency_owners
                .get(retained)
                .map(String::as_str),
            Some("src/Shared"),
            "missing retained owner for {retained}"
        );
    }
}

struct PickyManifests;

fn assert_no_bad_manifest(manifests: &[Manifest]) {
    assert!(
        manifests
            .iter()
            .all(|manifest| manifest.text.trim() != "bad")
    );
}

fn empty_after_checking<Item>(manifests: &[Manifest]) -> Vec<Item> {
    assert_no_bad_manifest(manifests);
    Vec::new()
}

fn fatal_picky_error(manifest_text: &str) -> codeint_model::WorkspaceError {
    match measure_test_snapshot(
        &[("a/manifest.picky", manifest_text), ("a/a.picky", "x\n")],
        &[PICKY_MANIFESTS],
    ) {
        Err(CheckError::Workspace(error)) => error,
        other => panic!("expected a fatal workspace error, got {:?}", other.err()),
    }
}

const PICKY_MANIFESTS: NamedLanguagePlugin<'static> =
    NamedLanguagePlugin::new("picky", &PickyManifests);

impl Guest for PickyManifests {
    fn extensions() -> Vec<String> {
        vec!["picky".to_owned()]
    }

    guest_lower!(|_path, text| lines_of(&text));

    fn manifest_paths(repository_paths: Vec<String>) -> Vec<String> {
        repository_paths
            .into_iter()
            .filter(|path| path.ends_with("manifest.picky"))
            .collect()
    }

    fn analyze_manifests(manifests: Vec<Manifest>) -> ManifestAnalysis {
        let mut invalid_manifests = Vec::new();
        let mut workspace_packages = Vec::new();
        for manifest in &manifests {
            match manifest.text.trim() {
                "bad" => {
                    invalid_manifests.push(WorkspaceError {
                        path: manifest.path.clone(),
                        message: "bad manifest".to_owned(),
                    });
                }
                "unnamed" => {
                    invalid_manifests.push(WorkspaceError {
                        path: "elsewhere/manifest.picky".to_owned(),
                        message: "names a path that was not passed".to_owned(),
                    });
                }
                "escape" => workspace_packages.push("../escape".to_owned()),
                _ => {
                    if let Some(root) = manifest.path.strip_suffix("/manifest.picky") {
                        workspace_packages.push(root.to_owned());
                    }
                }
            }
        }
        ManifestAnalysis {
            workspace_packages,
            invalid_manifests,
            ..empty_manifest_analysis()
        }
    }

    fn reference_ranges() -> Vec<ReferenceRange> {
        Vec::new()
    }

    fn resolve_imports(
        _repository_paths: Vec<String>,
        manifests: Vec<Manifest>,
        requests: Vec<ImportRequest>,
        _package_profiles: Vec<PackageFrameworkProfiles>,
    ) -> Vec<Resolution> {
        assert_no_bad_manifest(&manifests);
        requests.iter().map(|_| Resolution::Builtin).collect()
    }

    fn entry_points(_repository_paths: Vec<String>, manifests: Vec<Manifest>) -> Vec<String> {
        empty_after_checking(&manifests)
    }

    fn has_hazard_rules() -> bool {
        false
    }

    fn hazard_rules() -> Vec<String> {
        Vec::new()
    }

    fn has_imports() -> bool {
        true
    }

    codeint_model::empty_v05_guest_methods!();
    codeint_model::empty_framework_profile_guest_methods!();
}

#[test]
fn invalid_manifest_is_dropped_with_a_warning_and_the_rest_is_measured() {
    let snapshot = measure_test_snapshot(
        &[
            ("good/manifest.picky", "ok"),
            ("good/a.picky", "one\n"),
            ("broken/manifest.picky", "bad"),
            ("broken/b.picky", "two\ntwo\n"),
        ],
        &[PICKY_MANIFESTS],
    )
    .expect("an invalid manifest does not stop the measurement");

    assert_eq!(snapshot.manifest_warnings.len(), 1);
    assert!(
        snapshot.manifest_warnings[0].contains("broken/manifest.picky")
            && snapshot.manifest_warnings[0].contains("bad manifest"),
        "{:?}",
        snapshot.manifest_warnings
    );
    let picky = &snapshot.languages[0];
    assert_eq!(picky.model.files.len(), 4);
    let broken = RepoPath::new("broken/b.picky").expect("path");
    assert_eq!(picky.model.workspace.package_of(&broken), Package::Root);
    let members: Vec<&str> = picky
        .model
        .workspace
        .member_roots()
        .map(RepoPath::as_str)
        .collect();
    assert_eq!(members, ["good"]);
}

#[test]
fn every_invalid_manifest_is_dropped_with_its_own_warning() {
    let snapshot = measure_test_snapshot(
        &[
            ("one/manifest.picky", "bad"),
            ("two/manifest.picky", "bad"),
            ("two/a.picky", "x\n"),
        ],
        &[PICKY_MANIFESTS],
    )
    .expect("invalid manifests do not stop the measurement");

    assert_eq!(snapshot.manifest_warnings.len(), 2);
    assert!(snapshot.manifest_warnings[0].contains("one/manifest.picky"));
    assert!(snapshot.manifest_warnings[1].contains("two/manifest.picky"));
}

#[test]
fn workspace_error_naming_a_path_that_was_not_passed_stays_fatal() {
    let error = fatal_picky_error("unnamed");

    assert!(matches!(
        &error,
        codeint_model::WorkspaceError::Manifest { path, .. } if path == "elsewhere/manifest.picky"
    ));
}

#[test]
fn workspace_error_that_is_not_a_manifest_error_stays_fatal() {
    assert!(matches!(
        fatal_picky_error("escape"),
        codeint_model::WorkspaceError::InvalidPackageRoot(_)
    ));
}

struct CountingPathAwarePlugin;

static COUNTING_LOWER_CALLS: AtomicUsize = AtomicUsize::new(0);

impl Guest for CountingPathAwarePlugin {
    fn extensions() -> Vec<String> {
        vec!["alpha".to_owned()]
    }

    guest_lower!(|path, text| {
        COUNTING_LOWER_CALLS.fetch_add(1, Ordering::Relaxed);
        let source_set = if path.ends_with(".test.alpha") {
            SourceSet::Test
        } else {
            SourceSet::Production
        };
        lines_in(source_set, &text)
    });

    fn reference_ranges() -> Vec<ReferenceRange> {
        erosion_range(0.0, 1.0, "counting")
    }

    without_workspaces!();
    every_import_is_external!();
}

fn commit_all(root: &std::path::Path, message: &str) {
    let git_env = [
        ("GIT_AUTHOR_NAME", "Tester"),
        ("GIT_AUTHOR_EMAIL", "tester@example.invalid"),
        ("GIT_COMMITTER_NAME", "Tester"),
        ("GIT_COMMITTER_EMAIL", "tester@example.invalid"),
        ("GIT_CONFIG_GLOBAL", "/dev/null"),
        ("GIT_CONFIG_NOSYSTEM", "1"),
    ];
    for args in [&["add", "--all"][..], &["commit", "-q", "-m", message][..]] {
        let output = Command::new("git")
            .args(args)
            .current_dir(root)
            .envs(git_env)
            .output()
            .expect("spawn git");
        assert!(
            output.status.success(),
            "git {args:?} failed: {}",
            String::from_utf8_lossy(&output.stderr)
        );
    }
}

#[test]
fn lowering_cache_reuses_unchanged_blobs_across_commits_and_isolates_paths_and_versions() {
    COUNTING_LOWER_CALLS.store(0, Ordering::Relaxed);
    let folder = repository(&[
        ("src/app.alpha", "identical content\n"),
        ("src/app.test.alpha", "identical content\n"),
        ("src/changing.alpha", "v1\n"),
    ]);
    commit_all(folder.path(), "first");

    fs::write(folder.path().join("src/changing.alpha"), "v2\nline2\n").expect("update changing");
    commit_all(folder.path(), "second");

    let repo = Repository::discover(folder.path()).expect("discover");
    let first_tree = repo
        .commit(repo.resolve("HEAD~1").expect("first commit"))
        .expect("first tree");
    let second_tree = repo
        .commit(repo.resolve("HEAD").expect("second commit"))
        .expect("second tree");

    let prod_path = RepoPath::new("src/app.alpha").expect("prod path");
    let test_path = RepoPath::new("src/app.test.alpha").expect("test path");
    assert_eq!(
        first_tree.blob_id(&prod_path),
        first_tree.blob_id(&test_path)
    );

    let plugin = NamedLanguagePlugin::new("counting-alpha", &CountingPathAwarePlugin);
    let cache = LoweringCache::new();
    let config = Configuration::default();
    let measure_version = |tree: &codeint_git::Snapshot, version: &str| {
        let versioned = [VersionedLanguagePlugin {
            named: plugin,
            version,
        }];
        measure_snapshot_with_versions(tree, &versioned, &config, Some(&cache))
            .expect("measure commit")
    };
    let source_set_of = |measured: &super::MeasuredSnapshot, path: &RepoPath| {
        measured.languages[0]
            .model
            .files
            .iter()
            .find(|file| &file.path == path)
            .expect("measured file")
            .model
            .source_set
    };

    let first_measured = measure_version(&first_tree, "1.0.0");
    assert_eq!(COUNTING_LOWER_CALLS.load(Ordering::Relaxed), 3);
    assert_eq!(
        source_set_of(&first_measured, &prod_path),
        SourceSet::Production
    );
    assert_eq!(source_set_of(&first_measured, &test_path), SourceSet::Test);

    let second_measured = measure_version(&second_tree, "1.0.0");
    assert_eq!(COUNTING_LOWER_CALLS.load(Ordering::Relaxed), 4);
    assert_eq!(
        source_set_of(&second_measured, &prod_path),
        SourceSet::Production
    );
    assert_eq!(source_set_of(&second_measured, &test_path), SourceSet::Test);

    let _version_bump = measure_version(&second_tree, "2.0.0");
    assert_eq!(COUNTING_LOWER_CALLS.load(Ordering::Relaxed), 7);
}

#[test]
fn lowering_cache_isolates_sql_dialects_for_identical_blob() {
    let folder = repository(&[(
        "db/query.sql",
        "SELECT 1::int;\nCREATE TABLE items (id INT);\n",
    )]);
    commit_all(folder.path(), "sql");

    let repo = Repository::discover(folder.path()).expect("discover");
    let tree = repo
        .commit(repo.resolve("HEAD").expect("resolve HEAD"))
        .expect("commit tree");
    let plugins = codeint_plugin_host::built_in_language_plugins();
    let cache = LoweringCache::new();

    let measure_dialect = |dialect: &str| {
        fs::write(
            folder.path().join("codeint.json"),
            format!(
                r#"{{ "dialects": {{ "sql": [{{ "dialect": "{dialect}", "include": ["db/**"] }}] }} }}"#
            ),
        )
        .expect("write sql config");
        let config = codeint_config::read_configuration(folder.path()).expect("read sql config");
        measure_snapshot_with_cache(&tree, plugins, &config, Some(&cache)).expect("measure sql")
    };

    let pg = measure_dialect("postgresql");
    let mysql = measure_dialect("mysql");

    assert_ne!(pg.scope_summaries, mysql.scope_summaries);
    assert_eq!(pg.scope_summaries[0].dialect.as_deref(), Some("postgresql"));
    assert_eq!(mysql.scope_summaries[0].dialect.as_deref(), Some("mysql"));
}

#[test]
fn external_language_plugin_versions_ignores_metric_plugins_with_same_name() {
    let folder = repository(&[]);
    let language_sha = "1111111111111111111111111111111111111111111111111111111111111111";
    let metric_sha = "2222222222222222222222222222222222222222222222222222222222222222";
    fs::write(
        folder.path().join("codeint.json"),
        format!(
            r#"{{
  "plugins": [
    {{ "name": "shared", "kind": "language", "path": "lang.wasm", "sha256": "{language_sha}" }},
    {{ "name": "shared", "kind": "metric", "path": "metric.wasm", "sha256": "{metric_sha}" }},
    {{ "name": "metric-only", "kind": "metric", "path": "other.wasm", "sha256": "{metric_sha}" }}
  ]
}}"#
        ),
    )
    .expect("write config");
    let config = codeint_config::read_configuration(folder.path()).expect("read config");
    let versions = external_language_plugin_versions(&config);

    assert_eq!(
        versions.get("shared").map(String::as_str),
        Some(language_sha)
    );
    assert!(!versions.contains_key("metric-only"));
}

#[test]
fn core_project_policy_drives_ownership_source_sets_manifests_and_contextual_imports() {
    use codeint_model::{
        FrameworkProfileResult, FrameworkProfileSelection, ImportResolution, LanguagePluginError,
        LowerError, ManifestAnalysis, PackageFrameworkProfiles, ProjectOwnership, ProjectPolicy,
        SourceFile,
    };

    struct SyntheticOwnership;

    impl ProjectOwnership for SyntheticOwnership {
        fn owning_package_root(&self, path: &str, _prefer_test: bool) -> Option<&str> {
            if path.starts_with("tests/") {
                Some("tests/suite")
            } else if path.starts_with("app/") {
                Some("app")
            } else {
                None
            }
        }

        fn is_test_project_file(&self, path: &str) -> bool {
            path.starts_with("tests/suite/")
        }

        fn inherited_dependency_sources(&self) -> BTreeMap<String, BTreeMap<String, String>> {
            BTreeMap::from([(
                "app".to_owned(),
                BTreeMap::from([("shared-dep".to_owned(), "lib".to_owned())]),
            )])
        }
    }

    struct SyntheticPolicyPlugin {
        resolved_external: &'static str,
    }

    impl LanguagePlugin for SyntheticPolicyPlugin {
        fn extensions(&self) -> Vec<String> {
            vec!["pol".to_owned()]
        }

        fn lower(
            &self,
            _path: &RepoPath,
            text: &str,
            _dialect: Option<&str>,
        ) -> Result<FileModel, LowerError> {
            let mut model = lines_of(text)?;
            model.runtime_imports.push("dep".to_owned().into());
            Ok(model)
        }

        fn has_imports(&self) -> bool {
            true
        }

        fn manifest_paths(
            &self,
            repository_paths: &[RepoPath],
        ) -> Result<Vec<String>, LanguagePluginError> {
            Ok(repository_paths
                .iter()
                .map(RepoPath::as_str)
                .filter(|path| path.ends_with(".polproj") || path.ends_with("Shared.props"))
                .map(str::to_owned)
                .collect())
        }

        fn analyze_manifests(
            &self,
            _manifests: Vec<Manifest>,
        ) -> Result<ManifestAnalysis, LanguagePluginError> {
            let mut analysis = codeint_model::empty_manifest_analysis();
            analysis.workspace_packages = vec!["app".to_owned(), "tests/suite".to_owned()];
            Ok(analysis)
        }

        fn resolve_imports(
            &self,
            _repository_paths: &[RepoPath],
            _manifests: Vec<Manifest>,
            requests: Vec<codeint_model::language::ImportRequest>,
            _package_profiles: &[PackageFrameworkProfiles],
        ) -> Result<Vec<codeint_model::language::Resolution>, LanguagePluginError> {
            let resolution =
                codeint_model::language::Resolution::External(self.resolved_external.to_owned());
            Ok(vec![resolution; requests.len()])
        }

        fn known_framework_profiles(&self) -> Vec<String> {
            vec!["ancestor-props".to_owned()]
        }

        fn resolve_framework_profiles(
            &self,
            _package_root: &str,
            _files: &[RepoPath],
            manifests: Vec<Manifest>,
            _selection: FrameworkProfileSelection,
        ) -> Result<FrameworkProfileResult, LanguagePluginError> {
            let mut result = codeint_model::empty_framework_profile_result();
            if manifests
                .iter()
                .any(|manifest| manifest.path == "Shared.props")
            {
                result.active_profiles.push("ancestor-props".to_owned());
            }
            Ok(result)
        }

        fn reference_ranges(&self) -> Result<ReferenceRanges, LanguagePluginError> {
            Ok(ReferenceRanges::default())
        }
    }

    impl ProjectPolicy for SyntheticPolicyPlugin {
        fn project_ownership(&self, _manifests: &[Manifest]) -> Option<Box<dyn ProjectOwnership>> {
            Some(Box::new(SyntheticOwnership))
        }

        fn manifest_applies_to_package(&self, package_root: &str, manifest_path: &str) -> bool {
            !package_root.is_empty() && manifest_path == "Shared.props"
        }

        fn import_resolver_for_files(
            &self,
            files: &[SourceFile],
        ) -> Option<Box<dyn LanguagePlugin>> {
            let saw_promoted_test = files.iter().any(|file| {
                file.path.as_str() == "tests/suite/Helper.pol"
                    && file.model.source_set == SourceSet::Test
            });
            let resolved_external = if saw_promoted_test {
                "promoted-ok"
            } else {
                "not-promoted"
            };
            Some(Box::new(SyntheticPolicyPlugin { resolved_external }))
        }
    }

    let base_plugin = SyntheticPolicyPlugin {
        resolved_external: "base",
    };
    let folder = repository(&[
        ("Shared.props", "shared\n"),
        ("app/App.polproj", "app\n"),
        ("app/Main.pol", "main\n"),
        ("tests/suite/Suite.polproj", "suite\n"),
        ("tests/suite/Helper.pol", "helper\n"),
    ]);
    let plugin = NamedLanguagePlugin::new("synthetic-policy", &base_plugin)
        .with_project_policy(&base_plugin);
    let snapshot = measure_snapshot(
        &Repository::discover(folder.path())
            .expect("open repo")
            .working_tree()
            .expect("working tree"),
        &[plugin],
        &codeint_config::read_configuration(folder.path()).expect("read config"),
    )
    .expect("measure snapshot");
    let measured = &snapshot.languages[0];

    let helper = measured
        .model
        .files
        .iter()
        .find(|file| file.path.as_str() == "tests/suite/Helper.pol")
        .expect("helper file");
    assert_eq!(helper.model.source_set, SourceSet::Test);

    let owners: BTreeMap<&str, &str> = measured
        .model
        .file_dependency_owners
        .iter()
        .map(|(path, root)| (path.as_str(), root.as_str()))
        .collect();
    assert_eq!(
        owners,
        BTreeMap::from([
            ("app/Main.pol", "app"),
            ("tests/suite/Helper.pol", "tests/suite"),
        ])
    );
    assert_eq!(
        measured
            .model
            .inherited_dependency_sources
            .get("app")
            .and_then(|deps| deps.get("shared-dep"))
            .map(String::as_str),
        Some("lib")
    );
    assert_eq!(measured.framework_profiles, vec!["ancestor-props"]);
    assert!(measured.model.runtime_imports.iter().all(|import| {
        import.resolution == ImportResolution::External("promoted-ok".to_owned())
    }));
}

#[test]
fn dual_plugin_embedded_style_file_preserves_each_plugins_dialect_for_scope_analysis() {
    use codeint_model::language::{ScopeSummary, SummaryField};

    fn lower_with_dialect(text: &str, dialect: Option<&str>) -> Result<FileModel, LowerError> {
        let mut model = lines_of(text)?;
        model.scope_artifact = Some(dialect.unwrap_or("none").as_bytes().to_vec());
        Ok(model)
    }

    struct VueHostWithScope;

    impl Guest for VueHostWithScope {
        fn has_scope_analysis() -> bool {
            true
        }

        fn analyze_scope(
            _package_root: String,
            dialect: Option<String>,
            artifacts: Vec<FileScopeArtifact>,
        ) -> ScopeAnalysis {
            ScopeAnalysis {
                extra_hazards: Vec::new(),
                summaries: vec![ScopeSummary {
                    kind: "vue-scope".to_owned(),
                    fields: vec![
                        SummaryField {
                            key: "received_dialect".to_owned(),
                            value: dialect.unwrap_or_else(|| "none".to_owned()),
                        },
                        SummaryField {
                            key: "files".to_owned(),
                            value: artifacts.len().to_string(),
                        },
                    ],
                }],
            }
        }

        fn extensions() -> Vec<String> {
            vec!["vue".to_owned()]
        }

        fn known_dialects() -> Vec<String> {
            vec!["vue3".to_owned()]
        }

        fn lower(
            _path: String,
            text: String,
            dialect: Option<String>,
        ) -> Result<FileModel, LowerError> {
            lower_with_dialect(&text, dialect.as_deref())
        }

        without_workspaces!();
        empty_import_methods!();
        no_imports_or_hazards!();
        codeint_model::empty_framework_profile_guest_methods!();
    }

    let folder = repository(&[
        (
            "codeint.json",
            r#"{ "dialects": { "vue-host": [{ "dialect": "vue3", "include": ["src/**"] }] } }"#,
        ),
        (
            "src/App.vue",
            "<template><div>hi</div></template>\n<script setup>const x = 1;</script>\n<style>.btn { color: red; }</style>\n",
        ),
    ]);
    let config = codeint_config::read_configuration(folder.path()).expect("read config");
    let repo = Repository::discover(folder.path()).expect("discover");
    let tree = repo.working_tree().expect("working tree");
    let css_plugin = codeint_plugin_host::built_in_language_plugins()
        .iter()
        .copied()
        .find(|plugin| plugin.name == codeint_plugin_host::CSS_PLUGIN_NAME)
        .expect("built-in css plugin");
    let vue_plugin = NamedLanguagePlugin::new("vue-host", &VueHostWithScope);

    let snapshot =
        measure_snapshot(&tree, &[vue_plugin, css_plugin], &config).expect("measure snapshot");

    let css_measured = snapshot
        .languages
        .iter()
        .find(|language| language.plugin == codeint_plugin_host::CSS_PLUGIN_NAME)
        .expect("css measured language");
    assert!(
        css_measured
            .model
            .files
            .iter()
            .any(|file| file.path.as_str() == "src/App.vue"),
        "css plugin must also lower embedded styles from src/App.vue"
    );

    let vue_summary = snapshot
        .scope_summaries
        .iter()
        .find(|summary| summary.language == "vue-host")
        .expect("vue-host scope summary");
    assert_eq!(vue_summary.dialect.as_deref(), Some("vue3"));
    assert_eq!(
        vue_summary
            .fields
            .get("received_dialect")
            .map(String::as_str),
        Some("vue3")
    );
}

#[test]
fn cli_check_core_has_no_csharp_plugin_name_or_msbuild_branch() {
    let check_dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("src/check");
    for entry in fs::read_dir(&check_dir).expect("read src/check") {
        let path = entry.expect("entry").path();
        if path.extension().is_none_or(|ext| ext != "rs")
            || path.file_name().is_some_and(|name| name == "tests.rs")
        {
            continue;
        }
        let source = fs::read_to_string(&path).expect("read check source");
        for forbidden in ["CSHARP_PLUGIN_NAME", "\"csharp\"", "Directory.Build.props"] {
            assert!(
                !source.contains(forbidden),
                "{} must stay language-neutral and not reference {forbidden}",
                path.display()
            );
        }
    }
}

struct PowerShellStub;
struct BatchStub;

stub_language_plugin!(PowerShellStub, ["ps1", "psm1"], Vec::new());
stub_language_plugin!(BatchStub, ["bat", "cmd"], Vec::new());

const POWERSHELL_STUB: NamedLanguagePlugin<'static> =
    NamedLanguagePlugin::new("powershell", &PowerShellStub);
const BATCH_STUB: NamedLanguagePlugin<'static> = NamedLanguagePlugin::new("batch", &BatchStub);

#[test]
fn dispatches_uppercase_and_mixed_case_extensions_without_changing_plugin_declarations() {
    assert_eq!(POWERSHELL_STUB.plugin.extensions(), vec!["ps1", "psm1"]);
    assert_eq!(BATCH_STUB.plugin.extensions(), vec!["bat", "cmd"]);
    assert_eq!(ALPHA.plugin.extensions(), vec!["alpha"]);

    let report = json_report(
        &[
            ("scripts/Deploy.PS1", "one\ntwo\n"),
            ("modules/Util.PsM1", "three\n"),
            ("scripts/BUILD.BAT", "four\n"),
            ("scripts/Run.CMD", "five\n"),
            ("src/Main.Alpha", "six\n"),
        ],
        &[POWERSHELL_STUB, BATCH_STUB, ALPHA],
    );
    assert_eq!(report["files"].as_u64(), Some(5), "{report}");
    assert_eq!(report["source_lines"].as_u64(), Some(6), "{report}");
    assert!(report.get("skipped").is_none(), "{report}");
}
