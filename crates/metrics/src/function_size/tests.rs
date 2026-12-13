use std::num::NonZeroU32;

use codeint_model::language::Function;
use codeint_model::{
    RepoPath, SourceFile, SourceSet, SourceSetModel, Token, TokenKind, Workspace, token_text_hash,
};

use super::FunctionSize;
use crate::test_support::{empty_source_file, repo_path};
use crate::{CognitiveComplexity, Erosion, ThresholdPolicy};

fn limit(value: u32) -> NonZeroU32 {
    NonZeroU32::new(value).expect("positive limit")
}

fn make_function(
    name: Option<&str>,
    line: u32,
    source_lines: u32,
    decision_points: u32,
    cognitive_complexity: u32,
) -> Function {
    Function {
        name: name.map(str::to_owned),
        line,
        end_line: line + source_lines.saturating_sub(1),
        source_lines,
        decision_points,
        cognitive_complexity,
        coverage: None,
    }
}

fn file_with_functions(path: &str, functions: Vec<Function>) -> SourceFile {
    let mut file = empty_source_file(path, SourceSet::Production, 200);
    for function in &functions {
        file.model.tokens.push(Token {
            kind: TokenKind::Identifier,
            text_hash: token_text_hash(function.name.as_deref().unwrap_or("anon")),
            line: function.line,
        });
    }
    file.model.functions = functions;
    file
}

fn model_of(files: Vec<SourceFile>, packages: Vec<&str>) -> SourceSetModel {
    let workspace = Workspace::new(packages.into_iter().map(repo_path));
    SourceSetModel {
        files,
        workspace,
        ..SourceSetModel::default()
    }
}

struct StubThresholds {
    source_lines: Option<(String, Option<String>, NonZeroU32)>,
    cyclomatic: Option<(String, Option<String>, NonZeroU32)>,
    cognitive: Option<(String, Option<String>, NonZeroU32)>,
}

impl StubThresholds {
    fn matches(
        rule: &Option<(String, Option<String>, NonZeroU32)>,
        path: &RepoPath,
        function_name: Option<&str>,
    ) -> Option<NonZeroU32> {
        let (rule_path, rule_fn, value) = rule.as_ref()?;
        if path.as_str() != rule_path {
            return None;
        }
        if let Some(expected) = rule_fn
            && function_name != Some(expected.as_str())
        {
            return None;
        }
        Some(*value)
    }
}

impl ThresholdPolicy for StubThresholds {
    fn max_source_lines(&self, path: &RepoPath, function_name: Option<&str>) -> Option<NonZeroU32> {
        Self::matches(&self.source_lines, path, function_name)
    }

    fn max_cyclomatic_complexity(
        &self,
        path: &RepoPath,
        function_name: Option<&str>,
    ) -> Option<NonZeroU32> {
        Self::matches(&self.cyclomatic, path, function_name)
    }

    fn max_cognitive_complexity(
        &self,
        path: &RepoPath,
        function_name: Option<&str>,
    ) -> Option<NonZeroU32> {
        Self::matches(&self.cognitive, path, function_name)
    }
}

#[test]
fn empty_model_has_zero_function_size() {
    let model = model_of(Vec::new(), Vec::new());
    let measured = FunctionSize::measure(&model, limit(60));
    assert_eq!(measured.max_source_lines(), limit(60));
    assert_eq!(measured.source_lines(), 0);
    assert_eq!(measured.excess_lines(), 0);
    assert_eq!(measured.ratio(), 0.0);
    assert!(measured.oversized_functions().is_empty());
}

#[test]
fn counts_excess_lines_per_function_and_sorts_worst_first() {
    let model = model_of(
        vec![
            file_with_functions(
                "src/a.ts",
                vec![
                    make_function(Some("ok"), 1, 60, 0, 0),
                    make_function(Some("medium"), 70, 75, 0, 0),
                ],
            ),
            file_with_functions(
                "packages/web/src/b.ts",
                vec![make_function(Some("huge"), 1, 100, 0, 0)],
            ),
        ],
        vec!["packages/web"],
    );
    let measured = FunctionSize::measure(&model, limit(60));
    assert_eq!(measured.source_lines(), 235);
    assert_eq!(measured.excess_lines(), 55);
    assert!((measured.ratio() - 55.0 / 235.0).abs() < 1e-12);
    assert_eq!(measured.oversized_functions().len(), 2);
    assert_eq!(
        measured.oversized_functions()[0].name.as_deref(),
        Some("huge")
    );
    assert_eq!(measured.oversized_functions()[0].excess_lines, 40);
    assert_eq!(measured.oversized_functions()[0].max_source_lines, 60);
    assert_eq!(
        measured.oversized_functions()[1].name.as_deref(),
        Some("medium")
    );
    assert_eq!(measured.oversized_functions()[1].excess_lines, 15);

    let per_file: Vec<(&str, u64)> = measured
        .excess_lines_by_file()
        .map(|(path, excess)| (path.as_str(), excess))
        .collect();
    assert_eq!(
        per_file,
        vec![("packages/web/src/b.ts", 40), ("src/a.ts", 15)]
    );

    let by_pkg = measured.by_package(&model);
    let summed = by_pkg.values().fold((0u64, 0u64), |(e, t), share| {
        (e + share.lines, t + share.source_lines)
    });
    assert_eq!(summed, (measured.excess_lines(), measured.source_lines()));
}

#[test]
fn threshold_overrides_raise_ceilings_and_still_report_when_exceeded() {
    let model = model_of(
        vec![file_with_functions(
            "src/parser.ts",
            vec![
                make_function(Some("withinRaised"), 1, 90, 14, 22),
                make_function(Some("aboveRaised"), 100, 130, 21, 30),
            ],
        )],
        Vec::new(),
    );
    let overrides = StubThresholds {
        source_lines: Some(("src/parser.ts".to_owned(), None, limit(100))),
        cyclomatic: Some(("src/parser.ts".to_owned(), None, limit(20))),
        cognitive: Some(("src/parser.ts".to_owned(), None, limit(25))),
    };

    let function_size = FunctionSize::measure_with_thresholds(&model, limit(60), &overrides);
    assert_eq!(function_size.oversized_functions().len(), 1);
    assert_eq!(
        function_size.oversized_functions()[0].name.as_deref(),
        Some("aboveRaised")
    );
    assert_eq!(function_size.oversized_functions()[0].excess_lines, 30);
    assert_eq!(function_size.oversized_functions()[0].max_source_lines, 100);

    let erosion = Erosion::measure_with_thresholds(&model, &overrides);
    assert_eq!(erosion.eroded_functions().len(), 1);
    assert_eq!(
        erosion.eroded_functions()[0].name.as_deref(),
        Some("aboveRaised")
    );

    let cognitive = CognitiveComplexity::measure_with_thresholds(&model, &overrides);
    assert_eq!(cognitive.complex_functions().len(), 1);
    assert_eq!(
        cognitive.complex_functions()[0].name.as_deref(),
        Some("aboveRaised")
    );
}
