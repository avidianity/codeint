use super::{code, format_similarity_percent, on_one_line, prose, reference_range};
use crate::{Decimal, ReferenceRangeEntry};

#[test]
fn a_published_reference_range_shows_its_bounds_and_its_source_with_markdown_escaped() {
    let range = ReferenceRangeEntry::Published {
        low: Decimal::rounded(0.05),
        high: Decimal::rounded(0.2),
        source: "Survey <2024> of *open* code".to_string(),
    };

    assert_eq!(
        reference_range(&range),
        "0.05 to 0.2, source: Survey \\<2024\\> of \\*open\\* code"
    );
}

#[test]
fn tiny_positive_similarity_formats_as_less_than_one_percent() {
    assert_eq!(format_similarity_percent(0.00001), "<1%");
    assert_eq!(format_similarity_percent(0.0049), "<1%");
    assert_eq!(format_similarity_percent(0.005), "1%");
    assert_eq!(format_similarity_percent(0.85), "85%");
    assert_eq!(format_similarity_percent(1.0), "100%");
}

#[test]
fn external_metric_plugin_names_are_escaped_in_check_and_diff_markdown() {
    use codeint_config::{Budgets, FindingsShown, RegressionLimits, ReportFormat};
    use codeint_model::{
        CodeModel, ExternalFinding, ExternalMetricMeasurement, FileModel, LanguageFacts,
        MetricPlugin, ReferenceRanges, RepoPath, SourceFile, SourceSet,
    };

    use crate::tests::StaticMetricPlugin;
    use crate::{
        BaseCommit, CommitMeasurement, CommitMeasurementOptions, DiffReport, Head,
        MeasuredLanguage, Report, ReportOptions,
    };

    let malicious_plugin = |emit_finding: bool| StaticMetricPlugin {
        key: "custom_injection",
        name: "Metric | Col\n## [click](https://evil.example) <script>*x*</script>",
        description: "Injected name test",
        version: 1,
        measurement: if emit_finding {
            ExternalMetricMeasurement {
                ratio: 0.5,
                numerator: 1.0,
                denominator: 2.0,
                findings: vec![ExternalFinding {
                    id: "ext-1".to_owned(),
                    path: RepoPath::new("src/app.ts").expect("path"),
                    line: 1,
                    end_line: None,
                    message: "sample finding".to_owned(),
                }],
            }
        } else {
            ExternalMetricMeasurement {
                ratio: 0.0,
                numerator: 0.0,
                denominator: 2.0,
                findings: Vec::new(),
            }
        },
    };

    let model = CodeModel {
        files: vec![SourceFile {
            path: RepoPath::new("src/app.ts").expect("path"),
            model: FileModel {
                source_set: SourceSet::Production,
                source_lines: 2,
                functions: Vec::new(),
                tokens: Vec::new(),
                flagged_lines: Vec::new(),
                hazard_lines: Vec::new(),
                runtime_imports: Vec::new(),
                program_start: false,
                is_tooling_file: false,
                diagnostics: Vec::new(),
                scope_artifact: None,
            },
        }],
        languages: vec![LanguageFacts {
            language: "typescript-javascript".to_owned(),
            has_coverage: false,
            has_hazard_rules: false,
            has_imports: false,
        }],
        ..CodeModel::default()
    };

    let head_plugin = malicious_plugin(true);
    let head_plugins: [&dyn MetricPlugin; 1] = [&head_plugin];
    let budgets = Budgets::default();
    let check_report = Report::summarize_with_options(
        vec![MeasuredLanguage::new(
            "typescript-javascript",
            model.clone(),
            ReferenceRanges::default(),
            false,
        )],
        Vec::new(),
        ReportOptions {
            metric_plugins: &head_plugins,
            ..ReportOptions::new(FindingsShown::default(), &budgets)
        },
    )
    .expect("check report");
    let check_md = check_report
        .render(ReportFormat::Markdown)
        .expect("check markdown");

    assert!(
        !check_md.contains("\n## [click]"),
        "unescaped heading injection in check markdown:\n{check_md}"
    );
    assert!(
        !check_md.contains("<script>"),
        "unescaped HTML in check markdown:\n{check_md}"
    );
    assert!(
        !check_md.contains("[click](https://evil.example)"),
        "unescaped Markdown link in check markdown:\n{check_md}"
    );
    assert!(
        check_md.contains(
            "| Production | Metric \\| Col ## \\[click\\](https://evil.example) \\<script\\>\\*x\\*\\</script\\> | 0.5 |"
        ),
        "table row must escape external metric name:\n{check_md}"
    );
    assert!(
        check_md.contains(
            "### Metric | Col ## \\[click\\](https://evil.example) \\<script\\>\\*x\\*\\</script\\>"
        ),
        "heading must escape external metric name:\n{check_md}"
    );

    let base_plugin = malicious_plugin(false);
    let base_plugins: [&dyn MetricPlugin; 1] = [&base_plugin];
    let base_measurement = CommitMeasurement::of_languages(
        vec![model.clone()],
        CommitMeasurementOptions {
            metric_plugins: &base_plugins,
            ..CommitMeasurementOptions::default()
        },
    )
    .expect("base measurement");
    let head_measurement = CommitMeasurement::of_languages(
        vec![model],
        CommitMeasurementOptions {
            metric_plugins: &head_plugins,
            ..CommitMeasurementOptions::default()
        },
    )
    .expect("head measurement");
    let diff_report = DiffReport::compare(
        BaseCommit {
            git_ref: "main".to_owned(),
            merge_base: "abc1234".to_owned(),
        },
        Head::WorkingTree,
        base_measurement,
        head_measurement,
        FindingsShown::default(),
        &budgets,
        &RegressionLimits::default(),
    );
    let diff_md = diff_report
        .render(ReportFormat::Markdown)
        .expect("diff markdown");

    assert!(
        !diff_md.contains("\n## [click]"),
        "unescaped heading injection in diff markdown:\n{diff_md}"
    );
    assert!(
        !diff_md.contains("<script>"),
        "unescaped HTML in diff markdown:\n{diff_md}"
    );
    assert!(
        !diff_md.contains("[click](https://evil.example)"),
        "unescaped Markdown link in diff markdown:\n{diff_md}"
    );
    assert!(
        diff_md.contains(
            "| Production | Metric \\| Col ## \\[click\\](https://evil.example) \\<script\\>\\*x\\*\\</script\\> | 0 | 0.5 | 1 | 0 | 0 |"
        ),
        "diff table row must escape external metric name:\n{diff_md}"
    );
    assert!(
        diff_md.contains(
            "### New Metric | Col ## \\[click\\](https://evil.example) \\<script\\>\\*x\\*\\</script\\> Findings"
        ),
        "diff heading must escape external metric name:\n{diff_md}"
    );
}

#[test]
fn on_one_line_splits_line_breaks_only_while_prose_escapes_control_characters() {
    assert_eq!(
        on_one_line("a\rb\nc\u{0085}d\u{2028}e\u{2029}f"),
        "a b c d e f"
    );
    assert_eq!(
        code("tests/\u{1b}[2J.test.ts\u{7f}"),
        "`tests/\u{1b}[2J.test.ts\u{7f}`"
    );
    assert_eq!(
        codeint_config::escape_disguises(&code("tests/\u{1b}[2J.test.ts\u{7f}")),
        "`tests/\\u{1b}[2J.test.ts\\u{7f}`"
    );
    assert_eq!(
        prose("Metric\n\u{0085}\u{2028}\u{1b}[31mred\0\u{7f}*x*"),
        "Metric \\u{1b}\\[31mred\\u{0}\\u{7f}\\*x\\*"
    );
}
