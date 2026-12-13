use codeint_model::language::Function;
use codeint_model::{
    FunctionCoverage, LanguageFacts, Package, RepoPath, SourceFile, SourceSet, SourceSetModel,
    Token, TokenKind, Workspace, token_text_hash,
};

use super::{Crap, crap_score};
use crate::test_support::{empty_source_file, repo_path};
use crate::thresholds::ThresholdPolicy;

fn make_fn(
    name: &str,
    span: (u32, u32),
    decision_points: u32,
    source_lines: u32,
    coverage: Option<(u32, u32)>,
) -> Function {
    Function {
        line: span.0,
        end_line: span.1,
        decision_points,
        source_lines,
        name: Some(name.to_owned()),
        cognitive_complexity: 0,
        coverage: coverage.map(|(listed_lines, executed_lines)| FunctionCoverage {
            listed_lines,
            executed_lines,
        }),
    }
}

fn with_language_coverage(
    files: Vec<SourceFile>,
    workspace: Workspace,
    has_coverage: bool,
) -> SourceSetModel {
    SourceSetModel {
        files,
        workspace,
        languages: vec![LanguageFacts {
            language: "typescript".to_owned(),
            has_coverage,
            has_hazard_rules: false,
            has_imports: true,
        }],
        ..SourceSetModel::default()
    }
}

struct OverridePolicy {
    target_path: RepoPath,
    target_fn: Option<String>,
    limit: f64,
}

impl ThresholdPolicy for OverridePolicy {
    fn max_crap(&self, path: &RepoPath, function_name: Option<&str>) -> Option<f64> {
        let matches_fn = self
            .target_fn
            .as_deref()
            .is_none_or(|expected| function_name == Some(expected));
        (path == &self.target_path && matches_fn).then_some(self.limit)
    }
}

#[test]
fn crap_score_matches_exact_formula_for_zero_half_and_full_coverage() {
    let cases = [
        (6, 0.0, 42.0),
        (5, 0.0, 30.0),
        (10, 0.5, 22.5),
        (12, 0.5, 30.0),
        (13, 0.5, 169.0 * 0.125 + 13.0),
        (35, 1.0, 35.0),
        (1, 1.0, 1.0),
    ];
    for (cc, cov, expected) in cases {
        let actual = crap_score(cc, cov);
        assert!(
            (actual - expected).abs() < 1e-9,
            "cc={cc} cov={cov}: expected {expected}, got {actual}"
        );
    }
}

#[test]
fn crap_is_absent_without_coverage_or_production_files() {
    let mut prod = empty_source_file("src/a.ts", SourceSet::Production, 10);
    prod.model
        .functions
        .push(make_fn("risky", (1, 10), 8, 10, None));
    assert_eq!(
        Crap::measure(&with_language_coverage(
            vec![prod],
            Workspace::default(),
            false
        )),
        None
    );

    let mut test_only = empty_source_file("src/a.test.ts", SourceSet::Test, 10);
    test_only
        .model
        .functions
        .push(make_fn("spec", (1, 10), 8, 10, Some((10, 0))));
    assert_eq!(
        Crap::measure(&with_language_coverage(
            vec![test_only],
            Workspace::default(),
            true
        )),
        None
    );
}

#[test]
fn crap_measures_mass_ratio_respects_custom_thresholds_and_sorts_worst_first() {
    let mut file = empty_source_file("src/risk.ts", SourceSet::Production, 60);
    file.model.functions = vec![
        make_fn("uncoveredRisky", (1, 9), 5, 9, Some((10, 0))),
        make_fn("halfCoveredRisky", (11, 26), 12, 16, Some((10, 5))),
        make_fn("fullCoveredSafe", (28, 36), 5, 9, Some((10, 10))),
        make_fn("emptyExecutable", (38, 42), 8, 4, Some((0, 0))),
    ];
    let mut unloaded = empty_source_file("src/unloaded.ts", SourceSet::Production, 16);
    unloaded
        .model
        .functions
        .push(make_fn("unloadedRisky", (1, 16), 6, 16, None));

    let model = with_language_coverage(vec![file, unloaded], Workspace::default(), true);
    let measured = Crap::measure(&model).expect("CRAP should be measured");

    let uncovered_mass = 6.0 * 9.0_f64.sqrt();
    let half_mass = 13.0 * 16.0_f64.sqrt();
    let safe_mass = 6.0 * 9.0_f64.sqrt();
    let unloaded_mass = 7.0 * 16.0_f64.sqrt();
    let total = uncovered_mass + half_mass + safe_mass + unloaded_mass;
    let over = uncovered_mass + half_mass + unloaded_mass;

    assert_eq!(measured.measured_functions(), 4);
    assert!((measured.total_mass() - total).abs() < 1e-9);
    assert!((measured.crap_function_mass() - over).abs() < 1e-9);
    assert!((measured.ratio() - over / total).abs() < 1e-9);
    assert_eq!(measured.findings().len(), 3);
    assert_eq!(
        measured.findings()[0].name.as_deref(),
        Some("unloadedRisky")
    );
    assert!((measured.findings()[0].crap - 56.0).abs() < 1e-9);
    assert!((measured.findings()[0].coverage - 0.0).abs() < 1e-9);
    assert_eq!(
        measured.findings()[1].name.as_deref(),
        Some("uncoveredRisky")
    );
    assert!((measured.findings()[1].crap - 42.0).abs() < 1e-9);
    assert_eq!(
        measured.findings()[2].name.as_deref(),
        Some("halfCoveredRisky")
    );
    assert!((measured.findings()[2].crap - (169.0 * 0.125 + 13.0)).abs() < 1e-9);

    let policy = OverridePolicy {
        target_path: repo_path("src/risk.ts"),
        target_fn: Some("uncoveredRisky".to_owned()),
        limit: 50.0,
    };
    let custom =
        Crap::measure_with_thresholds(&model, 40.0, &policy).expect("CRAP with custom threshold");
    assert_eq!(custom.findings().len(), 1);
    assert_eq!(custom.findings()[0].name.as_deref(), Some("unloadedRisky"));
}

#[test]
fn crap_finding_id_is_stable_across_line_shifts_and_by_package_sums() {
    let workspace = Workspace::new([repo_path("packages/api"), repo_path("packages/web")]);
    let mut api = empty_source_file("packages/api/src/svc.ts", SourceSet::Production, 16);
    api.model
        .functions
        .push(make_fn("compute", (2, 10), 6, 9, Some((8, 0))));
    api.model.tokens = vec![
        Token {
            kind: TokenKind::Other,
            text_hash: token_text_hash("function"),
            line: 2,
        },
        Token {
            kind: TokenKind::Other,
            text_hash: token_text_hash("compute"),
            line: 2,
        },
    ];
    let mut web = empty_source_file("packages/web/src/ui.ts", SourceSet::Production, 8);
    web.model
        .functions
        .push(make_fn("view", (1, 4), 1, 4, Some((4, 4))));

    let model = with_language_coverage(vec![api.clone(), web], workspace.clone(), true);
    let measured = Crap::measure(&model).expect("CRAP should be measured");
    let by_pkg = measured.by_package(&model);
    let api_root = repo_path("packages/api");
    let web_root = repo_path("packages/web");
    assert!((by_pkg[&Package::Member(&api_root)].ratio() - 1.0).abs() < 1e-9);
    assert!((by_pkg[&Package::Member(&web_root)].ratio() - 0.0).abs() < 1e-9);

    api.model.functions[0].line = 22;
    api.model.functions[0].end_line = 30;
    api.model.tokens[0].line = 22;
    api.model.tokens[1].line = 22;
    let shifted =
        Crap::measure(&with_language_coverage(vec![api], workspace, true)).expect("shifted CRAP");
    assert_eq!(measured.findings()[0].id, shifted.findings()[0].id);
}
