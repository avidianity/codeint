use crate::wasm_fixtures;

use std::collections::BTreeSet;
use std::fs;
use std::path::Path;
use std::process::Output;

use tempfile::TempDir;

struct Repository {
    folder: TempDir,
}

impl Repository {
    fn new() -> Repository {
        let repository = Repository {
            folder: tempfile::tempdir().expect("create a temporary folder"),
        };
        crate::common::init_main(repository.path());
        repository
    }

    fn path(&self) -> &Path {
        self.folder.path()
    }

    fn write(&self, relative: &str, text: &str) {
        let full = self.path().join(relative);
        if let Some(parent) = full.parent() {
            fs::create_dir_all(parent).expect("create the parent folder");
        }
        fs::write(full, text).expect("write the file");
    }

    fn write_bytes(&self, relative: &str, bytes: &[u8]) {
        fs::write(self.path().join(relative), bytes).expect("write the file");
    }

    fn git(&self, args: &[&str]) {
        let status = crate::common::fixture_git(self.path())
            .args(args)
            .env("GIT_AUTHOR_NAME", "Fixture")
            .env("GIT_AUTHOR_EMAIL", "fixture@example.invalid")
            .env("GIT_COMMITTER_NAME", "Fixture")
            .env("GIT_COMMITTER_EMAIL", "fixture@example.invalid")
            .status()
            .expect("run git");
        assert!(status.success(), "git {args:?} exited with {status}");
    }

    fn commit_all(&self) {
        self.git(&["add", "--all"]);
        self.git(&["commit", "--quiet", "--message", "fixture"]);
    }

    fn codeint(&self, args: &[&str]) -> Output {
        run_codeint(self.path(), args)
    }
}

fn run_codeint(directory: &Path, args: &[&str]) -> Output {
    crate::common::codeint_command()
        .args(args)
        .current_dir(directory)
        .env("RUST_BACKTRACE", "1")
        .output()
        .expect("run codeint")
}

fn stdout(output: &Output) -> String {
    String::from_utf8(output.stdout.clone()).expect("standard output is UTF-8")
}

fn summary(output: &Output) -> String {
    stdout(output)
        .lines()
        .take_while(|line| !line.ends_with(':'))
        .map(|line| format!("{line}\n"))
        .collect()
}

fn function_with_if_statements(name: &str, if_statements: usize) -> String {
    let branches: String = (1..=if_statements)
        .map(|value| format!("  if (value === {value}) return {value};\n"))
        .collect();
    format!("export function {name}(value: number): number {{\n{branches}  return 0;\n}}\n")
}

fn assert_success(output: &Output) {
    assert_eq!(
        output.status.code(),
        Some(0),
        "codeint failed: {}",
        String::from_utf8_lossy(&output.stderr)
    );
}

const METRIC_INDENT: usize = 4;

fn metric_section(output: &Output, source_set: &str, metric: &str) -> String {
    let source_set_heading = format!("  {source_set}:");
    let metric_heading = format!("{}{metric}:", " ".repeat(METRIC_INDENT));
    stdout(output)
        .lines()
        .skip_while(|line| *line != source_set_heading)
        .skip_while(|line| *line != metric_heading)
        .enumerate()
        .take_while(|(index, line)| *index == 0 || indent(line) > METRIC_INDENT)
        .map(|(_, line)| {
            format!(
                "{}\n",
                with_finding_id_shown_as_a_placeholder(&line[METRIC_INDENT..])
            )
        })
        .collect()
}

const FINDING_ID_DIGITS: usize = 16;

fn with_finding_id_shown_as_a_placeholder(line: &str) -> String {
    let content = line.trim_start();
    let indent = &line[..line.len() - content.len()];
    let (before_id, rest) = match content.strip_prefix("- id: ") {
        Some(rest) => ("- id: ", rest),
        None => ("", content),
    };
    let (first_digit, id_length) = match rest.as_bytes().get(FINDING_ID_DIGITS + 1) {
        Some(b'"') if rest.starts_with('"') => (1, FINDING_ID_DIGITS + 2),
        _ => (0, FINDING_ID_DIGITS),
    };
    let starts_with_finding_id = rest
        .get(first_digit..first_digit + FINDING_ID_DIGITS)
        .is_some_and(|digits| {
            digits
                .bytes()
                .all(|byte| byte.is_ascii_digit() || (b'a'..=b'f').contains(&byte))
        })
        && matches!(rest.as_bytes().get(id_length), None | Some(b','));
    if starts_with_finding_id {
        format!("{indent}{before_id}<id>{}", &rest[id_length..])
    } else {
        line.to_owned()
    }
}

fn production_section(output: &Output, metric: &str) -> String {
    metric_section(output, "production", metric)
}

fn indent(line: &str) -> usize {
    line.len() - line.trim_start().len()
}

fn source_set_sizes(output: &Output) -> Vec<String> {
    let mut sizes = Vec::new();
    let mut in_source_sets = false;
    for line in stdout(output).lines() {
        let depth = indent(line);
        if depth == 0 {
            in_source_sets = line.trim() == "source_sets:";
            continue;
        }
        if !in_source_sets {
            continue;
        }
        match depth {
            2 => sizes.push(line.trim().to_owned()),
            METRIC_INDENT
                if line.trim_start().starts_with("files")
                    || line.trim_start().starts_with("source_lines") =>
            {
                if let Some(last) = sizes.last_mut() {
                    last.push(' ');
                    last.push_str(line.trim());
                }
            }
            _ => {}
        }
    }
    sizes
}

fn report_without_findings(files: usize, source_lines: u64) -> String {
    format!(
        "files: {files}\n\
         source_lines: {source_lines}\n\
         source_sets:\n  \
         production:\n    \
         files: {files}\n    \
         source_lines: {source_lines}\n    \
         erosion:\n      \
         ratio: 0\n      \
         metric_version: 4\n      \
         reference_range:\n        \
         low: 0.187\n        \
         high: 0.671\n        \
         source: \"codeint stratified panel of 100 TypeScript and JavaScript repositories, ADR 0035, eval/panels.json, 2026-12-16, commit fa0fa001c651\"\n      \
         eroded_function_mass: 0\n      \
         total_function_mass: 0\n      \
         findings: []\n    \
         cognitive_complexity:\n      \
         ratio: 0\n      \
         metric_version: 4\n      \
         reference_range:\n        \
         low: 0.121\n        \
         high: 0.532\n        \
         source: \"codeint stratified panel of 100 TypeScript and JavaScript repositories, ADR 0035, eval/panels.json, 2026-12-16, commit fa0fa001c651\"\n      \
         complex_cognitive_complexity: 0\n      \
         total_cognitive_complexity: 0\n      \
         findings: []\n    \
         duplication:\n      \
         ratio: 0\n      \
         metric_version: 4\n      \
         reference_range:\n        \
         low: 0.02\n        \
         high: 0.329\n        \
         source: \"codeint stratified panel of 100 TypeScript and JavaScript repositories, ADR 0035, eval/panels.json, 2026-12-16, commit fa0fa001c651\"\n      \
         clone_lines: 0\n      \
         clone_groups: []\n    \
         verbosity:\n      \
         ratio: 0\n      \
         metric_version: 5\n      \
         reference_range:\n        \
         low: 0\n        \
         high: 0.002\n        \
         source: \"codeint stratified panel of 100 TypeScript and JavaScript repositories, ADR 0035, eval/panels.json, 2026-12-16, commit fa0fa001c651\"\n      \
         verbose_lines: 0\n      \
         flagged_lines: 0\n      \
         findings: []\n    \
         import_cycles:\n      \
         ratio: 0\n      \
         metric_version: 5\n      \
         reference_range:\n        \
         low: 0\n        \
         high: 0.182\n        \
         source: \"codeint stratified panel of 100 TypeScript and JavaScript repositories, ADR 0035, eval/panels.json, 2026-12-16, commit fa0fa001c651\"\n      \
         modules_in_import_cycles: 0\n      \
         modules: {files}\n      \
         findings: []\n      \
         unresolved_imports:\n        \
         count: 0\n        \
         imports: []\n    \
         unresolved_imports:\n      \
         ratio: 0\n      \
         metric_version: 1\n      \
         unresolved_imports: 0\n      \
         runtime_imports: 0\n      \
         findings: []\n    \
         hazards:\n      \
         ratio: 0\n      \
         metric_version: 4\n      \
         hazard_lines: 0\n      \
         source_lines: {source_lines}\n      \
         findings: []\n\
         test_gap_note: Test gap is not measured because no Coverage report was named.\n\
         mutation_gap_note: Mutation gap is not measured because no Mutation report was named.\n\
         crap_note: CRAP is not measured because no Coverage report was named.\n"
    )
}

const SIGN_WITH_AN_ELSE_AFTER_RETURN: &str = "export function sign(value: number): string {
  if (value < 0) {
    return 'negative';
  } else {
    return 'positive';
  }
}
";

fn verbosity_report(
    files: &[(&str, &str)],
    ratio: &str,
    findings: &[(&str, usize, &str)],
) -> (String, String, String) {
    let repository = Repository::new();
    for (path, content) in files {
        repository.write(path, content);
    }
    repository.commit_all();
    let output = repository.codeint(&["check"]);
    assert_success(&output);
    let mut section = format!(
        "verbosity:\n  ratio: {ratio}\n  metric_version: 5\n  reference_range:\n    low: 0\n    high: 0.002\n    source: \"codeint stratified panel of 100 TypeScript and JavaScript repositories, ADR 0035, eval/panels.json, 2026-12-16, commit fa0fa001c651\"\n  verbose_lines: {count}\n  flagged_lines: {count}\n  findings[{count}]:\n",
        count = findings.len()
    );
    for (path, line, rule) in findings {
        section.push_str(&format!(
            "    - id: <id>\n      path: {path}\n      line: {line}\n      rule: {rule}\n      actions[3]: collapse-verbose-line,delete-redundant-code,suppress-line\n      auto_fixable: false\n"
        ));
    }
    (
        summary(&output),
        production_section(&output, "verbosity"),
        section,
    )
}

#[test]
fn check_reports_verbosity_as_the_share_of_source_lines_that_are_flagged_and_names_each_rule() {
    let (actual_summary, actual_section, expected_section) = verbosity_report(
        &[
            ("src/sign.ts", SIGN_WITH_AN_ELSE_AFTER_RETURN),
            (
                "src/size.ts",
                "export function size(count: number): string {
  if (count === 0) {
    return 'none';
  } else {
    if (count === 1) {
      return 'one';
    } else {
      return 'many';
    }
  }
}
",
            ),
            (
                "src/main.ts",
                "import { sign } from './sign';\nconsole.log(sign(-1));\n",
            ),
        ],
        "0.15",
        &[
            ("src/sign.ts", 4, "else-after-return"),
            ("src/size.ts", 4, "else-after-return"),
            ("src/size.ts", 7, "else-after-return"),
        ],
    );
    assert_eq!(actual_summary, "files: 3\nsource_lines: 20\n");
    assert_eq!(actual_section, expected_section);
}

const PLURAL_LABEL: &str = concat!(
    "export function label(count: number, unit: string, plural: string, prefix: string): string {\n",
    "  if (Number(count) === 0) {\n",
    "    return prefix.trim() + ' no ' + plural + ' left';\n",
    "  } else {\n",
    "    return prefix.trim() + ' ' + String(count) + ' ' + (count === 1 ? unit : plural) + ' left';\n",
    "  }\n",
    "}\n",
);

const SIGN: &str = concat!(
    "export function sign(value: number): string {\n",
    "  if (value < 0) {\n",
    "    return 'negative';\n",
    "  } else {\n",
    "    return 'positive';\n",
    "  }\n",
    "}\n",
);

#[test]
fn verbosity_counts_only_flagged_lines_even_when_lines_are_also_duplicated() {
    let text = format!("{PLURAL_LABEL}{SIGN}");
    let (actual_summary, actual_section, expected_section) = verbosity_report(
        &[("src/label.ts", PLURAL_LABEL), ("src/text.ts", &text)],
        "0.1429",
        &[
            ("src/label.ts", 4, "else-after-return"),
            ("src/text.ts", 4, "else-after-return"),
            ("src/text.ts", 11, "else-after-return"),
        ],
    );
    assert_eq!(actual_summary, "files: 2\nsource_lines: 21\n");
    assert_eq!(actual_section, expected_section);
}

#[test]
fn duplicated_non_flagged_lines_keep_verbosity_at_zero_and_report_metric_version_2() {
    let repository = Repository::new();
    repository.write("src/cart.ts", CART_TOTAL);
    repository.write("src/order.ts", ORDER_TOTAL_RENAMED);
    repository.commit_all();

    let output = repository.codeint(&["check", "--format", "json"]);

    assert_success(&output);
    let report: serde_json::Value = serde_json::from_str(&stdout(&output)).expect("valid JSON");
    let prod = &report["source_sets"]["production"];
    assert!(
        prod["duplication"]["ratio"]
            .as_f64()
            .expect("duplication ratio")
            > 0.0,
        "expected positive duplication ratio: {prod}"
    );
    assert_eq!(prod["duplication"]["metric_version"], 4);
    assert_eq!(prod["verbosity"]["ratio"], 0.0);
    assert_eq!(prod["verbosity"]["metric_version"], 5);
    assert_eq!(prod["verbosity"]["verbose_lines"], 0);
    assert_eq!(prod["verbosity"]["flagged_lines"], 0);
    assert!(prod["verbosity"].get("clone_lines").is_none());
}

#[test]
fn check_reports_the_file_count_and_summed_source_lines_of_two_typescript_files() {
    let repository = Repository::new();
    repository.write(
        "src/greet.ts",
        "export function greet(name: string): string {\n  return `Hello, ${name}`;\n}\n",
    );
    repository.write(
        "src/main.ts",
        "import { greet } from './greet';\nconsole.log(greet('codeint'));\n",
    );
    repository.commit_all();

    let output = repository.codeint(&["check"]);

    assert_success(&output);
    assert_eq!(summary(&output), "files: 2\nsource_lines: 5\n");
}

#[test]
fn blank_lines_and_comment_only_lines_are_not_source_lines() {
    let repository = Repository::new();
    repository.write(
        "src/commented.ts",
        concat!(
            "// a line comment\n",
            "\n",
            "/**\n",
            " * A block comment\n",
            " * that spans lines.\n",
            " */\n",
            "export const url = 'https://example.invalid';\n",
            "   \t \n",
            "export const total = 1 + 2; // a trailing comment\n",
            "/* a */ /* b */\n",
            "export const quotient = 6 /* inline */ / 3;\n",
            "export const text = `first\n",
            "/* inside a template */ last`;\n",
            "\r\n",
        ),
    );
    repository.commit_all();

    let output = repository.codeint(&["check"]);

    assert_success(&output);
    assert_eq!(summary(&output), "files: 1\nsource_lines: 5\n");
}

#[test]
fn every_typescript_and_javascript_extension_is_measured_and_other_files_are_not() {
    let repository = Repository::new();
    for extension in ["ts", "tsx", "mts", "cts", "js", "jsx", "mjs", "cjs"] {
        repository.write(&format!("src/file.{extension}"), "const one = 1;\n");
    }
    repository.write("README.md", "# Fixture\n");
    repository.write("src/data.json", "{\"one\": 1}\n");
    repository.write("scripts/tool.cob", "DISPLAY 'codeint'.\n");
    repository.commit_all();

    let output = repository.codeint(&["check"]);

    assert_success(&output);
    assert_eq!(summary(&output), "files: 8\nsource_lines: 8\n");
}

#[test]
fn files_git_ignores_are_not_measured_and_untracked_files_are() {
    let repository = Repository::new();
    repository.write(".gitignore", "dist/\n*.generated.ts\n");
    repository.write("src/main.ts", "export const main = 1;\n");
    repository.write(
        "dist/main.js",
        "export const main = 1;\nexport const built = 2;\n",
    );
    repository.write("src/schema.generated.ts", "export const schema = 1;\n");
    repository.commit_all();
    repository.write(
        "src/draft/next.ts",
        "export const draft = 1;\nexport const more = 2;\n",
    );

    let output = repository.codeint(&["check"]);

    assert_success(&output);
    assert_eq!(summary(&output), "files: 2\nsource_lines: 3\n");
}

#[test]
fn version_prints_the_crate_version() {
    let folder = tempfile::tempdir().expect("create a temporary folder");

    let output = run_codeint(folder.path(), &["--version"]);

    assert_success(&output);
    assert_eq!(
        stdout(&output),
        format!("codeint {}\n", env!("CARGO_PKG_VERSION"))
    );
}

#[test]
fn check_outside_a_git_repository_exits_with_an_operational_error() {
    let folder = tempfile::tempdir().expect("create a temporary folder");

    let output = run_codeint(folder.path(), &["check"]);

    let canonical = fs::canonicalize(folder.path()).expect("resolve the temporary folder");
    assert_operational_error(&output, &not_in_a_repository_message(&canonical));
}

#[test]
fn a_file_that_does_not_parse_is_skipped_and_listed_with_the_parse_error() {
    let repository = Repository::new();
    repository.write("src/broken.ts", "export const ok = 1;\nexport const = ;\n");
    repository.write(
        "src/main.ts",
        "export const main = 1;\nexport const more = 2;\n",
    );
    repository.commit_all();

    let output = repository.codeint(&["check"]);

    assert_success(&output);
    assert_eq!(
        stdout(&output),
        report_without_findings(1, 2)
            + "skipped[1]{path,reason}:\n  \
             src/broken.ts,\"cannot parse: Unexpected token at line 2, column 14\"\n"
    );
}

#[test]
fn javascript_files_with_jsx_count_toward_erosion_and_duplication_while_flow_is_skipped() {
    let component = concat!(
        "export function StatusCard({ items, status, label, fallback }) {\n",
        "  let total = 0;\n",
        "  for (const item of items) {\n",
        "    if (item.active && item.visible && item.weight > 0) total += item.weight;\n",
        "  }\n",
        "  while (total > 100) total -= 50;\n",
        "  switch (status) {\n",
        "    case 'warn':\n",
        "      return <aside role=\"alert\">{label ?? fallback}</aside>;\n",
        "    case 'error':\n",
        "      return <strong data-total={total || 1}>{label}</strong>;\n",
        "    default:\n",
        "      return <section>{total > 0 ? <span>{label}</span> : <em>{fallback}</em>}</section>;\n",
        "  }\n",
        "}\n",
    );
    let repository = Repository::new();
    repository.write("src/first.js", component);
    repository.write("src/second.js", component);
    repository.write(
        "src/flow.js",
        "// @flow\nexport function greet(name: string): string {\n  return name;\n}\n",
    );
    repository.commit_all();

    let output = repository.codeint(&["check"]);

    assert_success(&output);
    assert_eq!(summary(&output), "files: 2\nsource_lines: 30\n");
    assert_eq!(
        erosion_findings_lines(&output),
        vec![
            erosion_findings_header(2),
            "    <id>,src/first.js,1".to_owned(),
            "    <id>,src/second.js,1".to_owned(),
        ]
    );
    let duplication = production_section(&output, "duplication");
    assert!(
        duplication.contains("clone_lines: 30\n")
            && duplication.contains("src/first.js,1,15\n")
            && duplication.contains("src/second.js,1,15\n"),
        "unexpected duplication section:\n{duplication}"
    );
    assert!(
        stdout(&output).contains(
            "skipped[1]{path,reason}:\n  \
             src/flow.js,\"cannot parse: Flow is not supported at line 1, column 1\"\n"
        ),
        "unexpected output:\n{}",
        stdout(&output)
    );
}

#[test]
fn a_typescript_declaration_file_is_listed_as_declaration_only_and_adds_no_source_lines() {
    let repository = Repository::new();
    repository.write("src/main.ts", "export const main = 1;\n");
    repository.write(
        "types/globals.d.ts",
        "declare const version: string;\ndeclare function greet(name: string): string;\n",
    );
    repository.write(
        "types/module.d.mts",
        "export declare const answer: number;\n",
    );
    repository.write("types/legacy.d.cts", "declare const legacy: number;\n");
    repository.commit_all();

    let output = repository.codeint(&["check"]);

    assert_success(&output);
    assert_eq!(
        stdout(&output),
        report_without_findings(1, 1)
            + "declaration_only[3]: types/globals.d.ts,types/legacy.d.cts,types/module.d.mts\n"
    );
}

#[test]
fn erosion_reports_the_ratio_its_numerator_and_each_eroded_function() {
    let repository = Repository::new();
    repository.write(
        "src/mixed.ts",
        r#"export function eroded(value: number): number {
  const doubled = value * 2;
  if (doubled === 2) return 1;
  if (doubled === 4) return 2;
  if (doubled === 6) return 3;
  if (doubled === 8) return 4;
  if (doubled === 10) return 5;
  for (const step of [1, 2]) value += step;
  for (const key in { a: 1 }) value += key.length;
  for (let index = 0; index < 2; index++) value += index;
  while (value > 100) value -= 100;
  do value += 1; while (value < 0);
  if (doubled === 12) return 6;
  const tripled = value * 3;
  return tripled;
}

export function small(values: number[]): number {
  let total = 0;
  const count = values.length;
  for (const value of values) {
    total += value;
  }
  total += count;
  return total;
}
"#,
    );
    let (actual_summary, actual_section, expected_section) = erosion_report(
        &repository,
        "0.8889",
        "48",
        "54",
        &[("src/mixed.ts", 1, 16, Some("eroded"), 12, 11, 16, "48")],
    );
    assert_eq!(actual_summary, "files: 1\nsource_lines: 25\n");
    assert_eq!(actual_section, expected_section);
}

type ErosionFindingRow<'a> = (
    &'a str,
    usize,
    usize,
    Option<&'a str>,
    usize,
    usize,
    usize,
    &'a str,
);

fn expected_erosion_section(
    ratio: &str,
    eroded_mass: &str,
    total_mass: &str,
    findings: &[ErosionFindingRow<'_>],
) -> String {
    let mut section = format!(
        "erosion:\n  ratio: {ratio}\n  metric_version: 4\n  reference_range:\n    low: 0.187\n    high: 0.671\n    source: \"codeint stratified panel of 100 TypeScript and JavaScript repositories, ADR 0035, eval/panels.json, 2026-12-16, commit fa0fa001c651\"\n  eroded_function_mass: {eroded_mass}\n  total_function_mass: {total_mass}\n  findings[{}]:\n",
        findings.len()
    );
    for &(path, line, end_line, name, cyclomatic, cognitive, source_lines, mass) in findings {
        section.push_str(&format!(
            "    - id: <id>\n      path: {path}\n      line: {line}\n      end_line: {end_line}\n"
        ));
        if let Some(name) = name {
            section.push_str(&format!("      name: {name}\n"));
        }
        section.push_str(&format!(
            "      cyclomatic_complexity: {cyclomatic}\n      cognitive_complexity: {cognitive}\n      source_lines: {source_lines}\n      function_mass: {mass}\n      actions[2]: extract-function,simplify-branching\n      auto_fixable: false\n"
        ));
    }
    section
}

fn erosion_report(
    repository: &Repository,
    ratio: &str,
    eroded_mass: &str,
    total_mass: &str,
    findings: &[ErosionFindingRow<'_>],
) -> (String, String, String) {
    repository.commit_all();
    let output = repository.codeint(&["check"]);
    assert_success(&output);
    (
        summary(&output),
        production_section(&output, "erosion"),
        expected_erosion_section(ratio, eroded_mass, total_mass, findings),
    )
}

#[test]
fn a_function_with_10_if_statements_is_eroded_and_one_with_9_is_not() {
    let repository = Repository::new();
    repository.write("src/nine.ts", &function_with_if_statements("nine", 9));
    repository.write("src/ten.ts", &function_with_if_statements("ten", 10));
    repository.write("src/eleven.ts", &function_with_if_statements("eleven", 11));
    let (actual_summary, actual_section, expected_section) = erosion_report(
        &repository,
        "0.7094",
        "84.561",
        "119.202",
        &[
            (
                "src/eleven.ts",
                1,
                14,
                Some("eleven"),
                12,
                11,
                14,
                "44.8999",
            ),
            ("src/ten.ts", 1, 13, Some("ten"), 11, 10, 13, "39.6611"),
        ],
    );
    assert_eq!(actual_summary, "files: 3\nsource_lines: 39\n");
    assert_eq!(actual_section, expected_section);
}

#[test]
fn a_repository_without_functions_reports_erosion_0() {
    let repository = Repository::new();
    repository.write("src/constants.ts", "export const one = 1;\n");
    repository.commit_all();

    let output = repository.codeint(&["check"]);

    assert_success(&output);
    assert_eq!(summary(&output), "files: 1\nsource_lines: 1\n");
    assert_eq!(
        production_section(&output, "erosion"),
        concat!(
            "erosion:\n",
            "  ratio: 0\n",
            "  metric_version: 4\n",
            "  reference_range:\n",
            "    low: 0.187\n",
            "    high: 0.671\n",
            "    source: \"codeint stratified panel of 100 TypeScript and JavaScript repositories, ADR 0035, eval/panels.json, 2026-12-16, commit fa0fa001c651\"\n",
            "  eroded_function_mass: 0\n",
            "  total_function_mass: 0\n",
            "  findings: []\n",
        )
    );
}

#[test]
fn the_typescript_and_javascript_report_shows_the_approved_reference_ranges_with_their_source_label()
 {
    let repository = Repository::new();
    repository.write("src/eleven.ts", &function_with_if_statements("eleven", 11));
    repository.write("src/sum.js", "export const sum = (a, b) => a + b;\n");
    repository.write("src/sum.test.js", "export const one = 1;\n");
    repository.commit_all();

    let output = repository.codeint(&["check"]);

    assert_success(&output);
    let source = "codeint stratified panel of 100 TypeScript and JavaScript repositories, ADR 0035, eval/panels.json, 2026-12-16, commit fa0fa001c651";
    for (metric, low, high) in [
        ("erosion", "0.187", "0.671"),
        ("cognitive_complexity", "0.121", "0.532"),
        ("duplication", "0.02", "0.329"),
        ("verbosity", "0", "0.002"),
        ("import_cycles", "0", "0.182"),
    ] {
        let expected = format!(
            "  reference_range:\n    low: {low}\n    high: {high}\n    source: \"{source}\"\n"
        );
        let section = production_section(&output, metric);
        assert!(
            section.contains(&expected),
            "missing Reference range for {metric} in:\n{section}"
        );
        assert!(
            !section.contains("not shown, because the Reference range targets"),
            "unexpected stale Reference range note for {metric} in:\n{section}"
        );
    }
}

#[test]
fn a_callback_with_11_if_statements_is_the_finding_and_not_its_parent() {
    let repository = Repository::new();
    let branches: String = (1..=11)
        .map(|value| format!("    if (row === {value}) return;\n"))
        .collect();
    repository.write(
        "src/outer.ts",
        &format!(
            "export function outer(rows: number[]): void {{\n  rows.forEach((row) => {{\n{branches}  }});\n}}\n"
        ),
    );
    let (actual_summary, actual_section, expected_section) = erosion_report(
        &repository,
        "0.9683",
        "43.2666",
        "44.6808",
        &[("src/outer.ts", 2, 14, None, 12, 11, 13, "43.2666")],
    );
    assert_eq!(actual_summary, "files: 1\nsource_lines: 15\n");
    assert_eq!(actual_section, expected_section);
}

fn write_eroded_functions_with_more_if_statements_in_later_files(
    repository: &Repository,
    count: usize,
) {
    for index in 1..=count {
        repository.write(
            &format!("src/f{index:02}.ts"),
            &function_with_if_statements(&format!("f{index:02}"), 9 + index),
        );
    }
}

fn erosion_findings_header(count: usize) -> String {
    format!("  findings[{count}]:")
}

fn erosion_findings_lines(output: &Output) -> Vec<String> {
    let mut lines = Vec::new();
    let mut current_id: Option<String> = None;
    let mut current_path: Option<String> = None;
    for line in production_section(output, "erosion")
        .lines()
        .skip_while(|line| !line.starts_with("  findings"))
    {
        if let Some(id) = line.strip_prefix("    - id: ") {
            current_id = Some(id.to_owned());
            current_path = None;
        } else if let Some(path) = line.strip_prefix("      path: ") {
            current_path = Some(path.to_owned());
        } else if let Some(line_number) = line.strip_prefix("      line: ") {
            if let (Some(id), Some(path)) = (current_id.take(), current_path.take()) {
                lines.push(format!("    {id},{path},{line_number}"));
            }
        } else if line.starts_with("  findings") {
            lines.push(line.to_owned());
        }
    }
    lines
}

#[test]
fn the_report_lists_the_20_eroded_functions_of_most_function_mass_and_says_how_many_it_left_out() {
    let repository = Repository::new();
    write_eroded_functions_with_more_if_statements_in_later_files(&repository, 25);
    repository.commit_all();

    let output = repository.codeint(&["check"]);

    assert_success(&output);
    let mut expected = vec![erosion_findings_header(20)];
    expected.extend(
        (6..=25)
            .rev()
            .map(|index| format!("    <id>,src/f{index:02}.ts,1")),
    );
    expected.push("  findings_left_out: 5".to_string());
    assert_eq!(erosion_findings_lines(&output), expected);
}

#[test]
fn all_lists_every_eroded_function_and_leaves_none_out() {
    let repository = Repository::new();
    write_eroded_functions_with_more_if_statements_in_later_files(&repository, 25);
    repository.commit_all();

    let output = repository.codeint(&["check", "--all"]);

    assert_success(&output);
    let mut expected = vec![erosion_findings_header(25)];
    expected.extend(
        (1..=25)
            .rev()
            .map(|index| format!("    <id>,src/f{index:02}.ts,1")),
    );
    assert_eq!(erosion_findings_lines(&output), expected);
}

#[test]
fn eroded_functions_of_equal_function_mass_are_listed_by_path_then_line_and_the_last_are_left_out()
{
    let repository = Repository::new();
    let eroded = function_with_if_statements("eroded", 10);
    for index in (1..=20).rev() {
        repository.write(&format!("src/t{index:02}.ts"), &eroded);
    }
    repository.write(
        "src/t00.ts",
        &format!("{eroded}{}", function_with_if_statements("twin", 10)),
    );
    repository.commit_all();

    let output = repository.codeint(&["check"]);

    assert_success(&output);
    let mut expected = vec![
        erosion_findings_header(20),
        "    <id>,src/t00.ts,1".to_string(),
        "    <id>,src/t00.ts,14".to_string(),
    ];
    expected.extend((1..=18).map(|index| format!("    <id>,src/t{index:02}.ts,1")));
    expected.push("  findings_left_out: 2".to_string());
    assert_eq!(erosion_findings_lines(&output), expected);
}

#[test]
fn every_kind_of_decision_point_counts_toward_erosion() {
    let repository = Repository::new();
    repository.write(
        "src/route.ts",
        concat!(
            "export function route(input?: { kind?: string; size?: number }, fallback = 'none'): string {\n",
            "  const kind = input?.kind ?? fallback;\n",
            "  const size = input?.size || 0;\n",
            "  try {\n",
            "    switch (kind) {\n",
            "      case 'small':\n",
            "        return size > 0 && size < 10 ? 'tiny' : 'small';\n",
            "      case 'large':\n",
            "        return 'large';\n",
            "      default:\n",
            "        return fallback;\n",
            "    }\n",
            "  } catch {\n",
            "    return 'error';\n",
            "  } finally {\n",
            "    console.log(kind);\n",
            "  }\n",
            "}\n",
        ),
    );
    let (actual_summary, actual_section, expected_section) = erosion_report(
        &repository,
        "1",
        "46.669",
        "46.669",
        &[("src/route.ts", 1, 18, Some("route"), 11, 7, 18, "46.669")],
    );
    assert_eq!(actual_summary, "files: 1\nsource_lines: 18\n");
    assert_eq!(actual_section, expected_section);
}

#[test]
fn functions_of_test_files_count_toward_the_test_source_set_only() {
    let repository = Repository::new();
    repository.write("src/nine.ts", &function_with_if_statements("nine", 9));
    repository.write("src/ten.ts", &function_with_if_statements("ten", 10));
    repository.write(
        "src/eleven.test.ts",
        &function_with_if_statements("eleven", 11),
    );
    repository.write("src/__tests__/setup.ts", "export const ready = true;\n");
    repository.commit_all();

    let output = repository.codeint(&["check"]);

    assert_success(&output);
    assert_eq!(summary(&output), "files: 4\nsource_lines: 40\n");
    assert_eq!(
        source_set_sizes(&output),
        [
            "production: files: 2 source_lines: 25",
            "test: files: 2 source_lines: 15",
        ]
    );
    assert_eq!(
        metric_section(&output, "production", "erosion"),
        expected_erosion_section(
            "0.5338",
            "39.6611",
            "74.3021",
            &[("src/ten.ts", 1, 13, Some("ten"), 11, 10, 13, "39.6611")],
        )
    );
    assert_eq!(
        metric_section(&output, "test", "erosion"),
        expected_erosion_section(
            "1",
            "44.8999",
            "44.8999",
            &[(
                "src/eleven.test.ts",
                1,
                14,
                Some("eleven"),
                12,
                11,
                14,
                "44.8999",
            )],
        )
    );
}

#[test]
fn a_file_under_a_vendor_or_third_party_folder_at_any_depth_is_vendored() {
    let repository = Repository::new();
    for path in [
        "vendor/left-pad.js",
        "vendor/lodash/lib/chunk.ts",
        "packages/app/vendor/deep/a/b/c/d.ts",
        "third_party/parser.ts",
        "packages/app/third_party/zlib/inflate.mjs",
        "vendor/lodash/chunk.test.ts",
        "vendor/__tests__/setup.ts",
    ] {
        repository.write(path, "export const vendored = 1;\n");
    }
    for path in [
        "src/vendor.ts",
        "src/third_party.ts",
        "vendors/lib.ts",
        "src/my_vendor/lib.ts",
        "src/third-party/lib.ts",
        "src/Vendor/lib.ts",
    ] {
        repository.write(path, "export const own = 1;\nexport const code = 2;\n");
    }
    repository.commit_all();

    let output = repository.codeint(&["check"]);

    assert_success(&output);
    assert_eq!(
        source_set_sizes(&output),
        [
            "production: files: 6 source_lines: 12",
            "vendored: files: 7 source_lines: 7",
        ]
    );
}

fn source_set_report(output: &Output, source_set: &str) -> String {
    let heading = format!("  {source_set}:");
    stdout(output)
        .lines()
        .skip_while(|line| *line != heading)
        .enumerate()
        .take_while(|(index, line)| *index == 0 || indent(line) > 2)
        .map(|(_, line)| format!("{line}\n"))
        .collect()
}

#[test]
fn vendored_files_do_not_change_production_metrics() {
    let sign = "export function sign(value: number): string {
  if (value < 0) {
    return 'negative';
  } else {
    return 'positive';
  }
}
";
    let repository = Repository::new();
    repository.write("src/nine.ts", &function_with_if_statements("nine", 9));
    repository.write("src/ten.ts", &function_with_if_statements("ten", 10));
    repository.write("src/sign.ts", sign);
    repository.commit_all();
    let without_vendored = repository.codeint(&["check"]);
    assert_success(&without_vendored);

    repository.write("vendor/ten.ts", &function_with_if_statements("ten", 10));
    repository.write(
        "third_party/eleven.ts",
        &function_with_if_statements("eleven", 11),
    );
    repository.write("vendor/lib/sign.ts", sign);
    repository.commit_all();
    let with_vendored = repository.codeint(&["check"]);

    assert_success(&with_vendored);
    let production = source_set_report(&with_vendored, "production");
    assert!(
        production.contains("src/ten.ts"),
        "unexpected report: {}",
        stdout(&with_vendored)
    );
    assert_eq!(
        production,
        source_set_report(&without_vendored, "production")
    );
    assert_eq!(
        source_set_sizes(&with_vendored),
        [
            "production: files: 3 source_lines: 32",
            "vendored: files: 3 source_lines: 34",
        ]
    );
}

#[test]
fn a_source_set_without_files_is_left_out_of_the_report() {
    let repository = Repository::new();
    repository.write(
        "src/greet.spec.ts",
        "export function greet(): string {\n  return 'Hello';\n}\n",
    );
    repository.write("README.md", "# Fixture\n");
    repository.commit_all();

    let output = repository.codeint(&["check"]);

    assert_success(&output);
    assert_eq!(
        source_set_sizes(&output),
        ["test: files: 1 source_lines: 3"]
    );
    assert_eq!(
        metric_section(&output, "test", "erosion"),
        concat!(
            "erosion:\n",
            "  ratio: 0\n",
            "  metric_version: 4\n",
            "  reference_range:\n",
            "    low: 0.187\n",
            "    high: 0.671\n",
            "    source: \"codeint stratified panel of 100 TypeScript and JavaScript repositories, ADR 0035, eval/panels.json, 2026-12-16, commit fa0fa001c651\"\n",
            "  eroded_function_mass: 0\n",
            "  total_function_mass: 1.7321\n",
            "  findings: []\n",
        )
    );
}

#[test]
fn a_repository_without_measured_files_reports_no_source_set() {
    let repository = Repository::new();
    repository.write("README.md", "# Fixture\n");
    repository.commit_all();

    let output = repository.codeint(&["check"]);

    assert_success(&output);
    assert_eq!(stdout(&output), "files: 0\nsource_lines: 0\nsource_sets:\n");
}

fn not_in_a_repository_message(folder: &Path) -> String {
    format!(
        "codeint: {} is not inside a Git repository\n\
         Run codeint inside a Git repository, or pass a folder inside one: codeint check <path>\n",
        folder.display()
    )
}

fn assert_operational_error(output: &Output, expected_stderr: &str) {
    assert_eq!(output.status.code(), Some(2));
    assert!(
        stdout(output).is_empty(),
        "unexpected output: {}",
        stdout(output)
    );
    assert_eq!(String::from_utf8_lossy(&output.stderr), expected_stderr);
}

#[test]
fn check_of_a_path_that_does_not_exist_names_the_path_and_exits_2() {
    let repository = Repository::new();
    repository.write("src/main.ts", "export const main = 1;\n");
    repository.commit_all();

    let output = repository.codeint(&["check", "src/missing"]);

    assert_operational_error(
        &output,
        "codeint: src/missing does not exist\n\
         Pass a folder that exists, or leave the path out to measure the current folder.\n",
    );
}

#[test]
fn check_of_a_file_path_says_to_pass_a_folder_and_exits_2() {
    let repository = Repository::new();
    repository.write("src/main.ts", "export const main = 1;\n");
    repository.commit_all();

    let output = repository.codeint(&["check", "src/main.ts"]);

    assert_operational_error(
        &output,
        "codeint: src/main.ts is not a folder\n\
         Pass a folder, not a file; codeint measures the whole working tree that contains it.\n",
    );
}

#[test]
fn check_of_a_subfolder_measures_the_whole_working_tree() {
    let repository = Repository::new();
    repository.write("src/main.ts", "export const main = 1;\n");
    repository.write(
        "lib/util.ts",
        "export const util = 1;\nexport const more = 2;\n",
    );
    repository.commit_all();

    let output = repository.codeint(&["check", "src"]);

    assert_success(&output);
    assert_eq!(summary(&output), "files: 2\nsource_lines: 3\n");
}

#[test]
fn check_of_a_folder_outside_a_git_repository_names_the_folder_and_exits_2() {
    let repository = Repository::new();
    let outside = tempfile::tempdir().expect("create a temporary folder");
    let canonical = fs::canonicalize(outside.path()).expect("resolve the temporary folder");

    let output = repository.codeint(&["check", &canonical.display().to_string()]);

    assert_operational_error(&output, &not_in_a_repository_message(&canonical));
}

#[test]
fn an_unknown_option_prints_the_usage_error_and_exits_2() {
    let repository = Repository::new();

    let output = repository.codeint(&["check", "--unknown"]);

    assert_operational_error(
        &output,
        "error: unexpected argument '--unknown' found\n\
         \n\
         \x20 tip: to pass '--unknown' as a value, use '-- --unknown'\n\
         \n\
         Usage: codeint check [OPTIONS] [PATH]\n\
         \n\
         For more information, try '--help'.\n",
    );
}

#[test]
fn an_unknown_format_names_the_formats_codeint_prints_and_exits_2() {
    let repository = Repository::new();

    let output = repository.codeint(&["check", "--format", "yaml"]);

    assert_operational_error(
        &output,
        "error: invalid value 'yaml' for '--format <FORMAT>'\n\
         \x20 [possible values: toon, text, json, sarif, markdown, codeclimate]\n\
         \n\
         For more information, try '--help'.\n",
    );
}

#[test]
fn an_unknown_command_prints_the_usage_error_and_exits_2() {
    let repository = Repository::new();

    let output = repository.codeint(&["measure"]);

    assert_operational_error(
        &output,
        "error: unrecognized subcommand 'measure'\n\
         \n\
         Usage: codeint <COMMAND>\n\
         \n\
         For more information, try '--help'.\n",
    );
}

#[cfg(unix)]
fn run_codeint_with_closed_stdout(directory: &Path, args: &[&str]) -> Output {
    let script = concat!(
        "import os, subprocess, sys\n",
        "reader, writer = os.pipe()\n",
        "os.close(reader)\n",
        "try:\n",
        "    completed = subprocess.run(sys.argv[1:], stdout=writer, stderr=subprocess.PIPE)\n",
        "finally:\n",
        "    os.close(writer)\n",
        "sys.stderr.buffer.write(completed.stderr)\n",
        "sys.exit(completed.returncode)\n",
    );
    let (_launcher_folder, launcher) = crate::common::isolated_codeint_launcher();
    std::process::Command::new("python3")
        .args(["-c", script])
        .arg(launcher)
        .args(args)
        .current_dir(directory)
        .env("RUST_BACKTRACE", "1")
        .output()
        .expect("run codeint with closed standard output")
}

#[cfg(not(unix))]
fn run_codeint_with_closed_stdout(directory: &Path, args: &[&str]) -> Output {
    let (reader, writer) = std::io::pipe().expect("create a pipe");
    drop(reader);
    crate::common::codeint_command()
        .args(args)
        .current_dir(directory)
        .env("RUST_BACKTRACE", "1")
        .stdout(writer)
        .output()
        .expect("run codeint with closed standard output")
}

#[test]
fn a_closed_standard_output_is_an_operational_error_and_not_a_panic() {
    let repository = Repository::new();
    repository.write("src/main.ts", "export const main = 1;\n");
    repository.commit_all();

    let output = run_codeint_with_closed_stdout(repository.path(), &["check"]);

    assert_eq!(output.status.code(), Some(2));
    let message = String::from_utf8_lossy(&output.stderr);
    assert!(
        message.starts_with("codeint: cannot write the report to standard output: ")
            && message.ends_with("\nKeep standard output open until codeint exits.\n"),
        "unexpected message: {message}"
    );
}

#[test]
fn output_writes_exactly_the_standard_output_report_to_the_file_and_prints_nothing() {
    let repository = Repository::new();
    repository.write(
        "src/main.ts",
        "export const main = 1;\nexport const more = 2;\n",
    );
    repository.commit_all();
    let printed = repository.codeint(&["check"]);
    assert_success(&printed);

    let output = repository.codeint(&["check", "--output", "report.toon"]);

    assert_success(&output);
    assert!(
        stdout(&output).is_empty(),
        "unexpected output: {}",
        stdout(&output)
    );
    assert!(output.stderr.is_empty());
    let saved = fs::read(repository.path().join("report.toon")).expect("read the report file");
    assert_eq!(saved, printed.stdout);
    assert_eq!(saved, report_without_findings(1, 2).as_bytes());
}

#[test]
fn output_replaces_an_existing_file() {
    let repository = Repository::new();
    repository.write("src/main.ts", "export const main = 1;\n");
    repository.commit_all();
    fs::write(
        repository.path().join("report.toon"),
        "an older and longer report\nthat spans two lines\n",
    )
    .expect("write the older report");

    let output = repository.codeint(&["check", "--output", "report.toon"]);

    assert_success(&output);
    assert_eq!(
        fs::read_to_string(repository.path().join("report.toon")).expect("read the report file"),
        report_without_findings(1, 1)
    );
}

#[test]
fn output_in_a_folder_that_does_not_exist_names_the_path_and_exits_2_before_measuring() {
    let repository = Repository::new();
    repository.write("src/broken.ts", "export const = ;\n");
    repository.commit_all();

    let output = repository.codeint(&["check", "--output", "reports/today/report.toon"]);

    assert_operational_error(
        &output,
        "codeint: cannot write the report to reports/today/report.toon: reports/today is not a folder that exists\n\
         Create the folder first, or pass --output a file path in a folder that exists.\n",
    );
    assert!(!repository.path().join("reports").exists());
}

#[test]
fn output_to_a_folder_names_the_path_and_exits_2() {
    let repository = Repository::new();
    repository.write("src/main.ts", "export const main = 1;\n");
    repository.commit_all();

    let output = repository.codeint(&["check", "--output", "src"]);

    assert_unwritable_output(&output, "src");
}

#[cfg(unix)]
#[test]
fn output_to_a_read_only_file_names_the_path_exits_2_and_keeps_the_file() {
    use std::os::unix::fs::PermissionsExt;

    let repository = Repository::new();
    repository.write("src/main.ts", "export const main = 1;\n");
    repository.commit_all();
    let report = repository.path().join("report.toon");
    fs::write(&report, "kept\n").expect("write the read-only report");
    fs::set_permissions(&report, fs::Permissions::from_mode(0o444)).expect("make it read-only");

    let output = repository.codeint(&["check", "--output", "report.toon"]);

    assert_unwritable_output(&output, "report.toon");
    assert_eq!(
        fs::read_to_string(&report).expect("read the report"),
        "kept\n"
    );
}

fn assert_unwritable_output(output: &Output, path: &str) {
    assert_eq!(output.status.code(), Some(2));
    assert!(stdout(output).is_empty());
    let message = String::from_utf8_lossy(&output.stderr);
    assert!(
        message.starts_with(&format!("codeint: cannot write the report to {path}: "))
            && message.ends_with(
                "\nPass --output a file path that you have permission to write, not a folder.\n"
            )
            && message.lines().count() == 2,
        "unexpected message: {message}"
    );
}

const NO_DUPLICATION: &str = "duplication:\n  ratio: 0\n  metric_version: 4\n  reference_range:\n    low: 0.02\n    high: 0.329\n    source: \"codeint stratified panel of 100 TypeScript and JavaScript repositories, ADR 0035, eval/panels.json, 2026-12-16, commit fa0fa001c651\"\n  clone_lines: 0\n  clone_groups: []\n";

const CART_TOTAL: &str = concat!(
    "export function total(items: { price: number; discount: number; quantity: number }[]): number {\n",
    "  let sum = 0;\n",
    "  for (const item of items.filter(Boolean)) {\n",
    "    if (item.quantity > 0) {\n",
    "      sum += (item.price - item.discount) * item.quantity;\n",
    "    }\n",
    "  }\n",
    "  return Math.round(sum * 100) / 100;\n",
    "}\n",
);

#[test]
fn two_copies_of_one_function_across_files_form_one_clone_group_with_both_locations() {
    let repository = Repository::new();
    repository.write("src/cart.ts", CART_TOTAL);
    repository.write(
        "src/invoice.ts",
        &format!("const currency = 'EUR';\n{CART_TOTAL}export const label = currency;\n"),
    );
    repository.commit_all();

    let output = repository.codeint(&["check"]);

    assert_success(&output);
    assert_eq!(summary(&output), "files: 2\nsource_lines: 20\n");
    assert_eq!(
        production_section(&output, "duplication"),
        expected_single_cart_clone("0.9", "src/invoice.ts,2,10")
    );
}

fn expected_single_cart_clone(ratio: &str, second_location: &str) -> String {
    format!(
        "duplication:\n  ratio: {ratio}\n  metric_version: 4\n  reference_range:\n    low: 0.02\n    high: 0.329\n    source: \"codeint stratified panel of 100 TypeScript and JavaScript repositories, ADR 0035, eval/panels.json, 2026-12-16, commit fa0fa001c651\"\n  clone_lines: 18\n  clone_groups[1]:\n    - id: <id>\n      tokens: 83\n      locations[2]{{path,start_line,end_line}}:\n        src/cart.ts,1,9\n        {second_location}\n      actions[2]: extract-shared-function,deduplicate-code\n      auto_fixable: false\n"
    )
}

const ORDER_TOTAL_RENAMED: &str = concat!(
    "export function amount(lines: { cost: number; rebate: number; count: number }[]): number {\n",
    "  let result = 100;\n",
    "  for (const line of lines.filter(Present)) {\n",
    "    if (line.count > 5) {\n",
    "      result += (line.cost - line.rebate) * line.count;\n",
    "    }\n",
    "  }\n",
    "  return Tally.floor(result * 10) / 1000;\n",
    "}\n",
);

const CART_TOTAL_RESTRUCTURED: &str = concat!(
    "export function total(items: { price: number; discount: number; quantity: number }[]): number {\n",
    "  let sum = 0;\n",
    "  for (const item of items.filter(Boolean)) {\n",
    "    while (item.quantity > 0) {\n",
    "      sum += (item.price - item.discount) * item.quantity;\n",
    "    }\n",
    "  }\n",
    "  return Math.round(sum * 100) / 100 + 1;\n",
    "}\n",
);

#[test]
fn copies_that_differ_only_in_names_and_literal_values_form_one_clone_group() {
    let repository = Repository::new();
    repository.write("src/cart.ts", CART_TOTAL);
    repository.write("src/order.ts", ORDER_TOTAL_RENAMED);
    repository.commit_all();

    let output = repository.codeint(&["check"]);

    assert_success(&output);
    assert_eq!(
        production_section(&output, "duplication"),
        expected_single_cart_clone("1", "src/order.ts,1,9")
    );
}

#[test]
fn copies_with_a_different_structure_do_not_form_a_clone_group() {
    let repository = Repository::new();
    repository.write("src/cart.ts", CART_TOTAL);
    repository.write("src/restructured.ts", CART_TOTAL_RESTRUCTURED);
    repository.commit_all();

    let output = repository.codeint(&["check"]);

    assert_success(&output);
    assert_eq!(production_section(&output, "duplication"), NO_DUPLICATION);
}

#[test]
fn copies_of_a_fragment_below_the_minimum_clone_size_are_ignored() {
    let small = "export function double(value: number): number {\n  return value * 2;\n}\n";
    let repository = Repository::new();
    repository.write("src/first.ts", small);
    repository.write("src/second.ts", small);
    repository.commit_all();

    let output = repository.codeint(&["check"]);

    assert_success(&output);
    assert_eq!(summary(&output), "files: 2\nsource_lines: 6\n");
    assert_eq!(production_section(&output, "duplication"), NO_DUPLICATION);
}

const AREA_OF_75_TOKENS: &str = concat!(
    "export default function area(width: number, height: number, depth: number) {\n",
    "  const base = width * height;\n",
    "  const side = height * depth;\n",
    "  const volume = base * depth / 2;\n",
    "  const half = volume - side % 3;\n",
    "  if (base > side) {\n",
    "    return base * depth + half;\n",
    "  }\n",
    "  return side * width - base + 1;\n",
    "}\n",
);

#[test]
fn a_copy_of_74_tokens_is_not_a_clone_group_and_a_copy_of_75_tokens_is() {
    let without_default =
        AREA_OF_75_TOKENS.replacen("export default function", "export function", 1);
    let below = Repository::new();
    below.write("src/first.ts", &without_default);
    below.write("src/second.ts", &without_default);
    below.commit_all();
    let at = Repository::new();
    at.write("src/first.ts", AREA_OF_75_TOKENS);
    at.write("src/second.ts", AREA_OF_75_TOKENS);
    at.commit_all();

    let below_output = below.codeint(&["check"]);
    let at_output = at.codeint(&["check"]);

    assert_success(&below_output);
    assert_success(&at_output);
    assert_eq!(
        production_section(&at_output, "duplication"),
        concat!(
            "duplication:\n",
            "  ratio: 1\n",
            "  metric_version: 4\n",
            "  reference_range:\n",
            "    low: 0.02\n",
            "    high: 0.329\n",
            "    source: \"codeint stratified panel of 100 TypeScript and JavaScript repositories, ADR 0035, eval/panels.json, 2026-12-16, commit fa0fa001c651\"\n",
            "  clone_lines: 20\n",
            "  clone_groups[1]:\n",
            "    - id: <id>\n",
            "      tokens: 75\n",
            "      locations[2]{path,start_line,end_line}:\n",
            "        src/first.ts,1,10\n",
            "        src/second.ts,1,10\n",
            "      actions[2]: extract-shared-function,deduplicate-code\n",
            "      auto_fixable: false\n",
        )
    );
    assert_eq!(
        production_section(&below_output, "duplication"),
        NO_DUPLICATION
    );
}

fn write_21_clone_groups_of_equal_size(repository: &Repository) {
    let one_token_swaps = [
        ("let sum", "var sum"),
        ("const item", "let item"),
        (" > ", " < "),
        (" += ", " -= "),
        (" * ", " / "),
    ];
    for index in 1..=21 {
        let total = one_token_swaps.iter().enumerate().fold(
            CART_TOTAL.to_owned(),
            |total, (bit, (from, to))| {
                if index & (1 << bit) == 0 {
                    total
                } else {
                    total.replace(from, to)
                }
            },
        );
        repository.write(&format!("src/a{index:02}.ts"), &total);
        repository.write(&format!("src/b{index:02}.ts"), &total);
    }
}

fn clone_groups_by_first_location(output: &Output) -> Vec<String> {
    production_section(output, "duplication")
        .lines()
        .map(str::trim_start)
        .filter(|line| {
            line.starts_with("clone_groups")
                || line.starts_with("findings_left_out")
                || line.starts_with("src/a")
        })
        .map(str::to_string)
        .collect()
}

#[test]
fn the_report_lists_20_clone_groups_and_says_how_many_it_left_out() {
    let repository = Repository::new();
    write_21_clone_groups_of_equal_size(&repository);
    repository.commit_all();

    let output = repository.codeint(&["check"]);

    assert_success(&output);
    let mut expected = vec!["clone_groups[20]:".to_string()];
    expected.extend((1..=20).map(|index| format!("src/a{index:02}.ts,1,9")));
    expected.push("findings_left_out: 1".to_string());
    assert_eq!(clone_groups_by_first_location(&output), expected);
}

#[test]
fn all_lists_every_clone_group() {
    let repository = Repository::new();
    write_21_clone_groups_of_equal_size(&repository);
    repository.commit_all();

    let output = repository.codeint(&["check", "--all"]);

    assert_success(&output);
    let mut expected = vec!["clone_groups[21]:".to_string()];
    expected.extend((1..=21).map(|index| format!("src/a{index:02}.ts,1,9")));
    assert_eq!(clone_groups_by_first_location(&output), expected);
}

fn import_and_export_declarations(prefix: &str) -> String {
    format!(
        concat!(
            "import {p}Default, {{ {p}One, {p}Two as {p}Three }} from '{p}-alpha';\n",
            "import * as {p}All from '{p}-beta';\n",
            "import type {{ {p}Shape, {p}Size }} from '{p}-gamma';\n",
            "import '{p}-side-effect';\n",
            "import {p}Legacy = require('{p}-legacy');\n",
            "export * from '{p}-delta';\n",
            "export * as {p}Bundle from '{p}-epsilon';\n",
            "export {{ {p}Four, {p}Five as {p}Six }} from '{p}-zeta';\n",
            "export type {{ {p}Seven }} from '{p}-eta';\n",
            "export {{ {p}Default, {p}One as {p}Eight, {p}All, {p}Legacy }};\n",
        ),
        p = prefix
    )
}

#[test]
fn files_whose_only_shared_code_is_a_long_import_list_form_no_clone_group() {
    let repository = Repository::new();
    repository.write(
        "src/first.ts",
        &format!(
            "{}export const first = 1;\n",
            import_and_export_declarations("first")
        ),
    );
    repository.write(
        "src/second.ts",
        &format!(
            "{}export function second(): string {{\n  return 'two';\n}}\n",
            import_and_export_declarations("second")
        ),
    );
    repository.commit_all();

    let output = repository.codeint(&["check"]);

    assert_success(&output);
    assert_eq!(production_section(&output, "duplication"), NO_DUPLICATION);
}

#[test]
fn a_copied_function_after_a_shared_import_list_forms_a_clone_group_of_the_function_alone() {
    let repository = Repository::new();
    repository.write(
        "src/first.ts",
        &format!("{}{CART_TOTAL}", import_and_export_declarations("first")),
    );
    repository.write(
        "src/second.ts",
        &format!(
            "{}{ORDER_TOTAL_RENAMED}",
            import_and_export_declarations("second")
        ),
    );
    repository.commit_all();

    let output = repository.codeint(&["check"]);

    assert_success(&output);
    assert_eq!(
        production_section(&output, "duplication"),
        concat!(
            "duplication:\n",
            "  ratio: 0.4737\n",
            "  metric_version: 4\n",
            "  reference_range:\n",
            "    low: 0.02\n",
            "    high: 0.329\n",
            "    source: \"codeint stratified panel of 100 TypeScript and JavaScript repositories, ADR 0035, eval/panels.json, 2026-12-16, commit fa0fa001c651\"\n",
            "  clone_lines: 18\n",
            "  clone_groups[1]:\n",
            "    - id: <id>\n",
            "      tokens: 83\n",
            "      locations[2]{path,start_line,end_line}:\n",
            "        src/first.ts,11,19\n",
            "        src/second.ts,11,19\n",
            "      actions[2]: extract-shared-function,deduplicate-code\n",
            "      auto_fixable: false\n",
        )
    );
}

fn data_table(name: &str, rows: usize) -> String {
    let rows: String = (1..=rows)
        .map(|row| format!("  {name}{row}: '{name}-value-{row}',\n"))
        .collect();
    format!("export const {name} = {{\n{rows}}};\n")
}

#[test]
fn a_long_table_of_same_shaped_rows_forms_no_clone_group() {
    let repository = Repository::new();
    repository.write("src/colors.ts", &data_table("color", 40));
    repository.write("src/labels.ts", &data_table("label", 40));
    repository.commit_all();

    let output = repository.codeint(&["check"]);

    assert_success(&output);
    assert_eq!(summary(&output), "files: 2\nsource_lines: 84\n");
    assert_eq!(production_section(&output, "duplication"), NO_DUPLICATION);
}

fn no_import_cycles(modules: usize) -> String {
    format!(
        "import_cycles:\n\
         \x20 ratio: 0\n\
         \x20 metric_version: 5\n\
         \x20 reference_range:\n\
         \x20   low: 0\n\
         \x20   high: 0.182\n\
         \x20   source: \"codeint stratified panel of 100 TypeScript and JavaScript repositories, ADR 0035, eval/panels.json, 2026-12-16, commit fa0fa001c651\"\n\
         \x20 modules_in_import_cycles: 0\n\
         \x20 modules: {modules}\n\
         \x20 findings: []\n\
         \x20 unresolved_imports:\n\
         \x20   count: 0\n\
         \x20   imports: []\n"
    )
}

fn check_committed(files: &[(&str, &str)]) -> Output {
    let repository = Repository::new();
    for &(path, contents) in files {
        repository.write(path, contents);
    }
    repository.commit_all();
    repository.codeint(&["check"])
}

fn expected_import_cycles_section(
    ratio: &str,
    in_cycles: usize,
    modules: usize,
    cycles: &[&[&str]],
    unresolved: &str,
) -> String {
    let mut section = format!(
        "import_cycles:\n  ratio: {ratio}\n  metric_version: 5\n  reference_range:\n    low: 0\n    high: 0.182\n    source: \"codeint stratified panel of 100 TypeScript and JavaScript repositories, ADR 0035, eval/panels.json, 2026-12-16, commit fa0fa001c651\"\n  modules_in_import_cycles: {in_cycles}\n  modules: {modules}\n  findings[{}]:\n",
        cycles.len()
    );
    for cycle in cycles {
        section.push_str(&format!(
            "    - id: <id>\n      modules[{}]: {}\n      actions[2]: break-import-cycle,extract-shared-module\n      auto_fixable: false\n",
            cycle.len(),
            cycle.join(",")
        ));
    }
    section.push_str(unresolved);
    section
}

const NO_UNRESOLVED_IMPORTS: &str = "  unresolved_imports:\n    count: 0\n    imports: []\n";

fn assert_production_import_cycles(
    files: &[(&str, &str)],
    ratio: &str,
    in_cycles: usize,
    modules: usize,
    cycles: &[&[&str]],
    unresolved: &str,
) {
    let output = check_committed(files);
    assert_success(&output);
    assert_eq!(
        production_section(&output, "import_cycles"),
        expected_import_cycles_section(ratio, in_cycles, modules, cycles, unresolved)
    );
}

#[test]
fn three_files_that_import_each_other_in_a_ring_form_one_import_cycle() {
    assert_production_import_cycles(
        &[
            (
                "src/a.ts",
                "import { b } from './b';\nexport const a = () => b();\n",
            ),
            (
                "src/b.ts",
                "import { c } from './c.ts';\nexport const b = () => c();\n",
            ),
            (
                "src/c.ts",
                "import { a } from './a.js';\nexport const c = () => a();\n",
            ),
            ("src/main.ts", "import { a } from './a';\na();\n"),
        ],
        "0.75",
        3,
        4,
        &[&["src/a.ts", "src/b.ts", "src/c.ts"]],
        NO_UNRESOLVED_IMPORTS,
    );
}

#[test]
fn a_cycle_through_a_tsconfig_path_alias_is_an_import_cycle() {
    assert_production_import_cycles(
        &[
            (
                "tsconfig.base.json",
                "{\n  \"compilerOptions\": {\n    \"baseUrl\": \".\",\n    \"paths\": { \"@app/*\": [\"src/app/*\"] }\n  }\n}\n",
            ),
            (
                "tsconfig.json",
                "{ \"extends\": \"./tsconfig.base.json\", \"include\": [\"src\"] }\n",
            ),
            (
                "src/app/orders.ts",
                "import { users } from '@app/users';\nexport const orders = () => users();\n",
            ),
            (
                "src/app/users.ts",
                "import { orders } from 'src/app/orders';\nexport const users = () => orders();\n",
            ),
            (
                "src/main.ts",
                "import { orders } from '@app/orders';\norders();\n",
            ),
        ],
        "0.6667",
        2,
        3,
        &[&["src/app/orders.ts", "src/app/users.ts"]],
        NO_UNRESOLVED_IMPORTS,
    );
}

#[test]
fn a_cycle_through_the_exports_of_a_workspace_package_is_an_import_cycle() {
    assert_production_import_cycles(
        &[
            (
                "package.json",
                "{ \"name\": \"shop\", \"private\": true, \"workspaces\": [\"packages/*\"] }\n",
            ),
            (
                "packages/billing/package.json",
                concat!(
                    "{\n",
                    "  \"name\": \"@shop/billing\",\n",
                    "  \"exports\": {\n",
                    "    \".\": { \"types\": \"./src/index.ts\", \"import\": \"./dist/index.js\" },\n",
                    "    \"./invoices\": \"./src/invoices/public.ts\"\n",
                    "  }\n",
                    "}\n",
                ),
            ),
            (
                "packages/billing/src/index.ts",
                "import { customer } from '@shop/accounts';\nexport const bill = () => customer();\n",
            ),
            (
                "packages/billing/src/invoices/public.ts",
                "export const invoice = () => 1;\n",
            ),
            (
                "packages/accounts/package.json",
                "{ \"name\": \"@shop/accounts\", \"exports\": \"./lib/accounts.ts\" }\n",
            ),
            (
                "packages/accounts/lib/accounts.ts",
                concat!(
                    "import { bill } from '@shop/billing';\n",
                    "import { invoice } from '@shop/billing/invoices';\n",
                    "export const customer = () => bill() + invoice();\n",
                ),
            ),
        ],
        "0.6667",
        2,
        3,
        &[&[
            "packages/accounts/lib/accounts.ts",
            "packages/billing/src/index.ts",
        ]],
        NO_UNRESOLVED_IMPORTS,
    );
}

fn assert_no_production_import_cycles(files: &[(&str, &str)]) {
    let output = check_committed(files);
    assert_success(&output);
    assert_eq!(
        production_section(&output, "import_cycles"),
        no_import_cycles(files.len())
    );
}

#[test]
fn a_diamond_of_imports_without_a_cycle_reports_no_import_cycle() {
    assert_no_production_import_cycles(&[
        (
            "src/main.ts",
            "import { left } from './left';\nimport { right } from './right';\nleft(right());\n",
        ),
        (
            "src/left.ts",
            "import { shared } from './shared';\nexport const left = (value: number) => shared(value);\n",
        ),
        (
            "src/right.ts",
            "import { shared } from './shared';\nexport const right = () => shared(1);\n",
        ),
        (
            "src/shared.ts",
            "export const shared = (value: number) => value;\n",
        ),
    ]);
}

#[test]
fn dynamic_import_and_require_are_runtime_imports_that_close_a_cycle() {
    assert_production_import_cycles(
        &[
            (
                "lib/loader.js",
                "export const load = () => import(`./plugin.js`);\n",
            ),
            (
                "lib/plugin.js",
                "const helpers = require('./helpers');\nexport default helpers;\n",
            ),
            (
                "lib/helpers.js",
                "const { load } = require('./loader');\nmodule.exports = { load };\n",
            ),
            (
                "lib/standalone.js",
                "const path = require('node:path');\nexport const join = path.join;\n",
            ),
        ],
        "0.75",
        3,
        4,
        &[&["lib/helpers.js", "lib/loader.js", "lib/plugin.js"]],
        NO_UNRESOLVED_IMPORTS,
    );
}

#[test]
fn type_only_imports_and_exports_do_not_form_an_import_cycle() {
    assert_no_production_import_cycles(&[
        (
            "src/user.ts",
            "import type { Order } from './order';\nexport interface User { orders: Order[] }\n",
        ),
        (
            "src/order.ts",
            "import { type User } from './user';\nexport interface Order { owner: User }\n",
        ),
        (
            "src/index.ts",
            "export type { User } from './user';\nexport type * from './order';\n",
        ),
        (
            "src/barrel.ts",
            "import { type Order } from './order';\nexport * from './index';\nexport const none: Order[] = [];\n",
        ),
    ]);
}

#[test]
fn a_mixed_import_or_reexport_with_one_value_specifier_closes_an_import_cycle() {
    assert_production_import_cycles(
        &[
            (
                "src/shape.ts",
                "import { type Unit, scale } from './unit';\nexport interface Shape { unit: Unit }\nconst area = (side: number) => scale(side * side);\nexport default area;\n",
            ),
            (
                "src/unit.ts",
                "export { type Ratio, ratio } from './ratio';\nexport type Unit = 'cm';\nexport const scale = (value: number) => value;\n",
            ),
            (
                "src/ratio.ts",
                "import area, { type Shape } from './shape';\nexport type Ratio = number;\nexport const ratio = (shape: Shape) => area(1) / shape.unit.length;\n",
            ),
        ],
        "1",
        3,
        3,
        &[&["src/ratio.ts", "src/shape.ts", "src/unit.ts"]],
        NO_UNRESOLVED_IMPORTS,
    );
}

#[test]
fn each_import_cycle_is_a_finding_and_the_ratio_counts_every_module_in_one() {
    let repository = Repository::new();
    repository.write("src/a.ts", "export * from './b';\n");
    repository.write(
        "src/b.ts",
        "export { a } from './a';\nexport const b = 1;\n",
    );
    repository.write("src/x/index.ts", "import '../y';\n");
    repository.write("src/y.ts", "import './x';\nimport './z';\n");
    repository.write("src/z.ts", "import 'lodash';\nimport './missing';\n");
    repository.write("src/self.ts", "import './self';\n");
    repository.write("src/data.json", "{}\n");
    repository.write(
        "src/reader.ts",
        "import data from './data.json';\nexport { data };\n",
    );
    repository.commit_all();

    let output = repository.codeint(&["check"]);

    assert_success(&output);
    assert_eq!(summary(&output), "files: 7\nsource_lines: 11\n");
    assert_eq!(
        production_section(&output, "import_cycles"),
        expected_import_cycles_section(
            "0.7143",
            5,
            7,
            &[
                &["src/a.ts", "src/b.ts"],
                &["src/x/index.ts", "src/y.ts"],
                &["src/self.ts"],
            ],
            concat!(
                "  unresolved_imports:\n",
                "    count: 1\n",
                "    imports[1]{importer,specifier,reason}:\n",
                "      src/z.ts,./missing,\"no file of the repository matches \\\"./missing\\\"\"\n",
            ),
        )
    );
}

fn write_21_self_importing_modules(repository: &Repository) {
    for index in 1..=21 {
        repository.write(
            &format!("src/self{index:02}.ts"),
            &format!("import './self{index:02}';\n"),
        );
    }
}

fn import_cycle_findings(output: &Output) -> Vec<String> {
    production_section(output, "import_cycles")
        .lines()
        .map(str::trim_start)
        .skip_while(|line| !line.starts_with("findings"))
        .take_while(|line| *line != "unresolved_imports:")
        .map(str::to_string)
        .collect()
}

fn expected_self_import_cycle_findings(count: usize, left_out: Option<usize>) -> Vec<String> {
    let mut expected = vec![format!("findings[{count}]:")];
    expected.extend((1..=count).flat_map(|index| {
        [
            "- id: <id>".to_string(),
            format!("modules[1]: src/self{index:02}.ts"),
            "actions[2]: break-import-cycle,extract-shared-module".to_string(),
            "auto_fixable: false".to_string(),
        ]
    }));
    if let Some(left_out) = left_out {
        expected.push(format!("findings_left_out: {left_out}"));
    }
    expected
}

#[test]
fn the_report_lists_20_import_cycles_and_says_how_many_it_left_out() {
    let repository = Repository::new();
    write_21_self_importing_modules(&repository);
    repository.commit_all();

    let output = repository.codeint(&["check"]);

    assert_success(&output);
    assert_eq!(
        import_cycle_findings(&output),
        expected_self_import_cycle_findings(20, Some(1))
    );
}

#[test]
fn all_lists_every_import_cycle() {
    let repository = Repository::new();
    write_21_self_importing_modules(&repository);
    repository.commit_all();

    let output = repository.codeint(&["check", "--all"]);

    assert_success(&output);
    assert_eq!(
        import_cycle_findings(&output),
        expected_self_import_cycle_findings(21, None)
    );
}

#[test]
fn each_source_set_finds_import_cycles_only_among_its_own_modules() {
    let output = check_committed(&[
        (
            "src/greet.ts",
            "import { check } from './greet.test';\nexport const greet = () => check;\n",
        ),
        (
            "src/greet.test.ts",
            "import { greet } from './greet';\nimport { helper } from './helper.test';\nexport const check = greet;\nexport const used = helper;\n",
        ),
        (
            "src/helper.test.ts",
            "import { used } from './greet.test';\nexport const helper = () => used;\n",
        ),
    ]);

    assert_success(&output);
    assert_eq!(
        metric_section(&output, "production", "import_cycles"),
        no_import_cycles(1)
    );
    assert_eq!(
        metric_section(&output, "test", "import_cycles"),
        expected_import_cycles_section(
            "1",
            2,
            2,
            &[&["src/greet.test.ts", "src/helper.test.ts"]],
            NO_UNRESOLVED_IMPORTS,
        )
    );
}

#[test]
fn unresolved_imports_are_counted_and_listed_and_the_import_cycle_is_still_found() {
    assert_production_import_cycles(
        &[
            (
                "src/a.ts",
                "import { b } from './b';\nimport { gone } from './gone';\nexport const a = () => b(gone);\n",
            ),
            (
                "src/b.ts",
                "import { a } from './a';\nexport const b = (value: unknown) => a() ?? value;\n",
            ),
            (
                "src/c.ts",
                "const outside = require('../../outside');\nexport const c = outside;\n",
            ),
        ],
        "0.6667",
        2,
        3,
        &[&["src/a.ts", "src/b.ts"]],
        concat!(
            "  unresolved_imports:\n",
            "    count: 2\n",
            "    imports[2]{importer,specifier,reason}:\n",
            "      src/a.ts,./gone,\"no file of the repository matches \\\"./gone\\\"\"\n",
            "      src/c.ts,../../outside,\"\\\"../../outside\\\" leads outside the repository\"\n",
        ),
    );
}

#[test]
fn bare_imports_of_external_packages_and_built_in_modules_are_not_unresolved() {
    let repository = Repository::new();
    repository.write(
        "src/main.ts",
        "import 'lodash';\nimport { render } from 'react-dom/client';\nimport { z } from '@scope/schema/v4';\nimport { readFile } from 'node:fs/promises';\nconst path = require('path');\nexport const load = () => import('chalk');\nexport const all = [render, z, readFile, path];\n",
    );
    repository.commit_all();

    let output = repository.codeint(&["check"]);

    assert_success(&output);
    assert_eq!(
        production_section(&output, "import_cycles"),
        no_import_cycles(1)
    );
}

fn write_21_unresolved_imports_in_two_files(repository: &Repository) {
    let imports = |names: std::ops::RangeInclusive<usize>| -> String {
        names
            .rev()
            .map(|index| format!("import './missing{index:02}';\n"))
            .collect()
    };
    repository.write("src/later.ts", &imports(12..=21));
    repository.write("src/earlier.ts", &imports(1..=11));
}

fn unresolved_import_rows(output: &Output) -> Vec<String> {
    production_section(output, "import_cycles")
        .lines()
        .map(str::trim_start)
        .skip_while(|line| *line != "unresolved_imports:")
        .skip(1)
        .map(|line| line.split(",\"").next().unwrap_or(line).to_string())
        .collect()
}

fn unresolved_import_row(importer: &str, index: usize) -> String {
    format!("{importer},./missing{index:02}")
}

fn unresolved_import_rows_of_both_files(later_to: usize) -> Vec<String> {
    (1..=11)
        .map(|index| unresolved_import_row("src/earlier.ts", index))
        .chain((12..=later_to).map(|index| unresolved_import_row("src/later.ts", index)))
        .collect()
}

#[test]
fn the_report_lists_the_first_20_unresolved_imports_by_importer_and_says_how_many_it_left_out() {
    let repository = Repository::new();
    write_21_unresolved_imports_in_two_files(&repository);
    repository.commit_all();

    let output = repository.codeint(&["check"]);

    assert_success(&output);
    let mut expected = vec![
        "count: 21".to_string(),
        "imports[20]{importer,specifier,reason}:".to_string(),
    ];
    expected.extend(unresolved_import_rows_of_both_files(20));
    expected.push("imports_left_out: 1".to_string());
    assert_eq!(unresolved_import_rows(&output), expected);
}

#[test]
fn all_lists_every_unresolved_import() {
    let repository = Repository::new();
    write_21_unresolved_imports_in_two_files(&repository);
    repository.commit_all();

    let output = repository.codeint(&["check", "--all"]);

    assert_success(&output);
    let mut expected = vec![
        "count: 21".to_string(),
        "imports[21]{importer,specifier,reason}:".to_string(),
    ];
    expected.extend(unresolved_import_rows_of_both_files(21));
    assert_eq!(unresolved_import_rows(&output), expected);
}

#[test]
fn an_unresolved_import_of_a_test_file_is_reported_in_the_test_source_set_only() {
    let repository = Repository::new();
    repository.write("src/greet.ts", "export const greet = 'hello';\n");
    repository.write(
        "src/greet.test.ts",
        "import { greet } from './greet';\nimport { fixture } from './fixtures/greeting';\nexport const check = [greet, fixture];\n",
    );
    repository.commit_all();

    let output = repository.codeint(&["check"]);

    assert_success(&output);
    assert_eq!(
        metric_section(&output, "production", "import_cycles"),
        no_import_cycles(1)
    );
    assert_eq!(
        metric_section(&output, "test", "import_cycles"),
        concat!(
            "import_cycles:\n",
            "  ratio: 0\n",
            "  metric_version: 5\n",
            "  reference_range:\n",
            "    low: 0\n",
            "    high: 0.182\n",
            "    source: \"codeint stratified panel of 100 TypeScript and JavaScript repositories, ADR 0035, eval/panels.json, 2026-12-16, commit fa0fa001c651\"\n",
            "  modules_in_import_cycles: 0\n",
            "  modules: 1\n",
            "  findings: []\n",
            "  unresolved_imports:\n",
            "    count: 1\n",
            "    imports[1]{importer,specifier,reason}:\n",
            "      src/greet.test.ts,./fixtures/greeting,\"no file of the repository matches \\\"./fixtures/greeting\\\"\"\n",
        )
    );
}

#[test]
fn files_under_a_build_output_folder_at_any_depth_are_in_the_generated_source_set() {
    let repository = Repository::new();
    repository.write("dist/index.js", "export const a = 1;\n");
    repository.write("packages/web/build/main.js", "export const b = 2;\n");
    repository.write("out/server.mjs", "export const c = 3;\n");
    repository.write("coverage/lcov-report/sorter.js", "export const d = 4;\n");
    repository.write("dist/greet.test.ts", "export const e = 5;\n");
    repository.commit_all();

    let output = repository.codeint(&["check"]);

    assert_success(&output);
    assert_eq!(
        source_set_sizes(&output),
        ["generated: files: 5 source_lines: 5"]
    );
}

#[test]
fn a_file_or_folder_that_only_looks_like_a_build_output_folder_stays_in_production() {
    let repository = Repository::new();
    repository.write("src/dist.ts", "export const a = 1;\n");
    repository.write("src/distance/metres.ts", "export const b = 2;\n");
    repository.write("src/outbox/send.ts", "export const c = 3;\n");
    repository.write("src/builder.ts", "export const d = 4;\n");
    repository.commit_all();

    let output = repository.codeint(&["check"]);

    assert_success(&output);
    assert_eq!(
        source_set_sizes(&output),
        ["production: files: 4 source_lines: 4"]
    );
}

fn line_of_length(name: &str, length: usize) -> String {
    let prefix = format!("export const {name} = \"");
    let padding = length - prefix.len() - "\";".len();
    format!("{prefix}{}\";", "x".repeat(padding))
}

#[test]
fn a_file_whose_lines_average_over_250_characters_is_generated_and_one_of_250_is_not() {
    let repository = Repository::new();
    repository.write(
        "src/long.js",
        &format!(
            "{}\n{}\n",
            line_of_length("a", 250),
            line_of_length("b", 252)
        ),
    );
    repository.write(
        "src/typical.js",
        &format!(
            "{}\n{}\n",
            line_of_length("c", 249),
            line_of_length("d", 251)
        ),
    );
    repository.commit_all();

    let output = repository.codeint(&["check"]);

    assert_success(&output);
    assert_eq!(
        source_set_sizes(&output),
        [
            "production: files: 1 source_lines: 2",
            "generated: files: 1 source_lines: 2",
        ]
    );
}

#[test]
fn blank_lines_do_not_lower_the_average_line_length() {
    let repository = Repository::new();
    repository.write(
        "src/spaced.js",
        &format!("{}\n\n\n  \n\r\n", line_of_length("a", 300)),
    );
    repository.commit_all();

    let output = repository.codeint(&["check"]);

    assert_success(&output);
    assert_eq!(
        source_set_sizes(&output),
        ["generated: files: 1 source_lines: 1"]
    );
}

#[test]
fn line_length_counts_characters_and_not_bytes() {
    let repository = Repository::new();
    let wide_line = format!("export const a = \"{}\";", "é".repeat(230));
    repository.write("src/accents.js", &format!("{wide_line}\n"));
    repository.commit_all();

    let output = repository.codeint(&["check"]);

    assert_success(&output);
    assert_eq!(
        source_set_sizes(&output),
        ["production: files: 1 source_lines: 1"]
    );
}

fn minified_bundle_with_an_eroded_function() -> String {
    let branches: String = (1..=12)
        .map(|value| format!("if(v==={value})return {value};"))
        .collect();
    format!(
        "export function render(v){{{branches}return 0}}export function size(v){{return v.length}}\n"
    )
}

#[test]
fn a_minified_bundle_is_generated() {
    let repository = Repository::new();
    repository.write(
        "public/app.min.js",
        &minified_bundle_with_an_eroded_function(),
    );
    repository.commit_all();

    let output = repository.codeint(&["check"]);

    assert_success(&output);
    assert_eq!(
        source_set_sizes(&output),
        ["generated: files: 1 source_lines: 1"]
    );
}

#[test]
fn a_file_with_a_generated_marker_comment_is_generated_and_one_without_stays_in_production() {
    let repository = Repository::new();
    repository.write(
        "src/api/client.ts",
        "// Code generated by openapi-tool. DO NOT EDIT.\nexport const client = 1;\n",
    );
    repository.write(
        "src/api/handwritten.ts",
        "// Wraps the client.\nexport const wrapper = 2;\n",
    );
    repository.commit_all();

    let output = repository.codeint(&["check"]);

    assert_success(&output);
    assert_eq!(
        source_set_sizes(&output),
        [
            "production: files: 1 source_lines: 1",
            "generated: files: 1 source_lines: 1",
        ]
    );
}

#[test]
fn a_vendored_file_stays_vendored_even_when_a_generated_rule_matches_it() {
    let repository = Repository::new();
    repository.write("vendor/chart/dist/chart.js", "export const a = 1;\n");
    repository.write("build/third_party/zlib.js", "export const b = 2;\n");
    repository.write(
        "vendor/app.min.js",
        &minified_bundle_with_an_eroded_function(),
    );
    repository.write(
        "third_party/schema.ts",
        "// @generated by schema-tool\nexport const c = 3;\n",
    );
    repository.commit_all();

    let output = repository.codeint(&["check"]);

    assert_success(&output);
    assert_eq!(
        source_set_sizes(&output),
        ["vendored: files: 4 source_lines: 4"]
    );
}

#[test]
fn generated_files_do_not_change_production_metrics() {
    let production_only = Repository::new();
    production_only.write("src/nine.ts", &function_with_if_statements("nine", 9));
    production_only.write("src/eleven.ts", &function_with_if_statements("eleven", 11));
    production_only.commit_all();
    let with_generated = Repository::new();
    with_generated.write("src/nine.ts", &function_with_if_statements("nine", 9));
    with_generated.write("src/eleven.ts", &function_with_if_statements("eleven", 11));
    with_generated.write(
        "public/app.min.js",
        &minified_bundle_with_an_eroded_function(),
    );
    with_generated.write("dist/eleven.ts", &function_with_if_statements("eleven", 11));
    with_generated.write("dist/nine.ts", &function_with_if_statements("nine", 9));
    with_generated.commit_all();

    let expected = production_only.codeint(&["check"]);
    let output = with_generated.codeint(&["check"]);

    assert_success(&expected);
    assert_success(&output);
    for metric in ["erosion", "verbosity", "duplication"] {
        let production = production_section(&output, metric);
        assert!(!production.is_empty(), "the report shows {metric}");
        assert_eq!(
            production,
            production_section(&expected, metric),
            "{metric}"
        );
    }
    assert_eq!(
        source_set_sizes(&output),
        [
            "production: files: 2 source_lines: 26",
            "generated: files: 3 source_lines: 27",
        ]
    );
    assert!(
        metric_section(&output, "generated", "erosion").contains(concat!(
            "path: public/app.min.js\n",
            "      line: 1\n",
            "      end_line: 1\n",
            "      name: render\n",
            "      cyclomatic_complexity: 13\n",
            "      cognitive_complexity: 12\n",
            "      source_lines: 1\n",
            "      function_mass: 13\n",
            "      actions[2]: extract-function,simplify-branching\n",
            "      auto_fixable: false\n",
        )),
        "the eroded function of the bundle counts toward the Generated Source set"
    );
}

#[test]
fn a_production_override_in_codeint_json_wins_over_the_test_folder_rule() {
    let repository = Repository::new();
    repository.write(
        "codeint.json",
        r#"{
  "source_sets": {
    "production": ["test/support/**"]
  }
}
"#,
    );
    repository.write("src/main.ts", "export const main = 1;\n");
    repository.write(
        "test/main.ts",
        "export const one = 1;\nexport const two = 2;\n",
    );
    repository.write(
        "packages/app/tests/deep/user.ts",
        "export const user = 1;\nexport const name = 2;\nexport const age = 3;\n",
    );
    repository.write(
        "test/support/server.ts",
        "export const port = 1;\nexport const host = 2;\nexport const path = 3;\nexport const ready = 4;\n",
    );
    repository.commit_all();

    let output = repository.codeint(&["check"]);

    assert_success(&output);
    assert_eq!(
        source_set_sizes(&output),
        [
            "production: files: 2 source_lines: 5",
            "test: files: 2 source_lines: 5",
        ]
    );
}

#[test]
fn a_source_set_override_in_codeint_json_moves_each_matching_file_into_the_named_source_set() {
    let repository = Repository::new();
    repository.write(
        "codeint.json",
        r#"{
  "$schema": "https://raw.githubusercontent.com/avidianity/codeint/v0.1.0/schema/codeint.schema.json",
  "source_sets": {
    "production": ["src/fixtures.test.ts", "dist/handwritten.ts"],
    "test": ["e2e/**"],
    "generated": ["src/proto/*.ts"],
    "vendored": ["lib/legacy/**/*.js"]
  }
}
"#,
    );
    repository.write("src/main.ts", "export const main = 1;\n");
    repository.write(
        "src/fixtures.test.ts",
        "export const fixture = 1;\nexport const other = 2;\n",
    );
    repository.write(
        "e2e/login.ts",
        "export const login = 1;\nexport const user = 2;\nexport const page = 3;\n",
    );
    repository.write("src/proto/user.ts", "export const user = 1;\n");
    repository.write("src/proto/nested/kept.ts", "export const kept = 1;\n");
    repository.write("dist/handwritten.ts", "export const handwritten = 1;\n");
    repository.write("lib/legacy/a/b.js", "export const legacy = 1;\n");
    repository.commit_all();

    let output = repository.codeint(&["check", "src"]);

    assert_success(&output);
    assert_eq!(
        source_set_sizes(&output),
        [
            "production: files: 4 source_lines: 5",
            "test: files: 1 source_lines: 3",
            "generated: files: 1 source_lines: 1",
            "vendored: files: 1 source_lines: 1",
        ]
    );
}

#[test]
fn a_file_that_matches_overrides_of_several_source_sets_goes_to_the_first_of_vendored_generated_test_production()
 {
    let repository = Repository::new();
    repository.write(
        "codeint.json",
        r#"{
  "source_sets": {
    "production": ["src/**"],
    "test": ["src/**"],
    "generated": ["src/api/**"],
    "vendored": ["src/api/external/**"]
  }
}
"#,
    );
    repository.write("src/main.ts", "export const main = 1;\n");
    repository.write("src/api/client.ts", "export const client = 1;\n");
    repository.write("src/api/external/sdk.ts", "export const sdk = 1;\n");
    repository.write("lib/vendor/kept.ts", "export const kept = 1;\n");
    repository.commit_all();

    let output = repository.codeint(&["check"]);

    assert_success(&output);
    assert_eq!(
        source_set_sizes(&output),
        [
            "test: files: 1 source_lines: 1",
            "generated: files: 1 source_lines: 1",
            "vendored: files: 2 source_lines: 2",
        ]
    );
}

const UNKNOWN_KEY_REMEDY: &str =
    "Remove the key, or correct its spelling to one of the allowed keys.";

const WRONG_TYPE_REMEDY: &str = "Change the value to the expected type; the JSON schema that $schema links to describes every key.";

fn assert_codeint_json_is_rejected(codeint_json: &str, message: &str, remedy: &str) {
    let repository = Repository::new();
    repository.write("codeint.json", codeint_json);
    repository.write("src/main.ts", "export const main = 1;\n");
    repository.commit_all();

    let output = repository.codeint(&["check", "src"]);

    assert_operational_error(&output, &format!("codeint: {message}\n{remedy}\n"));
}

#[test]
fn an_unknown_key_in_codeint_json_is_named_with_the_allowed_keys_and_exits_2() {
    assert_codeint_json_is_rejected(
        r#"{ "source_sets": { "generatd": ["dist/**"] } }"#,
        "codeint.json has an unknown key source_sets.generatd; \
         the keys allowed there are production, test, generated, vendored",
        UNKNOWN_KEY_REMEDY,
    );
}

#[test]
fn an_unknown_top_level_key_in_codeint_json_is_named_and_exits_2() {
    assert_codeint_json_is_rejected(
        r#"{ "budget": {} }"#,
        "codeint.json has an unknown key budget; the keys allowed there are $schema, format, source_sets, budgets, new_file_budgets, regression_limits, languages, plugins, plugin_limits, boundaries, dependencies, unresolved_imports, unused_exports, unused_members, export_hygiene, duplication, file_size, function_size, client_server_boundaries, crap, threshold_overrides, entry_points, coverage_reports, mutation_reports, dialects, hazards, policies, framework_profiles, packages, ratchet, suppressions, diff_checks",
        UNKNOWN_KEY_REMEDY,
    );
}

#[test]
fn a_value_of_the_wrong_type_in_codeint_json_names_the_key_and_the_expected_type_and_exits_2() {
    assert_codeint_json_is_rejected(
        r#"{ "source_sets": { "generated": "dist/**" } }"#,
        "codeint.json: source_sets.generated must be an array, not a string",
        WRONG_TYPE_REMEDY,
    );
}

#[test]
fn an_item_of_the_wrong_type_in_codeint_json_names_its_index_and_exits_2() {
    assert_codeint_json_is_rejected(
        r#"{ "source_sets": { "test": ["e2e/**", 42] } }"#,
        "codeint.json: source_sets.test[1] must be a string, not an integer",
        WRONG_TYPE_REMEDY,
    );
}

#[test]
fn an_invalid_glob_in_codeint_json_names_the_key_and_exits_2() {
    assert_codeint_json_is_rejected(
        r#"{ "source_sets": { "vendored": ["lib/[abc"] } }"#,
        "codeint.json: source_sets.vendored[0] is not a valid glob: \
         error parsing glob 'lib/[abc': unclosed character class; missing ']'",
        "Fix the glob: * matches within one folder, ** matches across folders, and {a,b} matches either a or b.",
    );
}

#[test]
fn codeint_json_that_is_not_json_names_the_line_and_column_and_exits_2() {
    assert_codeint_json_is_rejected(
        "{\n  \"source_sets\" {}\n}\n",
        "codeint.json is not valid JSON: Expected colon after the string or word in object property at line 2 column 17",
        "Fix the JSON syntax of codeint.json at that line and column.",
    );
}

#[test]
fn codeint_json_and_codeint_jsonc_accept_comments_and_trailing_commas() {
    let jsonc_body = concat!(
        "// top-level comment\n",
        "{\n",
        "  /* block comment\n",
        "     spanning two lines */\n",
        "  \"source_sets\": {\n",
        "    \"test\": [\n",
        "      \"spec/**\", // trailing comma with inline comment\n",
        "    ],\n",
        "  },\n",
        "}\n",
    );
    for file_name in ["codeint.json", "codeint.jsonc"] {
        let repository = Repository::new();
        repository.write(file_name, jsonc_body);
        repository.write("src/main.ts", "export const main = 1;\n");
        repository.write("spec/helper.ts", "export const helper = 1;\n");
        repository.commit_all();

        let output = repository.codeint(&["check"]);

        assert_success(&output);
        assert_eq!(
            source_set_sizes(&output),
            [
                "production: files: 1 source_lines: 1",
                "test: files: 1 source_lines: 1",
            ]
        );
    }
}

#[test]
fn codeint_jsonc_preserves_syntax_error_line_and_column_and_reports_unterminated_block_comment() {
    let repository = Repository::new();
    repository.write(
        "codeint.jsonc",
        concat!(
            "{\n",
            "  /* line 2\n",
            "     line 3\n",
            "     line 4 */\n",
            "  \"source_sets\" {}\n",
            "}\n",
        ),
    );
    repository.write("src/main.ts", "export const main = 1;\n");
    repository.commit_all();

    let syntax_output = repository.codeint(&["check"]);
    assert_operational_error(
        &syntax_output,
        "codeint: codeint.jsonc is not valid JSON: Expected colon after the string or word in object property at line 5 column 17\n\
         Fix the JSON syntax of codeint.jsonc at that line and column.\n",
    );

    repository.write(
        "codeint.jsonc",
        "{\n  \"source_sets\": {},\n  /* unterminated\n}\n",
    );
    let unterminated_output = repository.codeint(&["check"]);
    assert_operational_error(
        &unterminated_output,
        "codeint: codeint.jsonc is not valid JSON: Unterminated comment block at line 3 column 3\n\
         Fix the JSON syntax of codeint.jsonc at that line and column.\n",
    );
}

#[test]
fn having_both_codeint_json_and_codeint_jsonc_exits_2_with_clear_message() {
    let repository = Repository::new();
    repository.write("codeint.json", "{}\n");
    repository.write("codeint.jsonc", "{}\n");
    repository.write("src/main.ts", "export const main = 1;\n");
    repository.commit_all();

    let output = repository.codeint(&["check"]);

    assert_operational_error(
        &output,
        "codeint: multiple configuration files exist (codeint.json, codeint.jsonc); keep only one\n\
         Keep only one configuration file among codeint.{json,jsonc,toml,yaml,yml} and .codeint/config.{json,jsonc,toml,yaml,yml}, and remove the others.\n",
    );
}

#[test]
fn validation_errors_in_codeint_jsonc_name_codeint_jsonc() {
    let repository = Repository::new();
    repository.write(
        "codeint.jsonc",
        "{\n  // invalid key\n  \"languages\": [{ \"plugin\": \"cobol\", \"include\": [\"src\"], }],\n}\n",
    );
    repository.write("src/main.ts", "export const main = 1;\n");
    repository.commit_all();

    let output = repository.codeint(&["check"]);

    assert_operational_error(
        &output,
        "codeint: codeint.jsonc names an unknown Language plugin cobol at languages[0].plugin; \
         the Language plugins are typescript-javascript, rust, php, dart, python, go, sql, shell, csharp, css, batch, powershell\n\
         Name one of the Language plugins listed, or remove the entry from languages.\n",
    );
}

#[test]
fn boundary_and_plugin_config_errors_in_codeint_jsonc_name_codeint_jsonc_in_remedies() {
    let digest = "0000000000000000000000000000000000000000000000000000000000000000";
    let cases = [
        (
            r#"{ "boundaries": { "zones": { "*": { "patterns": ["src/**"] } } } }"#.to_owned(),
            "Give each boundary zone in codeint.jsonc a non-empty name other than \"*\".",
        ),
        (
            format!(
                r#"{{ "plugins": [{{ "name": " ", "path": "p.wasm", "sha256": "{digest}" }}] }}"#
            ),
            "Set a non-empty value for the plugin field in codeint.jsonc.",
        ),
        (
            format!(r#"{{ "plugins": [{{ "name": "sample", "sha256": "{digest}" }}] }}"#),
            "Set either path (for a local file) or url (for an https:// download) on the plugin entry in codeint.jsonc.",
        ),
        (
            format!(
                r#"{{ "plugins": [{{ "name": "sample", "path": "p.wasm", "url": "https://example.invalid/p.wasm", "sha256": "{digest}" }}] }}"#
            ),
            "Keep either path or url on the plugin entry in codeint.jsonc and remove the other.",
        ),
        (
            format!(
                r#"{{ "plugins": [{{ "name": "sample", "url": "http://example.invalid/p.wasm", "sha256": "{digest}" }}] }}"#
            ),
            "Use an https:// URL for the plugin in codeint.jsonc; plain HTTP and other schemes are refused.",
        ),
    ];

    let repository = Repository::new();
    repository.write("src/main.ts", "export const main = 1;\n");
    repository.commit_all();

    for (config, expected_remedy) in cases {
        repository.write("codeint.jsonc", &config);
        let output = repository.codeint(&["check"]);
        assert_eq!(output.status.code(), Some(2), "{config}");
        let stderr = String::from_utf8_lossy(&output.stderr);
        assert!(
            stderr.contains(expected_remedy),
            "expected {expected_remedy:?} in stderr:\n{stderr}"
        );
        let without_jsonc = stderr.replace("codeint.jsonc", "");
        assert!(
            !without_jsonc.contains("codeint.json"),
            "unexpected codeint.json reference in stderr:\n{stderr}"
        );
    }
}

fn write_files_of_distinct_line_counts(repository: &Repository, paths: &[&str]) {
    for (power, path) in paths.iter().enumerate() {
        let lines: String = (0..1usize << power)
            .map(|line| format!("export const value{line} = {line};\n"))
            .collect();
        repository.write(path, &lines);
    }
}

fn check_with_languages(languages: &str, paths: &[&str]) -> Output {
    let repository = Repository::new();
    repository.write(
        "codeint.json",
        &format!(r#"{{ "languages": {languages} }}"#),
    );
    write_files_of_distinct_line_counts(&repository, paths);
    repository.commit_all();
    repository.codeint(&["check"])
}

#[test]
fn a_languages_entry_measures_only_the_folders_it_includes() {
    let output = check_with_languages(
        r#"[{ "plugin": "typescript-javascript", "include": ["packages/web", "scripts/*.ts"] }]"#,
        &[
            "packages/web/src/main.ts",
            "packages/web/index.js",
            "packages/api/main.ts",
            "scripts/build.ts",
            "scripts/nested/deploy.ts",
            "main.ts",
        ],
    );

    assert_success(&output);
    assert_eq!(
        source_set_sizes(&output),
        ["production: files: 3 source_lines: 11"]
    );
}

#[test]
fn an_exclude_glob_leaves_out_a_folder_inside_an_included_one() {
    let output = check_with_languages(
        r#"[{
            "plugin": "typescript-javascript",
            "include": ["packages/**"],
            "exclude": ["packages/web/legacy", "**/*.js"]
        }]"#,
        &[
            "packages/web/main.ts",
            "packages/web/legacy/old.ts",
            "packages/web/legacy/deep/older.ts",
            "packages/api/main.ts",
            "packages/api/bundle.js",
        ],
    );

    assert_success(&output);
    assert_eq!(
        source_set_sizes(&output),
        ["production: files: 2 source_lines: 9"]
    );
}

#[test]
fn two_entries_for_one_language_plugin_both_apply() {
    let output = check_with_languages(
        r#"[
            { "plugin": "typescript-javascript", "include": ["web"] },
            { "plugin": "typescript-javascript", "include": ["api"], "exclude": ["api/generated"] }
        ]"#,
        &[
            "web/main.ts",
            "api/main.ts",
            "api/generated/client.ts",
            "tools/lint.ts",
        ],
    );

    assert_success(&output);
    assert_eq!(
        source_set_sizes(&output),
        ["production: files: 2 source_lines: 3"]
    );
}

#[test]
fn without_the_languages_setting_every_language_plugin_measures_the_whole_repository() {
    let output = check_with_languages("null", &["web/main.ts", "api/main.ts", "tools/lint.js"]);

    assert_success(&output);
    assert_eq!(
        source_set_sizes(&output),
        ["production: files: 3 source_lines: 7"]
    );
}

#[test]
fn an_empty_languages_setting_measures_nothing() {
    let output = check_with_languages("[]", &["web/main.ts"]);

    assert_success(&output);
    assert_eq!(source_set_sizes(&output), Vec::<String>::new());
}

#[test]
fn a_languages_entry_that_names_an_unknown_language_plugin_names_it_and_exits_2() {
    assert_codeint_json_is_rejected(
        r#"{ "languages": [
            { "plugin": "typescript-javascript", "include": ["web"] },
            { "plugin": "cobol", "include": ["scripts"] }
        ] }"#,
        "codeint.json names an unknown Language plugin cobol at languages[1].plugin; \
         the Language plugins are typescript-javascript, rust, php, dart, python, go, sql, shell, csharp, css, batch, powershell",
        "Name one of the Language plugins listed, or remove the entry from languages.",
    );
}

#[test]
fn a_languages_entry_without_include_names_the_missing_key_and_exits_2() {
    assert_codeint_json_is_rejected(
        r#"{ "languages": [{ "plugin": "typescript-javascript" }] }"#,
        "codeint.json: languages[0] needs the key include",
        "Add the key; the JSON schema that $schema links to describes every key.",
    );
}

#[test]
fn a_codeint_json_with_a_newer_schema_version_exits_2() {
    assert_codeint_json_is_rejected(
        r#"{ "$schema": "https://raw.githubusercontent.com/avidianity/codeint/v99.0.0/schema/codeint.schema.json", "future_key": true }"#,
        &format!(
            "codeint.json targets codeint v99.0.0 via $schema, which is newer than this binary (v{})",
            env!("CARGO_PKG_VERSION")
        ),
        "Run codeint update (or upgrade the codeint npm package) to match or exceed the $schema version, or lower the $schema tag in codeint.json.",
    );
}

#[test]
fn an_invalid_exclude_glob_names_its_key_and_exits_2() {
    assert_codeint_json_is_rejected(
        r#"{ "languages": [{ "plugin": "typescript-javascript", "include": ["**"], "exclude": ["web/[abc"] }] }"#,
        "codeint.json: languages[0].exclude[0] is not a valid glob: \
         error parsing glob 'web/[abc': unclosed character class; missing ']'",
        "Fix the glob: * matches within one folder, ** matches across folders, and {a,b} matches either a or b.",
    );
}

#[test]
fn a_latin_1_file_is_skipped_and_listed_with_the_reason() {
    let repository = Repository::new();
    repository.write("src/main.ts", "export const main = 1;\n");
    repository.write_bytes("src/latin1.ts", b"export const name = 'caf\xe9';\n");
    repository.commit_all();

    let output = repository.codeint(&["check"]);

    assert_success(&output);
    assert_eq!(
        stdout(&output),
        report_without_findings(1, 1)
            + "skipped[1]{path,reason}:\n  \
             src/latin1.ts,\"not valid UTF-8: invalid utf-8 sequence of 1 bytes from index 24\"\n"
    );
}

const PRICE_LABEL: &str = concat!(
    "/**\n",
    " * Formats a price for the receipt.\n",
    " */\n",
    "export function priceLabel(items: { price: number; discount: number; quantity: number }[], currency: string): string {\n",
    "  let sum = 0;\n",
    "  for (const item of items.filter(Boolean)) {\n",
    "    sum += (item.price - item.discount) * item.quantity;\n",
    "  }\n",
    "  return `total:\n",
    "${Math.round(sum * 100) / 100} ${currency}\n",
    "end`;\n",
    "}\n",
);

const SIGN_WITH_ELSE_AFTER_RETURN: &str = concat!(
    "import { label } from './label';\n",
    "export function sign(value: number): string {\n",
    "  if (value < 0) {\n",
    "    return label('negative \\\n",
    "minus');\n",
    "  } else {\n",
    "    return label('positive');\n",
    "  }\n",
    "}\n",
);

const LABEL_IN_A_CYCLE: &str = concat!(
    "import { sign } from './sign';\n",
    "export const label = (text: string) => text + sign.name;\n",
);

fn with_crlf(text: &str) -> String {
    text.replace('\n', "\r\n")
}

fn write_every_metric_fixture(repository: &Repository, line_ending: fn(&str) -> String) {
    repository.write("src/cart.ts", &line_ending(PRICE_LABEL));
    repository.write(
        "src/invoice.ts",
        &line_ending(&format!("const currency = 'EUR';\n{PRICE_LABEL}")),
    );
    repository.write(
        "src/eleven.ts",
        &line_ending(&function_with_if_statements("eleven", 11)),
    );
    repository.write("src/sign.ts", &line_ending(SIGN_WITH_ELSE_AFTER_RETURN));
    repository.write("src/label.ts", &line_ending(LABEL_IN_A_CYCLE));
    repository.write(
        "src/broken.ts",
        &line_ending("export const ok = 1;\nexport const = ;\n"),
    );
    repository.commit_all();
}

#[test]
fn the_same_files_with_crlf_and_with_lf_line_endings_give_the_same_report() {
    let lf = Repository::new();
    write_every_metric_fixture(&lf, str::to_owned);
    let crlf = Repository::new();
    write_every_metric_fixture(&crlf, with_crlf);

    let expected = lf.codeint(&["check"]);
    let output = crlf.codeint(&["check"]);

    assert_success(&expected);
    assert_success(&output);
    for (metric, numerator) in [
        ("erosion", "eroded_function_mass: 0\n"),
        ("duplication", "clone_lines: 0\n"),
        ("verbosity", "verbose_lines: 0\n"),
        ("import_cycles", "modules_in_import_cycles: 0\n"),
    ] {
        assert!(
            !production_section(&expected, metric).contains(numerator),
            "the fixture has a {metric} Finding"
        );
    }
    assert!(
        stdout(&expected)
            .contains("src/broken.ts,\"cannot parse: Unexpected token at line 2, column 14\""),
        "the fixture has a parse failure"
    );
    assert_eq!(stdout(&output), stdout(&expected));
}

#[test]
fn a_copy_with_crlf_line_endings_and_a_copy_with_lf_line_endings_form_one_clone_group() {
    let lf = Repository::new();
    lf.write("src/cart.ts", PRICE_LABEL);
    lf.write("src/invoice.ts", PRICE_LABEL);
    lf.commit_all();
    let mixed = Repository::new();
    mixed.write("src/cart.ts", PRICE_LABEL);
    mixed.write("src/invoice.ts", &with_crlf(PRICE_LABEL));
    mixed.commit_all();

    let expected = lf.codeint(&["check"]);
    let output = mixed.codeint(&["check"]);

    assert_success(&expected);
    assert_success(&output);
    assert_ne!(production_section(&expected, "duplication"), NO_DUPLICATION);
    assert_eq!(stdout(&output), stdout(&expected));
}

#[cfg(unix)]
#[test]
fn symbolic_links_to_a_measured_file_to_a_folder_and_outside_the_repository_add_nothing() {
    let outside = tempfile::tempdir().expect("create a temporary folder");
    fs::write(outside.path().join("outside.ts"), CART_TOTAL).expect("write the file");
    let plain = Repository::new();
    plain.write("src/cart.ts", CART_TOTAL);
    plain.commit_all();
    let linked = Repository::new();
    linked.write("src/cart.ts", CART_TOTAL);
    let link = |target: &Path, relative: &str| {
        std::os::unix::fs::symlink(target, linked.path().join(relative))
            .expect("create the symbolic link");
    };
    link(Path::new("cart.ts"), "src/alias.ts");
    link(Path::new("src"), "mirror");
    link(&outside.path().join("outside.ts"), "src/outside.ts");
    linked.commit_all();

    let expected = plain.codeint(&["check", "--format", "json"]);
    let output = linked.codeint(&["check", "--format", "json"]);

    assert_success(&expected);
    assert_success(&output);
    let expected_json: serde_json::Value =
        serde_json::from_slice(&expected.stdout).expect("expected check JSON");
    let mut output_json: serde_json::Value =
        serde_json::from_slice(&output.stdout).expect("linked check JSON");
    let diagnostics = output_json
        .as_object_mut()
        .expect("report object")
        .remove("file_diagnostics")
        .expect("escaping symlink diagnostic");
    assert_eq!(
        diagnostics,
        serde_json::json!([{
            "path": "src/outside.ts",
            "line": 1,
            "kind": "symlink-escaped",
            "message": "symbolic link escapes the repository and was not followed",
        }])
    );
    assert_eq!(output_json, expected_json);
}

fn repository_with_a_submodule() -> (Repository, Repository) {
    let library = Repository::new();
    library.write("src/library.ts", CART_TOTAL);
    library.commit_all();
    let repository = Repository::new();
    repository.write("src/main.ts", "export const main = 1;\n");
    repository.git(&[
        "-c",
        "protocol.file.allow=always",
        "submodule",
        "add",
        "--quiet",
        library
            .path()
            .to_str()
            .expect("the temporary path is UTF-8"),
        "modules/library",
    ]);
    repository.commit_all();
    (repository, library)
}

fn report_with_one_submodule() -> String {
    report_without_findings(1, 1) + "submodules[1]: modules/library\n"
}

#[test]
fn a_git_submodule_is_listed_and_adds_nothing() {
    let (repository, _library) = repository_with_a_submodule();

    let output = repository.codeint(&["check"]);

    assert_success(&output);
    assert_eq!(stdout(&output), report_with_one_submodule());
}

#[test]
fn a_git_submodule_that_is_not_checked_out_is_listed_and_adds_nothing() {
    let (repository, _library) = repository_with_a_submodule();
    repository.git(&[
        "submodule",
        "deinit",
        "--quiet",
        "--force",
        "modules/library",
    ]);

    let output = repository.codeint(&["check"]);

    assert_success(&output);
    assert_eq!(stdout(&output), report_with_one_submodule());
}

fn repository_with_a_finding_a_skipped_file_and_a_declaration_file() -> Repository {
    let repository = Repository::new();
    repository.write("src/sign.ts", SIGN_WITH_AN_ELSE_AFTER_RETURN);
    repository.write("src/broken.ts", "export const = ;\n");
    repository.write("src/types.d.ts", "export type Sign = string;\n");
    repository.commit_all();
    repository
}

#[test]
fn format_json_prints_the_report_as_json_with_the_documented_shape() {
    let repository = repository_with_a_finding_a_skipped_file_and_a_declaration_file();

    let output = repository.codeint(&["check", "--format", "json"]);

    assert_success(&output);
    assert_eq!(
        stdout(&output),
        r#"{
  "files": 1,
  "source_lines": 7,
  "source_sets": {
    "production": {
      "files": 1,
      "source_lines": 7,
      "erosion": {
        "ratio": 0.0,
        "metric_version": 4,
        "reference_range": {
          "low": 0.187,
          "high": 0.671,
          "source": "codeint stratified panel of 100 TypeScript and JavaScript repositories, ADR 0035, eval/panels.json, 2026-12-16, commit fa0fa001c651"
        },
        "eroded_function_mass": 0.0,
        "total_function_mass": 5.2915,
        "findings": []
      },
      "cognitive_complexity": {
        "ratio": 0.0,
        "metric_version": 4,
        "reference_range": {
          "low": 0.121,
          "high": 0.532,
          "source": "codeint stratified panel of 100 TypeScript and JavaScript repositories, ADR 0035, eval/panels.json, 2026-12-16, commit fa0fa001c651"
        },
        "complex_cognitive_complexity": 0,
        "total_cognitive_complexity": 2,
        "findings": []
      },
      "duplication": {
        "ratio": 0.0,
        "metric_version": 4,
        "reference_range": {
          "low": 0.02,
          "high": 0.329,
          "source": "codeint stratified panel of 100 TypeScript and JavaScript repositories, ADR 0035, eval/panels.json, 2026-12-16, commit fa0fa001c651"
        },
        "clone_lines": 0,
        "clone_groups": []
      },
      "verbosity": {
        "ratio": 0.1429,
        "metric_version": 5,
        "reference_range": {
          "low": 0.0,
          "high": 0.002,
          "source": "codeint stratified panel of 100 TypeScript and JavaScript repositories, ADR 0035, eval/panels.json, 2026-12-16, commit fa0fa001c651"
        },
        "verbose_lines": 1,
        "flagged_lines": 1,
        "findings": [
          {
            "id": "2a57800b29941394",
            "path": "src/sign.ts",
            "line": 4,
            "rule": "else-after-return",
            "actions": [
              "collapse-verbose-line",
              "delete-redundant-code",
              "suppress-line"
            ],
            "auto_fixable": false
          }
        ]
      },
      "import_cycles": {
        "ratio": 0.0,
        "metric_version": 5,
        "reference_range": {
          "low": 0.0,
          "high": 0.182,
          "source": "codeint stratified panel of 100 TypeScript and JavaScript repositories, ADR 0035, eval/panels.json, 2026-12-16, commit fa0fa001c651"
        },
        "modules_in_import_cycles": 0,
        "modules": 1,
        "findings": [],
        "unresolved_imports": {
          "count": 0,
          "imports": []
        }
      },
      "unresolved_imports": {
        "ratio": 0.0,
        "metric_version": 1,
        "unresolved_imports": 0,
        "runtime_imports": 0,
        "findings": []
      },
      "hazards": {
        "ratio": 0.0,
        "metric_version": 4,
        "hazard_lines": 0,
        "source_lines": 7,
        "findings": []
      }
    }
  },
  "test_gap_note": "Test gap is not measured because no Coverage report was named.",
  "mutation_gap_note": "Mutation gap is not measured because no Mutation report was named.",
  "crap_note": "CRAP is not measured because no Coverage report was named.",
  "skipped": [
    {
      "path": "src/broken.ts",
      "reason": "cannot parse: Unexpected token at line 1, column 14"
    }
  ],
  "declaration_only": [
    "src/types.d.ts"
  ]
}
"#
    );
    let parsed: serde_json::Value = serde_json::from_str(&stdout(&output)).expect("valid JSON");
    let verbosity_finding = &parsed["source_sets"]["production"]["verbosity"]["findings"][0];
    assert_eq!(verbosity_finding["rule"], "else-after-return");
    assert_eq!(
        verbosity_finding["actions"],
        serde_json::json!([
            "collapse-verbose-line",
            "delete-redundant-code",
            "suppress-line"
        ])
    );
    assert_eq!(verbosity_finding["auto_fixable"], false);
    assert!(parsed.get("next_steps").is_none());
}

fn with_every_number_as_f64(value: serde_json::Value) -> serde_json::Value {
    match value {
        serde_json::Value::Number(number) => {
            serde_json::Value::from(number.as_f64().expect("every report number fits in an f64"))
        }
        serde_json::Value::Array(items) => {
            items.into_iter().map(with_every_number_as_f64).collect()
        }
        serde_json::Value::Object(fields) => fields
            .into_iter()
            .map(|(key, field)| (key, with_every_number_as_f64(field)))
            .collect(),
        other => other,
    }
}

#[test]
fn format_json_carries_every_field_and_value_of_the_toon_report() {
    let repository = repository_with_every_optional_part_of_the_report();

    let toon = repository.codeint(&["check"]);
    let json = repository.codeint(&["check", "--format", "json"]);

    assert_success(&toon);
    assert_success(&json);
    let from_toon: serde_json::Value =
        toon_format::decode_default(&stdout(&toon)).expect("the TOON report decodes");
    let from_json: serde_json::Value =
        serde_json::from_str(&stdout(&json)).expect("the JSON report parses");
    let production = &from_json["source_sets"]["production"];
    assert!(
        production["erosion"]["findings_left_out"].is_number()
            && production["duplication"]["clone_groups"][0].is_object()
            && production["import_cycles"]["findings"][0].is_object()
            && from_json["source_sets"]["test"].is_object()
            && from_json["skipped"][0].is_object()
            && from_json["declaration_only"][0].is_string(),
        "the fixture covers every optional part of the report: {from_json}"
    );
    assert_eq!(
        with_every_number_as_f64(from_json),
        with_every_number_as_f64(from_toon)
    );
}

fn repository_with_every_optional_part_of_the_report() -> Repository {
    let repository = repository_with_a_finding_a_skipped_file_and_a_declaration_file();
    write_eroded_functions_with_more_if_statements_in_later_files(&repository, 21);
    repository.write(
        "src/a.ts",
        "import { b } from './b';\nexport const a = b;\n",
    );
    repository.write(
        "src/b.ts",
        "import { a } from './a';\nexport const b = a;\n",
    );
    repository.write("src/cart.ts", CART_TOTAL);
    repository.write("src/order.ts", ORDER_TOTAL_RENAMED);
    repository.write(
        "src/sign.test.ts",
        "import { sign } from './sign';\nsign(1);\n",
    );
    repository.commit_all();
    repository
}

#[test]
fn format_markdown_prints_each_metric_then_the_findings_then_the_files_not_measured() {
    let repository = repository_with_a_finding_a_skipped_file_and_a_declaration_file();

    let output = repository.codeint(&["check", "--format", "markdown"]);

    assert_success(&output);
    assert_eq!(
        stdout(&output),
        include_str!("../snapshots/markdown-report.md")
    );
}

#[test]
fn format_markdown_lists_every_optional_part_of_the_report_and_escapes_markdown_in_paths_and_text()
{
    let repository = repository_with_every_optional_part_of_the_report();
    repository.write(
        "src/pipe.ts",
        "import { x } from './a|b`c';\nexport const y = x;\n",
    );
    repository.commit_all();

    let output = repository.codeint(&["check", "--format", "markdown"]);

    assert_success(&output);
    assert_eq!(
        stdout(&output),
        include_str!("../snapshots/markdown-report-every-part.md")
    );
}

#[test]
fn format_markdown_lists_a_git_submodule_under_files_not_measured() {
    let (repository, _library) = repository_with_a_submodule();

    let output = repository.codeint(&["check", "--format", "markdown"]);

    assert_success(&output);
    assert!(
        stdout(&output)
            .ends_with("\n\n## Files not measured\n\n- `modules/library`: Git submodule\n"),
        "unexpected report: {}",
        stdout(&output)
    );
}

fn repository_with_a_nested_path_in_every_report_section() -> Repository {
    let repository = Repository::new();
    repository.write(
        "codeint.json",
        r#"{ "source_sets": { "test": ["packages/app/checks/**"] } }"#,
    );
    repository.write(
        "packages/app/src/deep/eroded.ts",
        &function_with_if_statements("route", 11),
    );
    repository.write("packages/app/src/cart.ts", CART_TOTAL);
    repository.write("packages/lib/src/invoice.ts", CART_TOTAL);
    repository.write(
        "packages/app/src/ring/a.ts",
        "import { b } from '../../../lib/src/ring/b';\nexport const a = () => b();\n",
    );
    repository.write(
        "packages/lib/src/ring/b.ts",
        "import { a } from '../../../app/src/ring/a';\nexport const b = () => a();\n",
    );
    repository.write("packages/app/checks/smoke.ts", "export const smoke = 1;\n");
    repository.write(
        "packages/lib/src/broken.ts",
        "export const ok = 1;\nexport const = ;\n",
    );
    repository.write(
        "packages/lib/types/index.d.ts",
        "declare const version: string;\n",
    );
    repository.commit_all();
    repository
}

#[test]
fn repository_root_check_from_a_nested_subfolder_prints_the_same_report_as_from_the_root() {
    let repository = repository_with_a_nested_path_in_every_report_section();

    for format in ["toon", "json"] {
        let arguments = ["check", "--all", "--format", format];
        let from_root = repository.codeint(&arguments);
        let from_subfolder =
            run_codeint(&repository.path().join("packages/lib/src/ring"), &arguments);

        assert_success(&from_root);
        assert_success(&from_subfolder);
        assert_eq!(stdout(&from_subfolder), stdout(&from_root), "{format}");
    }
}

fn json_strings_naming_a_file(value: &serde_json::Value, strings: &mut Vec<String>) {
    match value {
        serde_json::Value::String(text) if text.ends_with(".ts") => strings.push(text.clone()),
        serde_json::Value::Array(items) => items
            .iter()
            .for_each(|item| json_strings_naming_a_file(item, strings)),
        serde_json::Value::Object(fields) => fields
            .values()
            .for_each(|field| json_strings_naming_a_file(field, strings)),
        _ => {}
    }
}

#[test]
fn repository_root_relative_paths_with_forward_slashes_appear_in_the_toon_and_json_reports() {
    let repository = repository_with_a_nested_path_in_every_report_section();
    let subfolder = repository.path().join("packages/app");

    let output = run_codeint(&subfolder, &["check"]);
    let json = run_codeint(&subfolder, &["check", "--format", "json"]);

    assert_success(&output);
    assert_success(&json);
    let report = stdout(&output);
    assert!(!report.contains('\\'), "unexpected backslash: {report}");
    let path_lines: Vec<String> = report
        .lines()
        .filter(|line| line.contains(".ts"))
        .map(|line| with_finding_id_shown_as_a_placeholder(line.trim()))
        .collect();
    assert_eq!(
        path_lines,
        [
            "path: packages/app/src/deep/eroded.ts",
            "packages/app/src/cart.ts,1,9",
            "packages/lib/src/invoice.ts,1,9",
            "modules[2]: packages/app/src/ring/a.ts,packages/lib/src/ring/b.ts",
            "packages/lib/src/broken.ts,\"cannot parse: Unexpected token at line 2, column 14\"",
            "declaration_only[1]: packages/lib/types/index.d.ts",
            "next_steps[1]: codeint trace packages/app/src/ring/a.ts packages/lib/src/ring/b.ts",
        ]
    );
    let json_report: serde_json::Value =
        serde_json::from_str(&stdout(&json)).expect("the JSON report parses");
    let mut json_paths = Vec::new();
    json_strings_naming_a_file(&json_report, &mut json_paths);
    json_paths.sort();
    assert_eq!(
        json_paths,
        [
            "codeint trace packages/app/src/ring/a.ts packages/lib/src/ring/b.ts",
            "packages/app/src/cart.ts",
            "packages/app/src/deep/eroded.ts",
            "packages/app/src/ring/a.ts",
            "packages/lib/src/broken.ts",
            "packages/lib/src/invoice.ts",
            "packages/lib/src/ring/b.ts",
            "packages/lib/types/index.d.ts",
        ]
    );
}

fn write_two_package_workspace(repository: &Repository, root_manifest: &str) {
    repository.write("package.json", root_manifest);
    repository.write("packages/eroded/package.json", "{\"name\": \"eroded\"}\n");
    repository.write(
        "packages/eroded/src/branches.ts",
        &function_with_if_statements("branches", 11),
    );
    repository.write("packages/small/package.json", "{\"name\": \"small\"}\n");
    repository.write(
        "packages/small/src/sum.ts",
        &function_with_if_statements("sum", 3),
    );
    repository.write("scripts/build.ts", "export const build = 1;\n");
    repository.write(
        "docs/package.json",
        "{\"name\": \"not-a-workspace-package\"}\n",
    );
}

const TWO_PACKAGE_EROSION: &str = concat!(
    "erosion:\n",
    "  ratio: 0.8209\n",
    "  metric_version: 4\n",
    "  reference_range:\n",
    "    low: 0.187\n",
    "    high: 0.671\n",
    "    source: \"codeint stratified panel of 100 TypeScript and JavaScript repositories, ADR 0035, eval/panels.json, 2026-12-16, commit fa0fa001c651\"\n",
    "  eroded_function_mass: 44.8999\n",
    "  total_function_mass: 54.6978\n",
    "  findings[1]:\n",
    "    - id: <id>\n",
    "      path: packages/eroded/src/branches.ts\n",
    "      line: 1\n",
    "      end_line: 14\n",
    "      name: branches\n",
    "      cyclomatic_complexity: 12\n",
    "      cognitive_complexity: 11\n",
    "      source_lines: 14\n",
    "      function_mass: 44.8999\n",
    "      actions[2]: extract-function,simplify-branching\n",
    "      auto_fixable: false\n",
);

const TWO_PACKAGE_ROWS: &str = concat!(
    "  .,1,1,0,0,0,0,0,0,0,0,0,0,0,0,0,0,1\n",
    "  packages/eroded,1,14,1,44.8999,44.8999,0,0,11,0,0,0,0,0,0,0,0,14\n",
    "  packages/small,1,6,0,0,9.798,0,0,3,0,0,0,0,0,0,0,0,6\n",
);

fn assert_two_package_report(output: &Output) {
    assert_success(output);
    assert_eq!(summary(output), "files: 3\nsource_lines: 21\n");
    assert_eq!(
        source_set_sizes(output),
        ["production: files: 3 source_lines: 21"]
    );
    assert_eq!(production_section(output, "erosion"), TWO_PACKAGE_EROSION);
    assert_eq!(
        packages_table(output, "production"),
        PACKAGES_HEADER.to_owned() + TWO_PACKAGE_ROWS
    );
}

#[test]
fn workspace_packages_of_the_array_form_each_report_erosion_and_the_total_sums_their_numerators() {
    let repository = Repository::new();
    write_two_package_workspace(&repository, "{\"workspaces\": [\"packages/*\"]}\n");
    repository.commit_all();

    let output = repository.codeint(&["check"]);

    assert_two_package_report(&output);
}

#[test]
fn workspace_packages_of_the_object_form_with_packages_are_reported_like_the_array_form() {
    let repository = Repository::new();
    write_two_package_workspace(
        &repository,
        "{\"workspaces\": {\"packages\": [\"packages/*\"], \"nohoist\": [\"**/react\"]}}\n",
    );
    repository.commit_all();

    let output = repository.codeint(&["check"]);

    assert_two_package_report(&output);
}

fn assert_skipped_manifest_leaves_files_in_the_root_package(
    repository: &Repository,
    expected_warning: &str,
) {
    let output = repository.codeint(&["check"]);
    assert_success(&output);
    let text = stdout(&output);
    assert!(text.contains(expected_warning), "{text}");
    let output = repository.codeint(&["check", "--format", "json"]);
    assert_success(&output);
    let report: serde_json::Value = serde_json::from_slice(&output.stdout).expect("parse json");
    assert_eq!(report["files"], 1, "{report}");
    assert!(
        report.get("packages").is_none(),
        "files under the skipped manifest must stay in the root package: {report}"
    );
}

#[test]
fn a_workspaces_field_of_the_wrong_shape_is_skipped_with_a_warning() {
    let repository = Repository::new();
    repository.write("package.json", "{\"workspaces\": \"packages/*\"}\n");
    repository.write("packages/app/package.json", "{}\n");
    repository.write("packages/app/index.ts", "export const app = 1;\n");
    repository.commit_all();

    assert_skipped_manifest_leaves_files_in_the_root_package(
        &repository,
        concat!(
            "Skipped the invalid typescript-javascript manifest package.json: ",
            "the workspaces field must be an array of folder patterns, ",
            "or an object whose packages field is one. ",
            "Files under it count toward the surrounding Workspace package."
        ),
    );
}

#[test]
fn pnpm_workspace_packages_each_report_erosion_and_a_negated_pattern_excludes_a_package() {
    let repository = Repository::new();
    write_two_package_workspace(&repository, "{\"name\": \"shop\"}\n");
    repository.write(
        "pnpm-workspace.yaml",
        concat!(
            "# The packages of the shop.\n",
            "packages:\n",
            "  - packages/*\n",
            "  - \"!packages/legacy\"\n",
            "catalog:\n",
            "  react: ^19.0.0\n",
        ),
    );
    repository.write("packages/legacy/package.json", "{\"name\": \"legacy\"}\n");
    repository.commit_all();

    let output = repository.codeint(&["check"]);

    assert_two_package_report(&output);
}

#[test]
fn a_pnpm_workspace_yaml_that_is_not_yaml_is_skipped_with_a_warning() {
    let repository = Repository::new();
    repository.write("package.json", "{\"name\": \"shop\"}\n");
    repository.write("pnpm-workspace.yaml", "packages: [packages/*\n");
    repository.write("packages/app/package.json", "{}\n");
    repository.write("packages/app/index.ts", "export const app = 1;\n");
    repository.commit_all();

    assert_skipped_manifest_leaves_files_in_the_root_package(
        &repository,
        concat!(
            "Skipped the invalid typescript-javascript manifest pnpm-workspace.yaml: ",
            "is not valid YAML: unclosed bracket '[' at line 1, column 11. ",
            "Files under it count toward the surrounding Workspace package."
        ),
    );
}

const PACKAGES_HEADER: &str = concat!(
    "packages[3]{path,files,source_lines,",
    "erosion{ratio,eroded_function_mass,total_function_mass},",
    "cognitive_complexity{ratio,complex_cognitive_complexity,total_cognitive_complexity},",
    "duplication{ratio,clone_lines},verbosity{ratio,verbose_lines},",
    "import_cycles{ratio,modules_in_import_cycles},",
    "hazards{ratio,hazard_lines,source_lines}}:\n",
);

fn packages_table(output: &Output, source_set: &str) -> String {
    let source_set_heading = format!("  {source_set}:");
    stdout(output)
        .lines()
        .skip_while(|line| *line != source_set_heading)
        .skip_while(|line| !line.starts_with("    packages["))
        .enumerate()
        .take_while(|(index, line)| *index == 0 || indent(line) > METRIC_INDENT)
        .map(|(_, line)| format!("{}\n", &line[METRIC_INDENT..]))
        .collect()
}

struct PackageToonRow<'a> {
    path: &'a str,
    files: u64,
    source_lines: u64,
    erosion: (&'a str, &'a str, &'a str),
    cognitive: (&'a str, u64, u64),
    duplication: (&'a str, u64),
    verbosity: (&'a str, u64),
    cycles: (&'a str, u64),
    hazards_lines: Option<u64>,
}

fn package_toon_entry(row: PackageToonRow<'_>) -> String {
    let mut entry = format!(
        "  - path: {}\n    files: {}\n    source_lines: {}\n    erosion:\n      ratio: {}\n      eroded_function_mass: {}\n      total_function_mass: {}\n    cognitive_complexity:\n      ratio: {}\n      complex_cognitive_complexity: {}\n      total_cognitive_complexity: {}\n    duplication:\n      ratio: {}\n      clone_lines: {}\n    verbosity:\n      ratio: {}\n      verbose_lines: {}\n    import_cycles:\n      ratio: {}\n      modules_in_import_cycles: {}\n",
        row.path,
        row.files,
        row.source_lines,
        row.erosion.0,
        row.erosion.1,
        row.erosion.2,
        row.cognitive.0,
        row.cognitive.1,
        row.cognitive.2,
        row.duplication.0,
        row.duplication.1,
        row.verbosity.0,
        row.verbosity.1,
        row.cycles.0,
        row.cycles.1,
    );
    if let Some(lines) = row.hazards_lines {
        entry.push_str(&format!(
            "    hazards:\n      ratio: 0\n      hazard_lines: 0\n      source_lines: {lines}\n"
        ));
    }
    entry
}

fn zero_package_entry(
    path: &str,
    files: u64,
    source_lines: u64,
    hazards_lines: Option<u64>,
) -> String {
    package_toon_entry(PackageToonRow {
        path,
        files,
        source_lines,
        erosion: ("0", "0", "0"),
        cognitive: ("0", 0, 0),
        duplication: ("0", 0),
        verbosity: ("0", 0),
        cycles: ("0", 0),
        hazards_lines,
    })
}

fn empty_root_package_entry() -> String {
    zero_package_entry(".", 0, 0, None)
}

fn assert_zero_packages_table(
    output: &Output,
    source_set: &str,
    entries: &[(&str, u64, u64, Option<u64>)],
) {
    let mut expected = format!("packages[{}]:\n", entries.len() + 1);
    expected.push_str(&empty_root_package_entry());
    for &(path, files, lines, hazards) in entries {
        expected.push_str(&zero_package_entry(path, files, lines, hazards));
    }
    assert_eq!(packages_table(output, source_set), expected);
}

#[test]
fn each_workspace_package_reports_its_own_clone_lines_and_verbose_lines() {
    let repository = Repository::new();
    repository.write("package.json", "{\"workspaces\": [\"packages/*\"]}\n");
    repository.write("packages/cart/package.json", "{}\n");
    repository.write("packages/cart/src/total.ts", CART_TOTAL);
    repository.write("packages/invoice/package.json", "{}\n");
    repository.write(
        "packages/invoice/src/total.ts",
        &format!("const currency = 'EUR';\n{CART_TOTAL}export const label = currency;\n"),
    );
    repository.write(
        "packages/invoice/src/sign.ts",
        concat!(
            "export function sign(value: number): string {\n",
            "  if (value < 0) {\n",
            "    return 'negative';\n",
            "  } else {\n",
            "    return 'positive';\n",
            "  }\n",
            "}\n",
        ),
    );
    repository.commit_all();

    let output = repository.codeint(&["check"]);

    assert_success(&output);
    assert_eq!(summary(&output), "files: 3\nsource_lines: 27\n");
    assert_eq!(
        packages_table(&output, "production"),
        "packages[3]:\n".to_owned()
            + &empty_root_package_entry()
            + &package_toon_entry(PackageToonRow {
                path: "packages/cart",
                files: 1,
                source_lines: 9,
                erosion: ("0", "0", "9"),
                cognitive: ("0", 0, 3),
                duplication: ("1", 9),
                verbosity: ("0", 0),
                cycles: ("0", 0),
                hazards_lines: Some(9),
            })
            + &package_toon_entry(PackageToonRow {
                path: "packages/invoice",
                files: 2,
                source_lines: 18,
                erosion: ("0", "0", "14.2915"),
                cognitive: ("0", 0, 5),
                duplication: ("0.5", 9),
                verbosity: ("0.0556", 1),
                cycles: ("0", 0),
                hazards_lines: Some(18),
            })
    );
    assert!(production_section(&output, "duplication").contains("  clone_lines: 18\n"));
    assert!(production_section(&output, "verbosity").contains("  verbose_lines: 1\n"));
}

#[test]
fn each_source_set_splits_into_every_workspace_package() {
    let repository = Repository::new();
    repository.write("package.json", "{\"workspaces\": [\"packages/*\"]}\n");
    repository.write("packages/app/package.json", "{}\n");
    repository.write("packages/app/src/main.ts", "export const main = 1;\n");
    repository.write(
        "packages/app/src/main.test.ts",
        "export const checked = 1;\nexport const twice = 2;\n",
    );
    repository.write("packages/lib/package.json", "{}\n");
    repository.write("packages/lib/src/lib.ts", "export const lib = 1;\n");
    repository.commit_all();

    let output = repository.codeint(&["check"]);

    assert_success(&output);
    assert_zero_packages_table(
        &output,
        "production",
        &[
            ("packages/app", 1, 1, Some(1)),
            ("packages/lib", 1, 1, Some(1)),
        ],
    );
    assert_zero_packages_table(
        &output,
        "test",
        &[
            ("packages/app", 1, 2, Some(2)),
            ("packages/lib", 0, 0, None),
        ],
    );
}

#[test]
fn an_import_cycle_across_two_workspace_packages_counts_each_module_in_its_own_package() {
    let repository = Repository::new();
    repository.write("package.json", "{\"workspaces\": [\"packages/*\"]}\n");
    repository.write("packages/orders/package.json", "{}\n");
    repository.write(
        "packages/orders/src/order.ts",
        "import { bill } from '../../billing/src/bill';\nexport const order = () => bill();\n",
    );
    repository.write("packages/billing/package.json", "{}\n");
    repository.write(
        "packages/billing/src/bill.ts",
        "import { order } from '../../orders/src/order';\nexport const bill = () => order();\n",
    );
    repository.write("packages/billing/src/rate.ts", "export const rate = 2;\n");
    repository.commit_all();

    let output = repository.codeint(&["check"]);

    assert_success(&output);
    assert!(
        production_section(&output, "import_cycles").contains("  modules_in_import_cycles: 2\n")
    );
    assert_eq!(
        packages_table(&output, "production"),
        "packages[3]:\n".to_owned()
            + &empty_root_package_entry()
            + &package_toon_entry(PackageToonRow {
                path: "packages/billing",
                files: 2,
                source_lines: 3,
                erosion: ("0", "0", "1"),
                cognitive: ("0", 0, 0),
                duplication: ("0", 0),
                verbosity: ("0", 0),
                cycles: ("0.5", 1),
                hazards_lines: Some(3),
            })
            + &package_toon_entry(PackageToonRow {
                path: "packages/orders",
                files: 1,
                source_lines: 2,
                erosion: ("0", "0", "1"),
                cognitive: ("0", 0, 0),
                duplication: ("0", 0),
                verbosity: ("0", 0),
                cycles: ("1", 1),
                hazards_lines: Some(2),
            })
    );
}

#[test]
fn a_member_manifest_that_is_not_utf_8_still_makes_its_folder_a_workspace_package() {
    let repository = Repository::new();
    for (path, content) in [
        ("package.json", "{\"workspaces\": [\"packages/*\"]}\n"),
        ("packages/cafe/index.ts", "export const cafe = 1;\n"),
        ("packages/shop/package.json", "{\"name\": \"shop\"}\n"),
        ("packages/shop/index.ts", "export const shop = 1;\n"),
    ] {
        repository.write(path, content);
    }
    repository.write_bytes("packages/cafe/package.json", b"{\"name\": \"caf\xe9\"}\n");
    repository.commit_all();

    let output = repository.codeint(&["check"]);

    assert_success(&output);
    assert_zero_packages_table(
        &output,
        "production",
        &[
            ("packages/cafe", 1, 1, Some(1)),
            ("packages/shop", 1, 1, Some(1)),
        ],
    );
}

#[test]
fn the_json_report_lists_each_workspace_package_with_its_numerators() {
    let repository = Repository::new();
    write_two_package_workspace(&repository, "{\"workspaces\": [\"packages/*\"]}\n");
    repository.commit_all();

    let output = repository.codeint(&["check", "--format", "json"]);

    assert_success(&output);
    let report: serde_json::Value =
        serde_json::from_str(&stdout(&output)).expect("the JSON report parses");
    let packages = &report["source_sets"]["production"]["packages"];
    assert_eq!(
        packages[1],
        serde_json::json!({
            "path": "packages/eroded",
            "files": 1,
            "source_lines": 14,
            "erosion": {
                "ratio": 1.0,
                "eroded_function_mass": 44.8999,
                "total_function_mass": 44.8999
            },
            "cognitive_complexity": {
                "ratio": 0.0,
                "complex_cognitive_complexity": 0,
                "total_cognitive_complexity": 11
            },
            "duplication": { "ratio": 0.0, "clone_lines": 0 },
            "verbosity": { "ratio": 0.0, "verbose_lines": 0 },
            "import_cycles": { "ratio": 0.0, "modules_in_import_cycles": 0 },
            "hazards": { "ratio": 0.0, "hazard_lines": 0, "source_lines": 14 }
        })
    );
    assert_eq!(packages.as_array().map(Vec::len), Some(3));
}

fn repository_with_budgets(budgets: &str) -> Repository {
    let repository = Repository::new();
    repository.write("codeint.json", &format!("{{ \"budgets\": {budgets} }}\n"));
    repository.write("src/eleven.ts", &function_with_if_statements("eleven", 11));
    repository.commit_all();
    repository
}

fn stderr(output: &Output) -> String {
    String::from_utf8(output.stderr.clone()).expect("standard error is UTF-8")
}

fn assert_over_budget(output: &Output, report: &str, failures: &[&str]) {
    assert_eq!(output.status.code(), Some(1));
    let named: String = failures
        .iter()
        .map(|failure| format!("codeint: {failure}\n"))
        .collect();
    assert_eq!(stderr(output), named);
    assert!(
        report.ends_with(&over_budget_rows(failures.len())),
        "unexpected report:\n{report}"
    );
}

fn over_budget_rows(count: usize) -> String {
    format!("over_budget[{count}]{{source_set,metric,ratio,budget}}:\n")
}

fn check_with_a_production_erosion_budget_of_half(args: &[&str]) -> (Repository, Output) {
    let repository = repository_with_budgets(r#"{ "production": { "erosion": 0.5 } }"#);
    let output = repository.codeint(args);
    (repository, output)
}

const PRODUCTION_EROSION_OVER_HALF: &str =
    "  production,erosion,1,0.5\nnext_steps[1]: codeint explain erosion\n";

fn assert_production_erosion_over_its_budget_of_half(output: &Output, report: &str) {
    assert!(
        report.ends_with(PRODUCTION_EROSION_OVER_HALF),
        "unexpected report:\n{report}"
    );
    assert_over_budget(
        output,
        report.trim_end_matches(PRODUCTION_EROSION_OVER_HALF),
        &["the production erosion ratio 1 is over its Budget 0.5"],
    );
}

fn assert_within_budget(output: &Output) {
    assert_success(output);
    assert_eq!(stderr(output), "");
    assert!(!stdout(output).contains("over_budget"));
}

#[test]
fn a_production_erosion_over_its_budget_is_listed_named_on_standard_error_and_exits_1() {
    let (_repository, output) = check_with_a_production_erosion_budget_of_half(&["check"]);

    let report = stdout(&output);
    assert_production_erosion_over_its_budget_of_half(&output, &report);
}

#[test]
fn a_ratio_equal_to_its_budget_as_the_report_shows_it_passes_though_its_unrounded_value_is_higher()
{
    let repository = Repository::new();
    repository.write(
        "codeint.json",
        r#"{ "budgets": { "production": { "erosion": 0.9667 } } }"#,
    );
    repository.write("src/twelve.ts", &function_with_if_statements("twelve", 12));
    repository.write(
        "src/small.ts",
        "export function small(): number {\n  return 1;\n}\n",
    );
    repository.commit_all();

    let output = repository.codeint(&["check"]);

    assert_within_budget(&output);
    assert!(
        production_section(&output, "erosion").contains("  ratio: 0.9667\n"),
        "the report shows the ratio rounded down to the Budget"
    );
}

#[test]
fn a_test_budget_does_not_apply_to_the_production_source_set() {
    let repository = repository_with_budgets(r#"{ "test": { "erosion": 0 } }"#);

    let output = repository.codeint(&["check"]);

    assert_within_budget(&output);
}

#[test]
fn every_metric_over_its_budget_is_named_in_source_set_and_metric_order() {
    let repository = repository_with_budgets(
        r#"{
  "test": { "erosion": 0.5 },
  "production": { "import_cycles": 0, "erosion": 0.25, "duplication": 1 }
}"#,
    );
    repository.write(
        "src/eleven.test.ts",
        &function_with_if_statements("eleven", 11),
    );
    repository.write("src/ring.ts", "import './ring';\nexport const ring = 1;\n");
    repository.commit_all();

    let output = repository.codeint(&["check"]);

    let report = stdout(&output);
    let rows = concat!(
        "  production,erosion,1,0.25\n",
        "  production,import_cycles,0.5,0\n",
        "  test,erosion,1,0.5\n",
        "next_steps[2]: codeint explain erosion,codeint explain import_cycles\n",
    );
    assert!(report.ends_with(rows), "unexpected report:\n{report}");
    assert_over_budget(
        &output,
        report.trim_end_matches(rows),
        &[
            "the production erosion ratio 1 is over its Budget 0.25",
            "the production import_cycles ratio 0.5 is over its Budget 0",
            "the test erosion ratio 1 is over its Budget 0.5",
        ],
    );
}

#[test]
fn a_metric_over_its_budget_exits_1_after_it_writes_the_report_to_the_output_file() {
    let (repository, output) =
        check_with_a_production_erosion_budget_of_half(&["check", "--output", "report.toon"]);

    assert_eq!(stdout(&output), "");
    let report =
        fs::read_to_string(repository.path().join("report.toon")).expect("read the report");
    assert_production_erosion_over_its_budget_of_half(&output, &report);
}

fn assert_budget_out_of_range(budgets: &str, key: &str, found: &str) {
    assert_codeint_json_is_rejected(
        &format!(r#"{{ "budgets": {budgets} }}"#),
        &format!("codeint.json: {key} must be between 0 and 1, not {found}"),
        "Set the value to a ratio from 0 to 1, as the report shows ratios.",
    );
}

#[test]
fn a_budget_above_1_names_the_key_and_the_allowed_range_and_exits_2() {
    assert_budget_out_of_range(
        r#"{ "production": { "erosion": 1.5 } }"#,
        "budgets.production.erosion",
        "1.5",
    );
}

#[test]
fn a_negative_budget_names_the_key_and_the_allowed_range_and_exits_2() {
    assert_budget_out_of_range(
        r#"{ "test": { "duplication": -1 } }"#,
        "budgets.test.duplication",
        "-1",
    );
}

#[test]
fn a_budget_for_an_unknown_metric_names_the_metrics_and_exits_2() {
    assert_codeint_json_is_rejected(
        r#"{ "budgets": { "production": { "complexity": 0.1 } } }"#,
        "codeint.json has an unknown key budgets.production.complexity; \
         the keys allowed there are erosion, duplication, verbosity, import_cycles, cognitive_complexity, boundaries, orphan_files, file_size, function_size, package_cycles, hazards, test_gap, unused_exports, policies, export_hygiene, unused_members, crap, unresolved_imports, client_server_boundaries, mutation_gap",
        UNKNOWN_KEY_REMEDY,
    );
}

#[test]
fn a_budget_that_is_not_a_number_names_the_key_and_exits_2() {
    assert_codeint_json_is_rejected(
        r#"{ "budgets": { "production": { "erosion": "10%" } } }"#,
        "codeint.json: budgets.production.erosion must be a number, not a string",
        WRONG_TYPE_REMEDY,
    );
}

#[test]
fn format_markdown_lists_each_metric_over_its_budget_after_the_metric_table_and_exits_1() {
    let repository = repository_with_budgets(r#"{ "production": { "erosion": 0.5 } }"#);

    let output = repository.codeint(&["check", "--format", "markdown"]);

    assert_eq!(output.status.code(), Some(1));
    assert!(
        stdout(&output).contains(
            "| 0 to 0.182, source: codeint stratified panel of 100 TypeScript and JavaScript repositories, ADR 0035, eval/panels.json, 2026-12-16, commit fa0fa001c651 |\n\
             | Production | Unresolved imports | 0 | 0 of 0 runtime imports unresolved | not applicable |\n\
             | Production | Hazards | 0 | 0 of 14 Hazard lines | not applicable |\n\
             \n\
             ## Over Budget\n\
             \n\
             - The production erosion ratio 1 is over its Budget 0.5.\n\
             \n\
             ## Production Findings\n"
        ),
        "unexpected report: {}",
        stdout(&output)
    );
}

#[test]
fn format_markdown_lists_the_ratios_of_each_workspace_package_after_the_metric_table() {
    let repository = Repository::new();
    write_two_package_workspace(&repository, "{\"workspaces\": [\"packages/*\"]}\n");
    repository.commit_all();

    let output = repository.codeint(&["check", "--format", "markdown"]);

    assert_success(&output);
    assert!(
        stdout(&output).contains(
            "| 0 to 0.182, source: codeint stratified panel of 100 TypeScript and JavaScript repositories, ADR 0035, eval/panels.json, 2026-12-16, commit fa0fa001c651 |\n\
             | Production | Unresolved imports | 0 | 0 of 0 runtime imports unresolved | not applicable |\n\
             | Production | Package cycles | 0 | 0 of 3 Workspace packages in a Package cycle | not applicable |\n\
             | Production | Hazards | 0 | 0 of 21 Hazard lines | not applicable |\n\
             \n\
             ## Workspace packages\n\
             \n\
             | Source set | Package | Files | Source lines | Erosion | Cognitive complexity | Duplication | Verbosity | Import cycles | Hazards |\n\
             | ---------- | ------- | ----- | ------------ | ------- | -------------------- | ----------- | --------- | ------------- | ------- |\n\
             | Production | `.` | 1 | 1 | 0 | 0 | 0 | 0 | 0 | 0 |\n\
             | Production | `packages/eroded` | 1 | 14 | 1 | 0 | 0 | 0 | 0 | 0 |\n\
             | Production | `packages/small` | 1 | 6 | 0 | 0 | 0 | 0 | 0 | 0 |\n\
             \n\
             ## Production Findings\n"
        ),
        "unexpected report: {}",
        stdout(&output)
    );
}

fn json_report(repository: &Repository) -> serde_json::Value {
    let output = repository.codeint(&["check", "--format", "json"]);
    assert_success(&output);
    serde_json::from_str(&stdout(&output)).expect("the JSON report parses")
}

fn finding_ids(report: &serde_json::Value, metric: &str, list: &str) -> Vec<String> {
    report["source_sets"]["production"][metric][list]
        .as_array()
        .expect("a list of Findings")
        .iter()
        .map(|finding| {
            finding["id"]
                .as_str()
                .expect("every Finding has an id")
                .to_owned()
        })
        .collect()
}

fn eroded_function_ids(repository: &Repository) -> Vec<String> {
    finding_ids(&json_report(repository), "erosion", "findings")
}

#[test]
fn moving_an_eroded_function_down_its_file_keeps_its_finding_id() {
    let repository = Repository::new();
    let eroded = function_with_if_statements("eroded", 11);
    repository.write("src/eroded.ts", &eroded);
    repository.commit_all();
    let before = eroded_function_ids(&repository);

    repository.write(
        "src/eroded.ts",
        &format!("export const first = 1;\n\n\nexport const second = 2;\n{eroded}"),
    );
    let after = eroded_function_ids(&repository);

    assert_eq!(before.len(), 1);
    assert_eq!(after, before);
}

#[test]
fn changing_the_body_of_an_eroded_function_changes_its_finding_id() {
    let repository = Repository::new();
    let eroded = function_with_if_statements("eroded", 11);
    repository.write("src/eroded.ts", &eroded);
    repository.commit_all();
    let before = eroded_function_ids(&repository);

    repository.write("src/eroded.ts", &eroded.replace("return 0;", "return -1;"));
    let after = eroded_function_ids(&repository);

    assert_eq!(after.len(), 1);
    assert_ne!(after, before);
}

#[test]
fn a_finding_id_is_the_same_in_every_run_on_every_platform_and_with_crlf_line_endings() {
    let eroded = function_with_if_statements("eroded", 11);
    let expected = vec!["aab96e99646c4ad1".to_owned()];
    for text in [eroded.clone(), eroded.replace('\n', "\r\n")] {
        let repository = Repository::new();
        repository.write("src/eroded.ts", &text);
        repository.commit_all();

        assert_eq!(eroded_function_ids(&repository), expected);
        assert_eq!(eroded_function_ids(&repository), expected);
    }
}

#[test]
fn two_identical_eroded_functions_in_one_file_have_distinct_finding_ids() {
    let repository = Repository::new();
    let handler = function_with_if_statements("eroded", 11)
        .replace("export function eroded", "  function")
        .replace("\n}\n", "\n},\n");
    repository.write(
        "src/handlers.ts",
        &format!("export const handlers = [\n{handler}{handler}];\n"),
    );
    repository.write(
        "src/other.ts",
        &format!("export const handlers = [\n{handler}];\n"),
    );
    repository.commit_all();

    let mut ids = eroded_function_ids(&repository);
    ids.sort();
    ids.dedup();

    assert_eq!(ids.len(), 3);
}

#[test]
fn moving_a_flagged_line_down_its_file_keeps_its_finding_id() {
    let sign = "export function sign(value: number): number {\n  if (value < 0) {\n    return -1;\n  } else {\n    return 1;\n  }\n}\n";
    let repository = Repository::new();
    repository.write("src/sign.ts", sign);
    repository.commit_all();
    let before = finding_ids(&json_report(&repository), "verbosity", "findings");

    repository.write("src/sign.ts", &format!("export const one = 1;\n\n{sign}"));
    let after = finding_ids(&json_report(&repository), "verbosity", "findings");

    assert_eq!(before.len(), 1);
    assert_eq!(after, before);
}

#[test]
fn moving_a_copy_of_a_clone_group_down_its_file_keeps_its_finding_id() {
    let repository = Repository::new();
    repository.write("src/cart.ts", CART_TOTAL);
    repository.write("src/invoice.ts", CART_TOTAL);
    repository.commit_all();
    let before = finding_ids(&json_report(&repository), "duplication", "clone_groups");

    repository.write(
        "src/invoice.ts",
        &format!("export const currency = 'EUR';\n\n{CART_TOTAL}"),
    );
    let after = finding_ids(&json_report(&repository), "duplication", "clone_groups");

    assert_eq!(before.len(), 1);
    assert_eq!(after, before);
}

#[test]
fn an_import_cycle_keeps_its_finding_id_when_its_modules_change_and_loses_it_when_a_module_leaves()
{
    let repository = Repository::new();
    repository.write(
        "src/a.ts",
        "import { b } from './b';\nexport const a = () => b();\n",
    );
    repository.write(
        "src/b.ts",
        "import { a } from './a';\nexport const b = () => a();\n",
    );
    repository.write("src/c.ts", "export const c = () => 3;\n");
    repository.commit_all();
    let before = finding_ids(&json_report(&repository), "import_cycles", "findings");

    repository.write(
        "src/b.ts",
        "import { a } from './a';\n\nexport const b = () => a() + 1;\n",
    );
    let edited = finding_ids(&json_report(&repository), "import_cycles", "findings");
    repository.write(
        "src/b.ts",
        "import { c } from './c';\nexport const b = () => c();\n",
    );
    repository.write(
        "src/c.ts",
        "import { a } from './a';\nexport const c = () => a();\n",
    );
    let longer = finding_ids(&json_report(&repository), "import_cycles", "findings");

    assert_eq!(before.len(), 1);
    assert_eq!(edited, before);
    assert_eq!(longer.len(), 1);
    assert_ne!(longer, before);
}

const SARIF_RULES: &str = r#"          "rules": [
            {
              "id": "erosion",
              "name": "Erosion",
              "shortDescription": {
                "text": "A function with cyclomatic complexity over 10"
              },
              "fullDescription": {
                "text": "Erosion is the share of total Function mass held by functions whose cyclomatic complexity is greater than 10. Function mass is cyclomatic complexity times the square root of source lines."
              },
              "help": {
                "text": "Split the function into smaller functions, each with a cyclomatic complexity of 10 or less."
              }
            },
            {
              "id": "duplication",
              "name": "Duplication",
              "shortDescription": {
                "text": "A Clone group: code fragments with the same token sequence"
              },
              "fullDescription": {
                "text": "Duplication is the share of source lines that belong to at least one Clone group. A Clone group is two or more code fragments with the same token sequence once identifiers and literals are normalized."
              },
              "help": {
                "text": "Extract the fragments of the Clone group into one shared function or module."
              }
            },
            {
              "id": "verbosity",
              "name": "Verbosity",
              "shortDescription": {
                "text": "A Flagged line: code that can be deleted or collapsed"
              },
              "fullDescription": {
                "text": "Verbosity is the share of source lines that are Flagged lines. A Flagged line matches a verbose-code pattern of the source language, and the result names the rule it matches."
              },
              "help": {
                "text": "Delete or collapse the line as its rule describes; the behavior stays the same."
              }
            },
            {
              "id": "import_cycles",
              "name": "Import cycles",
              "shortDescription": {
                "text": "An Import cycle among runtime imports"
              },
              "fullDescription": {
                "text": "Import cycles is the share of modules that belong to at least one Import cycle. An Import cycle is a group of modules in which every module can reach every other module through runtime imports."
              },
              "help": {
                "text": "Break the Import cycle, for example by moving the code that the modules share into a module that imports none of them."
              }
            },
            {
              "id": "cognitive_complexity",
              "name": "Cognitive complexity",
              "shortDescription": {
                "text": "A function with cognitive complexity over 15"
              },
              "fullDescription": {
                "text": "Cognitive complexity is the share of total cognitive complexity held by functions whose cognitive complexity is greater than 15. Cognitive complexity weights control-flow structures by nesting depth."
              },
              "help": {
                "text": "Flatten nested control flow or split the function into smaller functions, each with a cognitive complexity of 15 or less."
              }
            }
          ]"#;

#[test]
fn format_sarif_prints_a_sarif_2_1_0_log_with_one_result_per_finding_and_a_rule_per_metric() {
    let repository = repository_with_a_finding_a_skipped_file_and_a_declaration_file();

    let output = repository.codeint(&["check", "--format", "sarif"]);

    assert_success(&output);
    assert_eq!(
        stdout(&output),
        format!(
            r#"{{
  "$schema": "https://docs.oasis-open.org/sarif/sarif/v2.1.0/errata01/os/schemas/sarif-schema-2.1.0.json",
  "version": "2.1.0",
  "runs": [
    {{
      "tool": {{
        "driver": {{
          "name": "codeint",
          "version": "{version}",
          "informationUri": "https://github.com/avidianity/codeint",
{SARIF_RULES}
        }}
      }},
      "originalUriBaseIds": {{
        "SRCROOT": {{
          "description": {{
            "text": "The root of the Git repository"
          }}
        }}
      }},
      "results": [
        {{
          "ruleId": "verbosity",
          "ruleIndex": 2,
          "level": "note",
          "message": {{
            "text": "Flagged line: rule else-after-return."
          }},
          "locations": [
            {{
              "physicalLocation": {{
                "artifactLocation": {{
                  "uri": "src/sign.ts",
                  "uriBaseId": "SRCROOT"
                }},
                "region": {{
                  "startLine": 4
                }}
              }}
            }}
          ],
          "partialFingerprints": {{
            "codeintFindingId": "2a57800b29941394"
          }},
          "properties": {{
            "sourceSet": "production"
          }}
        }}
      ]
    }}
  ]
}}
"#,
            version = env!("CARGO_PKG_VERSION"),
        )
    );
}

fn repository_with_a_finding_of_every_metric_in_nested_folders() -> Repository {
    let repository = Repository::new();
    repository.write("packages/web/src/sign.ts", SIGN_WITH_AN_ELSE_AFTER_RETURN);
    repository.write(
        "packages/web/src/eroded.ts",
        &function_with_if_statements("eroded", 12),
    );
    repository.write("packages/web/src/cart.ts", CART_TOTAL);
    repository.write("packages/api/lib/order.ts", CART_TOTAL);
    repository.write(
        "packages/web/src/a.ts",
        "import { b } from '../../api/lib/b';\nexport const a = b;\n",
    );
    repository.write(
        "packages/api/lib/b.ts",
        "import { a } from '../../web/src/a';\nexport const b = a;\n",
    );
    repository.write(
        "packages/web/test/sign.test.ts",
        &function_with_if_statements("tested", 11),
    );
    repository.commit_all();
    repository
}

type FindingLocation = (String, String, String, u64);

fn finding_locations_of_the_json_report(report: &serde_json::Value) -> Vec<FindingLocation> {
    let mut locations = Vec::new();
    for (source_set, section) in report["source_sets"].as_object().expect("source sets") {
        let rows = |metric: &str, list: &str| {
            section[metric][list]
                .as_array()
                .expect("a Finding list")
                .clone()
        };
        let mut add = |metric: &str, path: &serde_json::Value, line: u64| {
            locations.push((
                source_set.clone(),
                metric.to_owned(),
                path.as_str().expect("a path").to_owned(),
                line,
            ));
        };
        for finding in rows("erosion", "findings") {
            add(
                "erosion",
                &finding["path"],
                finding["line"].as_u64().expect("a line"),
            );
        }
        for group in rows("duplication", "clone_groups") {
            let first = &group["locations"][0];
            add(
                "duplication",
                &first["path"],
                first["start_line"].as_u64().expect("a line"),
            );
        }
        for finding in rows("verbosity", "findings") {
            add(
                "verbosity",
                &finding["path"],
                finding["line"].as_u64().expect("a line"),
            );
        }
        for cycle in rows("import_cycles", "findings") {
            add("import_cycles", &cycle["modules"][0], 1);
        }
    }
    locations.sort();
    locations
}

fn primary_locations_of_the_sarif_log(log: &serde_json::Value) -> Vec<FindingLocation> {
    let mut locations: Vec<FindingLocation> = log["runs"][0]["results"]
        .as_array()
        .expect("results")
        .iter()
        .map(|result| {
            let location = &result["locations"][0]["physicalLocation"];
            (
                result["properties"]["sourceSet"]
                    .as_str()
                    .expect("a Source set")
                    .to_owned(),
                result["ruleId"].as_str().expect("a rule id").to_owned(),
                location["artifactLocation"]["uri"]
                    .as_str()
                    .expect("a uri")
                    .to_owned(),
                location["region"]["startLine"]
                    .as_u64()
                    .expect("a start line"),
            )
        })
        .collect();
    locations.sort();
    locations
}

#[test]
fn every_sarif_result_has_the_metric_rule_and_the_repository_relative_path_and_line_of_its_finding()
{
    let repository = repository_with_a_finding_of_every_metric_in_nested_folders();
    let subfolder = repository.path().join("packages/web");

    let json = run_codeint(&subfolder, &["check", "--format", "json"]);
    let sarif = run_codeint(&subfolder, &["check", "--format", "sarif"]);

    assert_success(&json);
    assert_success(&sarif);
    let report: serde_json::Value =
        serde_json::from_str(&stdout(&json)).expect("the JSON report parses");
    let log: serde_json::Value =
        serde_json::from_str(&stdout(&sarif)).expect("the SARIF log parses");
    let from_json = finding_locations_of_the_json_report(&report);
    let metrics: BTreeSet<&str> = from_json
        .iter()
        .map(|(_, metric, _, _)| metric.as_str())
        .collect();
    assert_eq!(
        metrics,
        BTreeSet::from(["duplication", "erosion", "import_cycles", "verbosity"]),
        "the fixture has a Finding of every Metric: {report}"
    );
    assert_eq!(primary_locations_of_the_sarif_log(&log), from_json);
}

#[test]
fn a_clone_group_and_an_import_cycle_list_their_other_locations_as_related_locations() {
    let repository = repository_with_a_finding_of_every_metric_in_nested_folders();

    let output = repository.codeint(&["check", "--format", "sarif"]);

    assert_success(&output);
    let log: serde_json::Value =
        serde_json::from_str(&stdout(&output)).expect("the SARIF log parses");
    let results = log["runs"][0]["results"].as_array().expect("results");
    let result_of = |rule: &str| {
        results
            .iter()
            .find(|result| result["ruleId"] == rule)
            .unwrap_or_else(|| panic!("a {rule} result in {log}"))
    };
    let related = |rule: &str| -> Vec<(u64, String, u64, Option<u64>)> {
        result_of(rule)["relatedLocations"]
            .as_array()
            .expect("related locations")
            .iter()
            .map(|location| {
                let physical = &location["physicalLocation"];
                (
                    location["id"].as_u64().expect("an id"),
                    physical["artifactLocation"]["uri"]
                        .as_str()
                        .expect("a uri")
                        .to_owned(),
                    physical["region"]["startLine"].as_u64().expect("a line"),
                    physical["region"]["endLine"].as_u64(),
                )
            })
            .collect()
    };
    assert_eq!(
        result_of("duplication")["message"]["text"],
        "Clone group of 83 tokens in 2 fragments; the other fragments: packages/web/src/cart.ts lines 1-9."
    );
    assert_eq!(
        related("duplication"),
        vec![(1, "packages/web/src/cart.ts".to_owned(), 1, Some(9))]
    );
    assert_eq!(
        result_of("import_cycles")["message"]["text"],
        "Import cycle of 2 modules: packages/api/lib/b.ts, packages/web/src/a.ts."
    );
    assert_eq!(
        related("import_cycles"),
        vec![(1, "packages/web/src/a.ts".to_owned(), 1, None)]
    );
}

#[test]
fn an_eroded_function_result_names_its_cyclomatic_complexity_source_lines_and_function_mass() {
    let repository = Repository::new();
    repository.write("src/eroded.ts", &function_with_if_statements("eroded", 12));
    repository.commit_all();

    let output = repository.codeint(&["check", "--format", "sarif"]);

    assert_success(&output);
    let log: serde_json::Value =
        serde_json::from_str(&stdout(&output)).expect("the SARIF log parses");
    assert_eq!(
        log["runs"][0]["results"][0]["message"]["text"],
        "Eroded function eroded: cyclomatic complexity 13, over 10; 15 source lines; Function mass 50.3488."
    );
}

#[test]
fn a_sarif_location_percent_encodes_a_space_in_the_path() {
    let repository = Repository::new();
    repository.write("src/my sign.ts", SIGN_WITH_AN_ELSE_AFTER_RETURN);
    repository.commit_all();

    let output = repository.codeint(&["check", "--format", "sarif"]);

    assert_success(&output);
    let log: serde_json::Value =
        serde_json::from_str(&stdout(&output)).expect("the SARIF log parses");
    assert_eq!(
        log["runs"][0]["results"][0]["locations"][0]["physicalLocation"]["artifactLocation"]["uri"],
        "src/my%20sign.ts"
    );
}

#[test]
fn a_repository_without_findings_prints_a_sarif_log_with_no_results() {
    let repository = Repository::new();
    repository.write("src/one.ts", "export const one = 1;\n");
    repository.commit_all();

    let output = repository.codeint(&["check", "--format", "sarif"]);

    assert_success(&output);
    let log: serde_json::Value =
        serde_json::from_str(&stdout(&output)).expect("the SARIF log parses");
    assert_eq!(log["runs"][0]["results"], serde_json::json!([]));
    assert_eq!(
        log["runs"][0]["tool"]["driver"]["rules"]
            .as_array()
            .map(Vec::len),
        Some(5)
    );
}

#[test]
fn format_sarif_follows_all_and_output_like_every_other_format() {
    let repository = Repository::new();
    write_eroded_functions_with_more_if_statements_in_later_files(&repository, 21);
    repository.commit_all();

    let top = repository.codeint(&["check", "--format", "sarif"]);
    let all = repository.codeint(&["check", "--format", "sarif", "--all"]);
    let to_file = repository.codeint(&[
        "check",
        "--format",
        "sarif",
        "--all",
        "--output",
        "codeint.sarif",
    ]);

    assert_success(&top);
    assert_success(&all);
    assert_success(&to_file);
    let eroded_functions = |output: &Output| {
        serde_json::from_str::<serde_json::Value>(&stdout(output)).expect("the SARIF log parses")
            ["runs"][0]["results"]
            .as_array()
            .expect("results")
            .iter()
            .filter(|result| result["ruleId"] == "erosion")
            .count()
    };
    assert_eq!((eroded_functions(&top), eroded_functions(&all)), (20, 21));
    assert_eq!(stdout(&to_file), "");
    assert_eq!(
        fs::read_to_string(repository.path().join("codeint.sarif")).expect("read the report"),
        stdout(&all)
    );
}

fn assert_valid_sarif_location(location: &serde_json::Value, base_ids: &serde_json::Value) {
    let artifact = &location["physicalLocation"]["artifactLocation"];
    let uri = artifact["uri"].as_str().expect("a uri");
    assert!(
        !uri.is_empty()
            && !uri.starts_with('/')
            && !uri.contains(['\\', ' ', ':'])
            && base_ids
                .get(artifact["uriBaseId"].as_str().expect("a uriBaseId"))
                .is_some(),
        "a relative uri reference with a declared uriBaseId: {location}"
    );
    let region = &location["physicalLocation"]["region"];
    let start_line = region["startLine"].as_u64().expect("a start line");
    assert!(start_line >= 1, "a positive start line: {location}");
    if let Some(end_line) = region["endLine"].as_u64() {
        assert!(
            end_line >= start_line,
            "an end line after the start line: {location}"
        );
    }
}

#[test]
fn the_sarif_log_holds_every_property_and_value_that_sarif_2_1_0_requires() {
    let repository = repository_with_a_finding_of_every_metric_in_nested_folders();

    let output = repository.codeint(&["check", "--format", "sarif"]);

    assert_success(&output);
    let log: serde_json::Value =
        serde_json::from_str(&stdout(&output)).expect("the SARIF log parses");
    let top_level: BTreeSet<&str> = log
        .as_object()
        .expect("an object")
        .keys()
        .map(String::as_str)
        .collect();
    assert_eq!(top_level, BTreeSet::from(["$schema", "runs", "version"]));
    assert_eq!(log["version"], "2.1.0");
    let run = &log["runs"][0];
    assert_eq!(log["runs"].as_array().map(Vec::len), Some(1));
    assert_eq!(run["tool"]["driver"]["name"], "codeint");
    let rules = run["tool"]["driver"]["rules"].as_array().expect("rules");
    let rule_ids: BTreeSet<&str> = rules
        .iter()
        .map(|rule| rule["id"].as_str().expect("a rule id"))
        .collect();
    assert_eq!(rule_ids.len(), rules.len(), "unique rule ids");
    let base_ids = &run["originalUriBaseIds"];
    let results = run["results"].as_array().expect("results");
    assert!(!results.is_empty(), "the fixture has results");
    for result in results {
        let rule_index = usize::try_from(result["ruleIndex"].as_u64().expect("a rule index"))
            .expect("a small rule index");
        assert_eq!(result["ruleId"], rules[rule_index]["id"], "{result}");
        assert!(
            ["none", "note", "warning", "error"]
                .contains(&result["level"].as_str().expect("a level")),
            "{result}"
        );
        assert!(
            !result["message"]["text"]
                .as_str()
                .expect("a message")
                .is_empty(),
            "{result}"
        );
        let locations = result["locations"].as_array().expect("locations");
        assert_eq!(locations.len(), 1, "{result}");
        let related = result["relatedLocations"]
            .as_array()
            .cloned()
            .unwrap_or_default();
        for location in locations.iter().chain(&related) {
            assert_valid_sarif_location(location, base_ids);
        }
    }
}

fn assert_built_in_workspace_cycle_report(
    repository: &Repository,
    expected_files: u64,
    expected_package: &str,
) {
    let output = repository.codeint(&["check", "--format", "json"]);
    assert_success(&output);
    let report: serde_json::Value = serde_json::from_str(&stdout(&output)).expect("valid json");
    let prod = &report["source_sets"]["production"];
    assert_eq!(prod["files"], expected_files);
    assert!(prod["verbosity"]["flagged_lines"].as_u64().unwrap_or(0) >= 1);
    assert_eq!(prod["import_cycles"]["modules_in_import_cycles"], 2);
    let packages = prod["packages"].as_array().expect("packages");
    assert!(packages.iter().any(|p| p["path"] == expected_package));
}

#[test]
fn built_in_rust_plugin_measures_cargo_workspace_metrics_and_cycles() {
    let repository = Repository::new();
    repository.write("Cargo.toml", "[workspace]\nmembers = [\"crates/*\"]\n");
    repository.write("crates/app/Cargo.toml", "[package]\nname = \"app\"\n");
    repository.write(
        "crates/app/src/lib.rs",
        concat!(
            "mod a;\n",
            "mod b;\n",
            "pub fn verbose(x: bool) -> bool {\n",
            "    if x { true } else { false }\n",
            "}\n",
            "#[cfg(test)]\n",
            "mod tests {\n",
            "    fn inline_test() {\n",
            "        if true { return; } else { return; }\n",
            "    }\n",
            "}\n",
        ),
    );
    repository.write(
        "crates/app/src/a.rs",
        "use crate::b::second;\npub fn first() -> i32 { second() }\n",
    );
    repository.write(
        "crates/app/src/b.rs",
        "use crate::a::first;\npub fn second() -> i32 { first() }\n",
    );
    repository.commit_all();
    assert_built_in_workspace_cycle_report(&repository, 3, "crates/app");
}

#[test]
fn built_in_php_plugin_measures_composer_workspace_metrics_and_psr4_cycles() {
    let repository = Repository::new();
    repository.write(
        "composer.json",
        r#"{"repositories":[{"type":"path","url":"modules/*"}]}"#,
    );
    repository.write(
        "modules/core/composer.json",
        r#"{"name":"demo/core","autoload":{"psr-4":{"Demo\\Core\\":"src/"}}}"#,
    );
    repository.write(
        "modules/core/src/Alpha.php",
        "<?php\nnamespace Demo\\Core;\nuse Demo\\Core\\Beta;\nclass Alpha { public function check(bool $x): bool { if ($x) { return true; } else { return false; } } }\n",
    );
    repository.write(
        "modules/core/src/Beta.php",
        "<?php\nnamespace Demo\\Core;\nuse Demo\\Core\\Alpha;\nclass Beta { public function run(): int { return 1; } }\n",
    );
    repository.commit_all();
    assert_built_in_workspace_cycle_report(&repository, 2, "modules/core");
}

#[test]
fn built_in_dart_plugin_measures_pub_workspace_metrics_and_cycles() {
    let repository = Repository::new();
    for (path, body) in [
        (
            "pubspec.yaml",
            "name: ws\nworkspace:\n  - packages/mobile\n",
        ),
        ("packages/mobile/pubspec.yaml", "name: mobile\n"),
        (
            "packages/mobile/lib/alpha.dart",
            "import 'package:mobile/beta.dart';\nbool check(bool x) { if (x) { return true; } else { return false; } }\n",
        ),
        (
            "packages/mobile/lib/beta.dart",
            "import 'package:mobile/alpha.dart';\nint run() => 1;\n",
        ),
        (
            "packages/mobile/lib/alpha.g.dart",
            "int generatedHelper() => 42;\n",
        ),
    ] {
        repository.write(path, body);
    }
    repository.commit_all();
    assert_built_in_workspace_cycle_report(&repository, 2, "packages/mobile");
}

#[test]
fn erosion_findings_surface_function_names_and_omit_anonymous_callbacks_across_formats() {
    let repository = Repository::new();
    repository.write(
        "src/named.ts",
        &function_with_if_statements("routeOrder", 12),
    );
    let anon_body: String = (1..=12)
        .map(|i| format!("    if (item === {i}) {{ total += {i}; }}\n"))
        .collect();
    repository.write(
        "src/anon.ts",
        &format!(
            "export function run(items: number[]): number {{\n  let total = 0;\n  items.forEach((item) => {{\n{anon_body}  }});\n  return total;\n}}\n"
        ),
    );
    let rust_ifs: String = (1..=12)
        .map(|i| format!("    if x == {i} {{ return {i}; }}\n"))
        .collect();
    repository.write(
        "src/rust_eroded.rs",
        &format!("pub fn compute_tax(x: i32) -> i32 {{\n{rust_ifs}    0\n}}\n"),
    );
    repository.commit_all();

    let json_out = repository.codeint(&["check", "--format", "json"]);
    assert_success(&json_out);
    let report = parse_json(&json_out);
    let findings = report["source_sets"]["production"]["erosion"]["findings"]
        .as_array()
        .expect("erosion findings");
    assert_eq!(findings.len(), 3);
    let named = findings
        .iter()
        .find(|f| f["path"] == "src/named.ts")
        .expect("named ts finding");
    assert_eq!(named["name"], "routeOrder");
    assert!(named["end_line"].as_u64().unwrap() > named["line"].as_u64().unwrap());
    assert!(named["cognitive_complexity"].is_u64());

    let rust_finding = findings
        .iter()
        .find(|f| f["path"] == "src/rust_eroded.rs")
        .expect("rust finding");
    assert_eq!(rust_finding["name"], "compute_tax");

    let anon = findings
        .iter()
        .find(|f| f["path"] == "src/anon.ts")
        .expect("anonymous callback finding");
    assert!(
        anon.get("name").is_none(),
        "anonymous callback should omit name: {anon}"
    );

    let toon_text = run_check_text(&repository, "toon");
    assert!(toon_text.contains("routeOrder"), "{toon_text}");
    assert!(toon_text.contains("compute_tax"), "{toon_text}");

    let sarif = run_check_json(&repository, "sarif");
    let messages: Vec<&str> = sarif["runs"][0]["results"]
        .as_array()
        .expect("sarif results")
        .iter()
        .filter(|r| r["ruleId"] == "erosion")
        .map(|r| r["message"]["text"].as_str().unwrap())
        .collect();
    for expected in [
        "Eroded function routeOrder:",
        "Eroded function compute_tax:",
        "Eroded function: cyclomatic complexity",
    ] {
        assert!(
            messages.iter().any(|m| m.starts_with(expected)),
            "missing {expected} in {messages:?}"
        );
    }

    let md = run_check_text(&repository, "markdown");
    assert!(md.contains("`routeOrder` (`src/named.ts:1`)"), "{md}");
    assert!(
        md.contains("`compute_tax` (`src/rust_eroded.rs:1`)"),
        "{md}"
    );
    assert!(md.contains("| `src/anon.ts:3` |"), "{md}");
}

fn run_check_text(repository: &Repository, format: &str) -> String {
    let output = repository.codeint(&["check", "--format", format]);
    assert_success(&output);
    stdout(&output)
}

fn run_check_json(repository: &Repository, format: &str) -> serde_json::Value {
    serde_json::from_str(&run_check_text(repository, format)).expect("valid json output")
}

fn parse_json(output: &std::process::Output) -> serde_json::Value {
    serde_json::from_str(&stdout(output)).expect("valid json output")
}

#[test]
fn cognitive_complexity_reports_independently_with_budgets_and_no_uncalibrated_reference_range() {
    let repository = Repository::new();
    let cases: String = (1..=14)
        .map(|i| format!("    case {i}: return {i};\n"))
        .collect();
    repository.write(
        "src/flat.ts",
        &format!("export function flatSwitch(x: number): number {{\n  switch (x) {{\n{cases}    default: return 0;\n  }}\n}}\n"),
    );
    repository.write(
        "src/deep.ts",
        r#"export function deepCheck(a: boolean, b: boolean, c: boolean, d: boolean, e: boolean, f: boolean): number {
  if (a) {
    if (b) {
      if (c) {
        if (d) {
          if (e) {
            if (f) { return 1; }
          }
        }
      }
    }
  }
  return 0;
}
"#,
    );
    repository.commit_all();

    let report = run_check_json(&repository, "json");
    let prod = &report["source_sets"]["production"];
    assert!(prod.get("score").is_none());
    let cog = &prod["cognitive_complexity"];
    assert_eq!(cog["complex_cognitive_complexity"], 21);
    assert_eq!(cog["total_cognitive_complexity"], 22);
    assert_eq!(
        cog["reference_range"],
        serde_json::json!({
            "low": 0.121,
            "high": 0.532,
            "source": "codeint stratified panel of 100 TypeScript and JavaScript repositories, ADR 0035, eval/panels.json, 2026-12-16, commit fa0fa001c651"
        })
    );
    let cog_findings = cog["findings"].as_array().expect("cog findings");
    assert_eq!(cog_findings.len(), 1);
    assert_eq!(cog_findings[0]["name"], "deepCheck");
    assert_eq!(cog_findings[0]["cognitive_complexity"], 21);

    let erosion_findings = prod["erosion"]["findings"]
        .as_array()
        .expect("erosion findings");
    assert_eq!(erosion_findings.len(), 1);
    assert_eq!(erosion_findings[0]["name"], "flatSwitch");

    let sarif = run_check_json(&repository, "sarif");
    assert!(
        sarif["runs"][0]["results"]
            .as_array()
            .unwrap()
            .iter()
            .any(|r| {
                r["ruleId"] == "cognitive_complexity"
                    && r["message"]["text"].as_str().unwrap().contains("deepCheck")
            })
    );

    let md = run_check_text(&repository, "markdown");
    assert!(md.contains("| Production | Cognitive complexity |"), "{md}");
    assert!(md.contains("### Cognitive complexity"), "{md}");
    assert!(md.contains("`deepCheck` (`src/deep.ts:1`)"), "{md}");

    repository.write(
        "codeint.json",
        r#"{ "budgets": { "production": { "cognitive_complexity": 0.1 } } }"#,
    );
    let over = repository.codeint(&["check", "--format", "json"]);
    assert_eq!(over.status.code(), Some(1));
    let over_report = parse_json(&over);
    assert_eq!(
        over_report["over_budget"][0]["metric"],
        "cognitive_complexity"
    );
    let stderr = String::from_utf8_lossy(&over.stderr);
    assert!(stderr.contains("cognitive_complexity"), "{stderr}");
}

fn finding_triples(section: &serde_json::Value) -> Vec<(&str, Option<&str>, u64)> {
    let mut rows: Vec<(&str, Option<&str>, u64)> = section["findings"]
        .as_array()
        .expect("findings array")
        .iter()
        .map(|item| {
            (
                item["path"].as_str().unwrap(),
                item.get("name").and_then(|v| v.as_str()),
                item["cognitive_complexity"].as_u64().unwrap(),
            )
        })
        .collect();
    rows.sort_unstable();
    rows
}

#[test]
fn scanner_languages_report_erosion_names_and_cognitive_complexity_end_to_end() {
    let repo = Repository::new();
    let py_arms: String = (1..=12)
        .map(|i| format!("        case {i}:\n            return {i}\n"))
        .collect();
    let c_arms: String = (1..=12)
        .map(|i| format!("    case {i}: return {i};\n"))
        .collect();
    let php_ifs: String = (1..=11)
        .map(|i| format!("    if ($x == {i}) {{ $n += 1; }}\n"))
        .collect();
    let files = [
        (
            "src/py_logic.py",
            format!(
                "def py_flat_match(x):\n    match x:\n{py_arms}        case _:\n            return 0\n\
                 def py_deep_check(a, b, c, d, e, f):\n    if a:\n        if b:\n            if c:\n                if d:\n                    if e:\n                        if f:\n                            return 1\n    return 0\n"
            ),
        ),
        (
            "src/PhpLogic.php",
            format!(
                "<?php\nfunction phpFlatSwitch(int $x): int {{\n  switch ($x) {{\n{c_arms}    default: return 0;\n  }}\n}}\n\
                 function phpDeepCheck(bool $a, bool $b, bool $c, bool $d, bool $e, bool $f): int {{\n  if ($a) {{ if ($b) {{ if ($c) {{ if ($d) {{ if ($e) {{ if ($f) {{ return 1; }} }} }} }} }} }}\n  return 0;\n}}\n\
                 $anon = function (int $x): int {{\n  $n = 0;\n{php_ifs}  return $n;\n}};\n"
            ),
        ),
        (
            "lib/dart_logic.dart",
            format!(
                "int dartFlatSwitch(int x) {{\n  switch (x) {{\n{c_arms}    default: return 0;\n  }}\n}}\n\
                 int dartDeepCheck(bool a, bool b, bool c, bool d, bool e, bool f) {{\n  if (a) {{ if (b) {{ if (c) {{ if (d) {{ if (e) {{ if (f) {{ return 1; }} }} }} }} }} }}\n  return 0;\n}}\n"
            ),
        ),
    ];
    for (path, body) in &files {
        repo.write(path, body);
    }
    repo.commit_all();

    let payload = run_check_json(&repo, "json");
    let production = &payload["source_sets"]["production"];
    assert_eq!(
        finding_triples(&production["erosion"]),
        [
            ("lib/dart_logic.dart", Some("dartFlatSwitch"), 1),
            ("src/PhpLogic.php", None, 11),
            ("src/PhpLogic.php", Some("phpFlatSwitch"), 1),
            ("src/py_logic.py", Some("py_flat_match"), 1),
        ]
    );
    assert_eq!(
        finding_triples(&production["cognitive_complexity"]),
        [
            ("lib/dart_logic.dart", Some("dartDeepCheck"), 21),
            ("src/PhpLogic.php", Some("phpDeepCheck"), 21),
            ("src/py_logic.py", Some("py_deep_check"), 21),
        ]
    );
}

fn family_location_ranges(family: &serde_json::Value) -> Vec<(&str, u64, u64)> {
    family["locations"]
        .as_array()
        .expect("locations")
        .iter()
        .map(|entry| {
            (
                entry["path"].as_str().expect("path"),
                entry["start_line"].as_u64().expect("start_line"),
                entry["end_line"].as_u64().expect("end_line"),
            )
        })
        .collect()
}

fn sarif_duplication_ids(sarif_output: &Output) -> Vec<String> {
    let sarif: serde_json::Value =
        serde_json::from_str(&stdout(sarif_output)).expect("SARIF parses");
    sarif["runs"][0]["results"]
        .as_array()
        .expect("results")
        .iter()
        .filter(|result| result["ruleId"] == "duplication")
        .map(|result| {
            result["partialFingerprints"]["codeintFindingId"]
                .as_str()
                .expect("codeintFindingId")
                .to_owned()
        })
        .collect()
}

fn repo_with_files(files: &[(&str, String)]) -> Repository {
    let repository = Repository::new();
    for (path, content) in files {
        repository.write(path, content);
    }
    repository.commit_all();
    repository
}

fn check_json_and_sarif_duplication_ids(
    repository: &Repository,
) -> (serde_json::Value, Vec<String>) {
    let json_output = repository.codeint(&["check", "--format", "json"]);
    let sarif_output = repository.codeint(&["check", "--format", "sarif"]);
    assert_success(&json_output);
    assert_success(&sarif_output);
    let report: serde_json::Value =
        serde_json::from_str(&stdout(&json_output)).expect("JSON parses");
    (report, sarif_duplication_ids(&sarif_output))
}

fn with_currency(code: &str, body: &str) -> String {
    format!("const currency = '{code}';\n{body}")
}

fn production_duplication_and_families(
    report: &serde_json::Value,
) -> (&serde_json::Value, &[serde_json::Value]) {
    let duplication = &report["source_sets"]["production"]["duplication"];
    let families = duplication["clone_families"]
        .as_array()
        .expect("clone_families array");
    (duplication, families.as_slice())
}

fn clone_family_ids(report: &serde_json::Value) -> Vec<String> {
    let (_, families) = production_duplication_and_families(report);
    families
        .iter()
        .map(|family| family["id"].as_str().expect("id").to_owned())
        .collect()
}

fn check_clone_families_fixture(
    files: &[(&str, String)],
) -> (Repository, serde_json::Value, Vec<String>) {
    let repository = repo_with_files(files);
    let (report, sarif_ids) = check_json_and_sarif_duplication_ids(&repository);
    (repository, report, sarif_ids)
}

fn three_cart_files(zeta_currency: Option<&str>) -> Vec<(&'static str, String)> {
    let zeta = match zeta_currency {
        Some(code) => with_currency(code, CART_TOTAL),
        None => CART_TOTAL.to_owned(),
    };
    vec![
        ("src/zeta.ts", zeta),
        ("src/mid.ts", with_currency("EUR", ORDER_TOTAL_RENAMED)),
        ("src/alpha.ts", CART_TOTAL.to_owned()),
    ]
}

#[test]
fn three_plus_copies_cluster_into_worst_first_clone_families_across_formats_with_stable_ids() {
    let mut files = three_cart_files(None);
    files.extend([
        ("src/area_c.ts", AREA_OF_75_TOKENS.to_owned()),
        ("src/area_a.ts", AREA_OF_75_TOKENS.to_owned()),
        ("src/area_b.ts", AREA_OF_75_TOKENS.to_owned()),
    ]);
    let (repository, report, sarif_ids) = check_clone_families_fixture(&files);
    let toon_output = repository.codeint(&["check"]);
    let markdown_output = repository.codeint(&["check", "--format", "markdown"]);
    assert_success(&toon_output);
    assert_success(&markdown_output);

    let (duplication, families) = production_duplication_and_families(&report);
    let verbosity = &report["source_sets"]["production"]["verbosity"];
    assert_eq!(duplication["clone_lines"], 57);
    assert_eq!(duplication["ratio"], 0.9828);
    assert!(verbosity.get("clone_lines").is_none());
    assert_eq!(verbosity["verbose_lines"], 0);
    assert_eq!(verbosity["ratio"], 0.0);
    assert_eq!(duplication["reference_range"]["low"], 0.02);
    assert_eq!(duplication["reference_range"]["high"], 0.329);

    assert_eq!(families.len(), 2);
    assert_eq!(families[0]["duplicated_lines"], 30);
    assert_eq!(families[1]["duplicated_lines"], 27);
    assert_eq!(
        family_location_ranges(&families[0]),
        [
            ("src/area_a.ts", 1, 10),
            ("src/area_b.ts", 1, 10),
            ("src/area_c.ts", 1, 10),
        ]
    );
    assert_eq!(
        family_location_ranges(&families[1]),
        [
            ("src/alpha.ts", 1, 9),
            ("src/mid.ts", 2, 10),
            ("src/zeta.ts", 1, 9),
        ]
    );
    let initial_ids = clone_family_ids(&report);
    assert_eq!(sarif_ids, initial_ids);

    let toon_duplication = production_section(&toon_output, "duplication");
    assert!(
        toon_duplication.contains("clone_families[2]:")
            && toon_duplication.contains("duplicated_lines: 30")
            && toon_duplication.contains("duplicated_lines: 27"),
        "unexpected TOON duplication section:\n{toon_duplication}"
    );

    let markdown = stdout(&markdown_output);
    assert!(
        markdown.contains("### Clone families\n\n")
            && markdown.contains(
                "- 30 duplicated lines across 3 locations (1 Clone group): `src/area_a.ts:1-10`, `src/area_b.ts:1-10`, `src/area_c.ts:1-10`"
            )
            && markdown.contains(
                "- 27 duplicated lines across 3 locations (1 Clone group): `src/alpha.ts:1-9`, `src/mid.ts:2-10`, `src/zeta.ts:1-9`"
            ),
        "unexpected Markdown:\n{markdown}"
    );

    repository.write(
        "src/zeta.ts",
        &format!("export function marker() {{ return 1 }}\n\n{CART_TOTAL}"),
    );
    let (shifted_report, _) = check_json_and_sarif_duplication_ids(&repository);
    assert_eq!(clone_family_ids(&shifted_report), initial_ids);
}

#[test]
fn overlapping_exact_clone_groups_across_three_files_collapse_into_one_clone_family_without_double_counting()
 {
    let (_, report, sarif_ids) = check_clone_families_fixture(&three_cart_files(Some("USD")));
    let (duplication, families) = production_duplication_and_families(&report);
    assert_eq!(duplication["clone_lines"], 29);
    assert_eq!(
        duplication["clone_groups"].as_array().map(Vec::len),
        Some(2)
    );
    assert_eq!(families.len(), 1);
    assert_eq!(families[0]["duplicated_lines"], 29);
    assert_eq!(
        families[0]["clone_group_ids"].as_array().map(Vec::len),
        Some(2)
    );
    assert_eq!(
        family_location_ranges(&families[0]),
        [
            ("src/alpha.ts", 1, 9),
            ("src/mid.ts", 1, 10),
            ("src/zeta.ts", 1, 10),
        ]
    );
    assert_eq!(sarif_ids, clone_family_ids(&report));
}

fn write_near_clone_config(repository: &Repository, min_similarity: f64) {
    repository.write(
        "codeint.json",
        &format!(
            r#"{{ "duplication": {{ "near_clones": true, "min_similarity": {min_similarity} }} }}"#
        ),
    );
}

fn with_inserted_statement(source: &str, after: &str, statement: &str) -> String {
    source.replacen(after, &format!("{after}{statement}"), 1)
}

#[test]
fn near_clone_detection_catches_one_line_edit_when_enabled_preserves_verbosity_and_clusters_families()
 {
    let edited = with_inserted_statement(
        CART_TOTAL,
        "  let sum = 0;\n",
        "  console.log(items.length);\n",
    );
    let second_edited = with_inserted_statement(
        ORDER_TOTAL_RENAMED,
        "  let result = 100;\n",
        "  console.log(lines.length);\n",
    );
    let repository = repo_with_files(&[
        ("src/cart.ts", CART_TOTAL.to_owned()),
        ("src/edited.ts", edited),
        ("src/other.ts", AREA_OF_75_TOKENS.to_owned()),
    ]);

    let default_output = repository.codeint(&["check", "--format", "json"]);
    assert_success(&default_output);
    let default_report: serde_json::Value =
        serde_json::from_str(&stdout(&default_output)).expect("JSON parses");
    assert_eq!(
        default_report["source_sets"]["production"]["duplication"]["clone_lines"],
        0
    );
    assert!(
        default_report["source_sets"]["production"]["duplication"]
            .get("near_clones")
            .is_none()
    );

    write_near_clone_config(&repository, 0.85);
    let json_out = repository.codeint(&["check", "--format", "json"]);
    let md_out = repository.codeint(&["check", "--format", "markdown"]);
    let sarif_out = repository.codeint(&["check", "--format", "sarif"]);
    assert_success(&json_out);
    assert_success(&md_out);
    assert_success(&sarif_out);

    let report: serde_json::Value = serde_json::from_str(&stdout(&json_out)).expect("JSON parses");
    let dup = &report["source_sets"]["production"]["duplication"];
    let verb = &report["source_sets"]["production"]["verbosity"];
    assert_eq!(dup["near_clones"]["min_similarity"], 0.85);
    assert!(
        dup["reference_range"]
            .as_str()
            .is_some_and(|text| text.contains("near-clone"))
    );
    assert_eq!(dup["clone_lines"], 19);
    assert!(verb.get("clone_lines").is_none());
    assert_eq!(verb["verbose_lines"], 0);
    assert_eq!(verb["reference_range"]["low"], 0.0);
    assert_eq!(verb["reference_range"]["high"], 0.002);

    let groups = dup["clone_groups"].as_array().expect("clone_groups");
    assert_eq!(groups.len(), 1);
    let similarity = groups[0]["similarity"]
        .as_f64()
        .expect("near-clone similarity");
    assert!((0.85..1.0).contains(&similarity));
    let pct = (similarity * 100.0).round() as u64;
    let markdown = stdout(&md_out);
    assert!(
        markdown.contains(&format!("({pct}% similar)")),
        "expected similarity percentage in Markdown:\n{markdown}"
    );
    let sarif = stdout(&sarif_out);
    assert!(
        sarif.contains(&format!("({pct}% similar)")),
        "expected similarity percentage in SARIF:\n{sarif}"
    );

    repository.write("src/third.ts", &second_edited);
    let (family_report, sarif_ids) = check_json_and_sarif_duplication_ids(&repository);
    let (_, families) = production_duplication_and_families(&family_report);
    assert_eq!(families.len(), 1);
    assert_eq!(
        family_location_ranges(&families[0]),
        [
            ("src/cart.ts", 1, 9),
            ("src/edited.ts", 1, 10),
            ("src/third.ts", 1, 10),
        ]
    );
    assert_eq!(sarif_ids, clone_family_ids(&family_report));
}

#[test]
fn invalid_near_clone_min_similarity_stops_check_with_exit_code_2() {
    let repository = repo_with_files(&[("src/main.ts", "export const value = 1;\n".to_owned())]);
    write_near_clone_config(&repository, 0.0);

    let output = repository.codeint(&["check"]);

    assert_operational_error(
        &output,
        "codeint: codeint.json: duplication.min_similarity must be greater than 0 and at most 1, not 0\n\
         Set the value to a ratio greater than 0 and at most 1, such as 0.85.\n",
    );
}

const SISBE_OPERATOR_EXCEPTIONS: &str = include_str!("../fixtures/sisbe_operator_exceptions.txt");

const ORDER_TOTAL_IDENTIFIERS_RENAMED: &str = concat!(
    "export function amount(lines: { cost: number; rebate: number; count: number }[]): number {\n",
    "  let result = 0;\n",
    "  for (const line of lines.filter(Present)) {\n",
    "    if (line.count > 0) {\n",
    "      result += (line.cost - line.rebate) * line.count;\n",
    "    }\n",
    "  }\n",
    "  return Tally.floor(result * 100) / 100;\n",
    "}\n",
);

fn production_duplication_state(repository: &Repository) -> (u64, u64, Vec<serde_json::Value>) {
    let report = json_report(repository);
    let production = &report["source_sets"]["production"];
    let source_lines = production["source_lines"].as_u64().expect("source_lines");
    let clone_lines = production["duplication"]["clone_lines"]
        .as_u64()
        .expect("clone_lines");
    let groups = production["duplication"]["clone_groups"]
        .as_array()
        .expect("clone_groups")
        .clone();
    (source_lines, clone_lines, groups)
}

fn clone_group_for_path<'a>(
    groups: &'a [serde_json::Value],
    path: &str,
) -> Option<&'a serde_json::Value> {
    groups.iter().find(|group| {
        group["locations"]
            .as_array()
            .is_some_and(|locations| locations.iter().any(|location| location["path"] == path))
    })
}

#[test]
fn duplication_config_supports_ignore_thresholds_accepted_clones_and_boilerplate_normalization() {
    let exceptions_path = "src/modules/ops/exceptions/operator.ts";
    let repository = repo_with_files(&[
        (exceptions_path, SISBE_OPERATOR_EXCEPTIONS.to_owned()),
        ("src/cart.ts", CART_TOTAL.to_owned()),
        ("src/order.ts", ORDER_TOTAL_IDENTIFIERS_RENAMED.to_owned()),
    ]);

    let (baseline_source_lines, _, baseline_groups) = production_duplication_state(&repository);
    assert!(
        clone_group_for_path(&baseline_groups, exceptions_path).is_some(),
        "default config should report the Sisbe error-class boilerplate as a clone group"
    );
    let logic_id = clone_group_for_path(&baseline_groups, "src/cart.ts")
        .expect("cart/order logic clone group")["id"]
        .as_str()
        .expect("clone group id")
        .to_owned();

    repository.write(
        "codeint.json",
        r#"{ "duplication": { "normalization": "preserve_literals" } }"#,
    );
    let (_, _, preserve_groups) = production_duplication_state(&repository);
    assert!(
        clone_group_for_path(&preserve_groups, exceptions_path).is_none(),
        "preserve_literals should drop Sisbe error-class boilerplate"
    );
    assert!(
        clone_group_for_path(&preserve_groups, "src/cart.ts").is_some(),
        "preserve_literals should still catch renamed logic clones with matching literals"
    );

    repository.write(
        "codeint.json",
        r#"{ "duplication": { "ignore": ["**/exceptions/*.ts"] } }"#,
    );
    let (ignore_source_lines, _, ignore_groups) = production_duplication_state(&repository);
    assert_eq!(
        ignore_source_lines, baseline_source_lines,
        "duplication.ignore must keep ignored files in other metrics"
    );
    assert_eq!(ignore_groups.len(), 1);
    assert_eq!(ignore_groups[0]["id"], logic_id);

    repository.write(
        "codeint.json",
        &format!(
            r#"{{
  "duplication": {{
    "ignore": ["**/exceptions/*.ts"],
    "accepted_clones": [
      {{ "id": "{logic_id}", "instances": 2, "reason": "Reviewed intentional split" }}
    ]
  }}
}}"#
        ),
    );
    let (_, accepted_clone_lines, accepted_groups) = production_duplication_state(&repository);
    assert_eq!(accepted_clone_lines, 0);
    assert!(accepted_groups.is_empty());

    repository.write("src/third_order.ts", ORDER_TOTAL_RENAMED);
    let (_, _, grew_groups) = production_duplication_state(&repository);
    assert_eq!(
        grew_groups.len(),
        1,
        "adding a third instance must make the accepted Clone group report again"
    );
    assert_eq!(
        grew_groups[0]["locations"]
            .as_array()
            .expect("locations")
            .len(),
        3
    );

    for config in [
        r#"{ "duplication": { "ignore": ["**/exceptions/*.ts"], "min_occurrences": 4 } }"#,
        r#"{ "duplication": { "ignore": ["**/exceptions/*.ts"], "min_lines": 50 } }"#,
        r#"{ "duplication": { "ignore": ["**/exceptions/*.ts"], "min_tokens": 200 } }"#,
    ] {
        repository.write("codeint.json", config);
        let (_, clone_lines, _) = production_duplication_state(&repository);
        assert_eq!(clone_lines, 0, "config={config}");
    }
}

#[test]
fn plugin_host_error_remedies_name_codeint_jsonc_when_active() {
    let repository = Repository::new();
    repository.write("src/app.ts", "export const ok = 1;\n");
    repository.write(
        "codeint.jsonc",
        concat!(
            "{\n",
            "  // missing local plugin\n",
            "  \"plugins\": [\n",
            "    {\n",
            "      \"name\": \"missing-plugin\",\n",
            "      \"path\": \"plugins/missing.wasm\",\n",
            "      \"sha256\": \"0000000000000000000000000000000000000000000000000000000000000000\",\n",
            "    },\n",
            "  ],\n",
            "}\n",
        ),
    );
    repository.commit_all();

    let output = repository.codeint(&["check"]);
    let stderr = String::from_utf8(output.stderr).expect("stderr is UTF-8");
    let remedy_line = stderr.lines().nth(1).unwrap_or_default();

    assert_eq!(output.status.code(), Some(2), "stderr: {stderr}");
    assert_eq!(
        remedy_line,
        "Check that the plugin path in codeint.jsonc points to an existing readable WebAssembly component file."
    );
    assert!(
        !stderr.replace("codeint.jsonc", "").contains("codeint.json"),
        "unexpected codeint.json in stderr: {stderr}"
    );
}

fn sandbox_probe_repo(
    plugin_name: &str,
    wasm_file: &str,
    target_name: &str,
    mut config: serde_json::Value,
    files: &[(&str, &str)],
) -> Repository {
    let repository = Repository::new();
    let wasm = fs::read(wasm_fixtures::wasm_fixture_path(wasm_file))
        .unwrap_or_else(|error| panic!("read {wasm_file}: {error}"));
    repository.write_bytes(target_name, &wasm);
    let digest = codeint_plugin_host::sha256_hex(&codeint_plugin_host::sha256(&wasm));
    config["plugins"] = serde_json::json!([{
        "name": plugin_name,
        "path": target_name,
        "sha256": digest,
    }]);
    repository.write("codeint.json", &config.to_string());
    write_and_commit(&repository, files);
    repository
}

fn write_and_commit(repository: &Repository, files: &[(&str, &str)]) {
    for &(path, contents) in files {
        repository.write(path, contents);
    }
    repository.commit_all();
}

fn check_json_with_exit(
    repository: &Repository,
    args: &[&str],
    expected_exit: i32,
) -> serde_json::Value {
    let output = repository.codeint(args);
    let actual_exit = output.status.code();
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert_eq!(actual_exit, Some(expected_exit), "{args:?}: {stderr}");
    serde_json::from_slice(&output.stdout).expect("parse json report")
}

fn no_imports_repo(
    zones: serde_json::Value,
    budgets: serde_json::Value,
    entry_points: &[&str],
    files: &[(&str, &str)],
) -> Repository {
    let mut config = serde_json::json!({
        "boundaries": {
            "strict_zones": true,
            "zones": zones,
            "rules": []
        },
        "budgets": budgets
    });
    if !entry_points.is_empty() {
        config["entry_points"] = serde_json::json!(entry_points);
    }
    sandbox_probe_repo(
        "no-imports-lang",
        "no_imports_language_plugin.wasm",
        "no_imports.wasm",
        config,
        files,
    )
}

#[test]
fn a_plugin_that_chooses_no_manifests_checks_a_repository_with_a_package_json() {
    let repository = sandbox_probe_repo(
        "cargo-only",
        "cargo_only_workspace_language_plugin.wasm",
        "cargo_only.wasm",
        serde_json::json!({}),
        &[("package.json", "{\"name\":\"root\"}"), ("a.probe", "x\n")],
    );
    check_json_with_exit(&repository, &["check", "--format", "json"], 0);
}

#[test]
fn a_plugin_that_chooses_only_cargo_toml_is_sent_no_package_json() {
    let repository = sandbox_probe_repo(
        "manifest-strict",
        "manifest_strict_profiles_language_plugin.wasm",
        "manifest_strict.wasm",
        serde_json::json!({}),
        &[
            ("package.json", "{\"name\":\"root\"}"),
            ("Cargo.toml", "[package]\nname = \"root\"\n"),
            ("a.probe", "x\n"),
        ],
    );
    check_json_with_exit(&repository, &["check", "--format", "json"], 0);
}

#[test]
fn a_single_profile_only_selection_failure_fails_check() {
    let repository = sandbox_probe_repo(
        "single-only",
        "single_profile_only_language_plugin.wasm",
        "single_only.wasm",
        serde_json::json!({ "framework_profiles": ["alpha"] }),
        &[("a.probe", "x\n")],
    );
    let output = repository.codeint(&["check", "--format", "json"]);
    assert_eq!(output.status.code(), Some(2), "{output:?}");
}

fn folder_import_cycles_report(files: &[(&str, &str)]) -> serde_json::Value {
    let repository = sandbox_probe_repo(
        "folder-import",
        "folder_import_language_plugin.wasm",
        "folder_import.wasm",
        serde_json::json!({}),
        files,
    );
    json_report(&repository)["source_sets"]["production"]["import_cycles"].clone()
}

#[test]
fn folder_import_cycle_reports_only_participating_files_and_no_sibling_links() {
    let import_cycles = folder_import_cycles_report(&[
        ("pkg/alpha/a1.fld", "use pkg/beta\nfn a1()\n"),
        ("pkg/alpha/a2.fld", "fn a2()\n"),
        ("pkg/beta/b1.fld", "use pkg/leaf\nfn b1()\n"),
        ("pkg/beta/b2.fld", "use pkg/alpha\nfn b2()\n"),
        ("pkg/leaf/l1.fld", "fn l1()\n"),
        ("pkg/leaf/l2.fld", "fn l2()\n"),
    ]);
    let findings = import_cycles["findings"]
        .as_array()
        .expect("import_cycles.findings array");

    assert_eq!(import_cycles["modules"], 6);
    assert_eq!(import_cycles["modules_in_import_cycles"], 2);
    assert_eq!(import_cycles["unresolved_imports"]["count"], 0);
    assert_eq!(findings.len(), 1);
    assert_eq!(
        findings[0]["modules"],
        serde_json::json!(["pkg/alpha/a1.fld", "pkg/beta/b2.fld"])
    );
}

#[test]
fn acyclic_multi_file_folder_imports_report_no_import_cycles() {
    let import_cycles = folder_import_cycles_report(&[
        (
            "pkg/app/main.fld",
            "use pkg/left\nuse pkg/right\nfn main()\n",
        ),
        ("pkg/left/l1.fld", "use pkg/shared\nfn l1()\n"),
        ("pkg/left/l2.fld", "fn l2()\n"),
        ("pkg/right/r1.fld", "fn r1()\n"),
        ("pkg/right/r2.fld", "use pkg/shared\nfn r2()\n"),
        ("pkg/shared/s1.fld", "fn s1()\n"),
        ("pkg/shared/s2.fld", "fn s2()\n"),
    ]);

    assert_eq!(import_cycles["modules"], 7);
    assert_eq!(import_cycles["modules_in_import_cycles"], 0);
    assert_eq!(import_cycles["ratio"], 0.0);
    assert_eq!(import_cycles["findings"], serde_json::json!([]));
    assert_eq!(import_cycles["unresolved_imports"]["count"], 0);
}

#[test]
fn mixed_repo_import_totals_and_budgets_count_only_languages_with_imports() {
    let noimp_files: Vec<(String, String)> = (1..=8)
        .map(|index| {
            (
                format!("packages/app/queries/q{index}.noimp"),
                format!("fn query_{index}()\n"),
            )
        })
        .collect();
    let root_manifest = serde_json::json!({
        "name": "totals-root",
        "private": true,
        "workspaces": ["packages/*"],
    })
    .to_string();
    let app_manifest = serde_json::json!({
        "name": "totals-app",
        "main": "src/a.ts",
        "dependencies": { "unused-dep": "^1.0.0" },
    })
    .to_string();
    let mut files: Vec<(&str, &str)> = vec![
        ("package.json", &root_manifest),
        ("packages/app/package.json", &app_manifest),
        (
            "packages/app/src/a.ts",
            "import { b } from './b';\nexport const a = (): number => b();\n",
        ),
        (
            "packages/app/src/b.ts",
            "import { a } from './a';\nexport const b = (): number => a();\n",
        ),
        (
            "packages/app/src/orphan.ts",
            "export const orphan = (): number => 1;\n",
        ),
        ("packages/app/queries/q1_test.noimp", "fn test_query_1()\n"),
    ];
    files.extend(
        noimp_files
            .iter()
            .map(|(path, content)| (path.as_str(), content.as_str())),
    );
    let repository = no_imports_repo(
        serde_json::json!({ "app": { "patterns": ["packages/app/src/**"] } }),
        serde_json::json!({
            "production": {
                "import_cycles": 0.5,
                "orphan_files": 0.25,
                "boundaries": 0.0
            },
            "unused_dependencies": 0.5
        }),
        &[],
        &files,
    );

    let report = check_json_with_exit(&repository, &["check", "--format", "json"], 1);
    assert_eq!(report["files"], 12);
    assert_eq!(report.get("import_metrics_note"), None);

    let prod = &report["source_sets"]["production"];
    assert_eq!(prod["files"], 11);
    assert_eq!(prod["import_cycles"]["modules"], 3);
    assert_eq!(prod["import_cycles"]["modules_in_import_cycles"], 2);
    assert_eq!(prod["import_cycles"]["ratio"], 0.6667);

    let ts_prod = &report["languages"]["typescript-javascript"]["source_sets"]["production"];
    assert_eq!(
        prod["import_cycles"]["modules"],
        ts_prod["import_cycles"]["modules"]
    );
    assert_eq!(
        prod["import_cycles"]["ratio"],
        ts_prod["import_cycles"]["ratio"]
    );

    let packages = prod["packages"].as_array().expect("production packages");
    let app_package = packages
        .iter()
        .find(|package| package["path"] == "packages/app")
        .expect("packages/app entry");
    assert_eq!(app_package["files"], 11);
    assert_eq!(app_package["import_cycles"]["modules_in_import_cycles"], 2);
    assert_eq!(app_package["import_cycles"]["ratio"], 0.6667);

    assert_eq!(prod["orphan_files"]["evaluated_files"], 3);
    assert_eq!(prod["orphan_files"]["orphan_files"], 1);
    assert_eq!(prod["orphan_files"]["ratio"], 0.3333);
    assert_eq!(
        prod["orphan_files"]["ratio"],
        ts_prod["orphan_files"]["ratio"]
    );

    assert_eq!(prod["boundaries"]["ratio"], 0.0);
    assert_eq!(prod["boundaries"]["findings"], serde_json::json!([]));

    assert_eq!(report["dependencies"]["unused_dependencies"]["declared"], 1);
    assert_eq!(report["dependencies"]["unused_dependencies"]["unused"], 1);
    assert_eq!(report["dependencies"]["unused_dependencies"]["ratio"], 1.0);

    let test_set = &report["source_sets"]["test"];
    assert_eq!(test_set["files"], 1);
    assert_eq!(test_set.get("import_cycles"), None);
    assert_eq!(test_set.get("boundaries"), None);
    assert_eq!(test_set.get("orphan_files"), None);

    let over_budget = report["over_budget"].as_array().expect("over_budget array");
    let failed_metrics: Vec<&str> = over_budget
        .iter()
        .map(|entry| entry["metric"].as_str().expect("metric key"))
        .collect();
    assert_eq!(
        failed_metrics,
        vec!["import_cycles", "orphan_files", "unused_dependencies"]
    );

    let diff_report = check_json_with_exit(&repository, &["diff", "HEAD", "--format", "json"], 1);
    assert_eq!(
        diff_report["source_sets"]["production"]["import_cycles"]["head_ratio"],
        0.6667
    );
    assert_eq!(
        diff_report["source_sets"]["production"]["boundaries"]["head_ratio"],
        0.0
    );
}

#[test]
fn no_imports_only_repo_shows_absent_import_totals_and_budgets_do_not_trip() {
    let repository = no_imports_repo(
        serde_json::json!({}),
        serde_json::json!({
            "production": {
                "import_cycles": 0.0,
                "orphan_files": 0.0,
                "boundaries": 0.0
            },
            "unused_dependencies": 0.0,
            "unlisted_dependencies": 0.0,
            "dev_in_production_dependencies": 0.0
        }),
        &["queries/a.noimp"],
        &[
            ("queries/a.noimp", "fn query_a()\n"),
            ("queries/b.noimp", "fn query_b()\n"),
            ("queries/a_test.noimp", "fn test_query_a()\n"),
        ],
    );

    let report = check_json_with_exit(&repository, &["check", "--format", "json"], 0);
    assert_eq!(report["files"], 3);
    assert!(
        report["import_metrics_note"]
            .as_str()
            .is_some_and(|note| note.contains("has no imports")),
        "expected import_metrics_note in report: {report}"
    );
    assert_eq!(report.get("dependencies"), None);
    assert_eq!(report.get("over_budget"), None);
    for source_set in ["production", "test"] {
        let section = &report["source_sets"][source_set];
        assert_eq!(section.get("import_cycles"), None);
        assert_eq!(section.get("orphan_files"), None);
        assert_eq!(section.get("boundaries"), None);
    }
}

fn check_calibrated_reference_ranges(
    files: &[(&str, &str)],
    expected_source: &str,
    expected: &[(&str, f64, f64)],
) -> serde_json::Value {
    let repository = Repository::new();
    write_and_commit(&repository, files);

    let report = check_json_with_exit(&repository, &["check", "--format", "json"], 0);
    let prod = &report["source_sets"]["production"];
    for &(metric, low, high) in expected {
        let rr = &prod[metric]["reference_range"];
        assert_eq!(rr["low"], low, "{metric} reference_range.low");
        assert_eq!(rr["high"], high, "{metric} reference_range.high");
        assert_eq!(
            rr["source"], expected_source,
            "{metric} reference_range.source"
        );
    }
    report
}

#[test]
fn go_check_displays_calibrated_reference_ranges_next_to_go_values() {
    let report = check_calibrated_reference_ranges(
        &[
            ("go.mod", "module example.com/demo\n\ngo 1.24\n"),
            (
                "main.go",
                "package main\n\nfunc classify(x int) int {\n\tif x > 0 {\n\t\treturn 1\n\t}\n\treturn 0\n}\n",
            ),
        ],
        &codeint_model::scan::calibrated_source("100 Go repositories"),
        &[
            ("erosion", 0.304, 0.746),
            ("cognitive_complexity", 0.306, 0.671),
            ("verbosity", 0.000, 0.004),
            ("duplication", 0.034, 0.286),
        ],
    );
    assert_eq!(
        report["source_sets"]["production"]["import_cycles"]["reference_range"],
        serde_json::json!({
            "low": 0.0,
            "high": 0.0,
            "source": "codeint stratified panel of 100 Go repositories, ADR 0035, eval/panels.json, 2026-12-16, commit fa0fa001c651"
        })
    );
}

#[test]
fn sql_check_displays_calibrated_reference_ranges_next_to_sql_values() {
    let report = check_calibrated_reference_ranges(
        &[(
            "queries/orders.sql",
            "CREATE VIEW active_orders AS\nSELECT id, total\nFROM orders\nWHERE status = 'open' AND total > 0;\n",
        )],
        "codeint stratified panel of 77 SQL repositories, ADR 0035, eval/panels.json, 2026-12-16, commit fa0fa001c651",
        &[
            ("erosion", 0.000, 0.918),
            ("cognitive_complexity", 0.000, 0.902),
            ("verbosity", 0.000, 0.000),
            ("duplication", 0.000, 0.955),
        ],
    );
    assert_eq!(
        report["source_sets"]["production"].get("import_cycles"),
        None
    );
}

#[test]
fn typescript_blank_and_invisible_import_specifiers_report_unresolved_without_aborting() {
    let repository = Repository::new();
    repository.write("package.json", r#"{"name":"demo","private":true}"#);
    repository.write(
        "src/ws.ts",
        concat!(
            "import a from \" \";\n",
            "import b from \"\u{00a0}\";\n",
            "import c from \"\u{200B}\";\n",
            "require(\" /x\");\n",
            "export const used = [a, b, c];\n",
        ),
    );
    repository.commit_all();

    let output = repository.codeint(&["check", "--format", "json"]);
    assert_success(&output);
    let report: serde_json::Value =
        serde_json::from_str(&stdout(&output)).expect("parse check JSON report");
    let unresolved = &report["source_sets"]["production"]["import_cycles"]["unresolved_imports"];
    assert_eq!(unresolved["count"], 4, "report: {report}");
    assert_eq!(
        report.get("dependencies"),
        None,
        "blank and invisible specifiers must not emit unlisted dependencies: {report}"
    );
}

#[test]
fn declaration_exports_do_not_hide_workspace_runtime_imports_in_check_trace_or_impact() {
    let measure_layout = |label: &str, exports: serde_json::Value| {
        let repository = Repository::new();
        let root_manifest = serde_json::json!({
            "name": "root",
            "type": "module",
            "main": "./src/index.js",
            "workspaces": ["packages/*"],
        })
        .to_string();
        let local_manifest = serde_json::json!({
            "name": "local-pkg",
            "type": "module",
            "exports": exports,
        })
        .to_string();
        repository.write("package.json", &root_manifest);
        repository.write(
            "src/index.js",
            "import { value } from 'local-pkg'; export function main() { return value; }\n",
        );
        repository.write("packages/local/package.json", &local_manifest);
        repository.write(
            "packages/local/index.d.ts",
            "export declare const value: number;\n",
        );
        repository.write(
            "packages/local/src/index.js",
            "import { main } from '../../../src/index.js'; export const value = main;\n",
        );
        repository.git(&["add", "."]);

        let check_output = repository.codeint(&["check", "--format", "json"]);
        assert_success(&check_output);
        let check_json: serde_json::Value =
            serde_json::from_slice(&check_output.stdout).expect("check JSON");
        let cycles = check_json["source_sets"]["production"]["import_cycles"].clone();
        assert_eq!(cycles["modules_in_import_cycles"], 2, "{label}: {cycles}");
        assert_eq!(cycles["modules"], 2, "{label}: {cycles}");
        assert_eq!(
            cycles["unresolved_imports"]["count"], 0,
            "{label}: {cycles}"
        );
        assert_eq!(
            cycles["findings"][0]["modules"],
            serde_json::json!(["packages/local/src/index.js", "src/index.js"]),
            "{label}: {cycles}"
        );

        let trace_output = repository.codeint(&[
            "trace",
            "src/index.js",
            "packages/local/src/index.js",
            "--format",
            "json",
        ]);
        assert_success(&trace_output);
        let trace_json: serde_json::Value =
            serde_json::from_slice(&trace_output.stdout).expect("trace JSON");
        assert_eq!(trace_json["connected"], true, "{label}: {trace_json}");
        assert_eq!(trace_json["shortest_distance"], 1, "{label}: {trace_json}");
        assert_eq!(
            trace_json["paths"],
            serde_json::json!([["src/index.js", "packages/local/src/index.js"]]),
            "{label}: {trace_json}"
        );

        let impact_output =
            repository.codeint(&["impact", "packages/local/src/index.js", "--format", "json"]);
        assert_success(&impact_output);
        let impact_json: serde_json::Value =
            serde_json::from_slice(&impact_output.stdout).expect("impact JSON");
        assert_eq!(
            impact_json["summary"]["direct_dependents"], 1,
            "{label}: {impact_json}"
        );
        assert_eq!(
            impact_json["production"]["direct"][0]["path"], "src/index.js",
            "{label}: {impact_json}"
        );

        (cycles, trace_json, impact_json)
    };

    let with_types = measure_layout(
        "with_types_export",
        serde_json::json!({ "types": "./index.d.ts", "import": "./src/index.js" }),
    );
    let without_types = measure_layout(
        "without_types_export",
        serde_json::json!({ "import": "./src/index.js" }),
    );
    assert_eq!(with_types, without_types);
}

#[cfg(unix)]
#[test]
fn contained_dart_symlink_resolves_imports_cycles_orphans_without_duplication_and_reports_invalid_symlinks()
 {
    let outside = tempfile::tempdir().expect("create outside dir");
    fs::write(
        outside.path().join("outside.dart"),
        "int outsideVal() => 9;\n",
    )
    .expect("write outside dart file");

    let repo = Repository::new();
    repo.write(
        "shared/wire_enum.dart",
        concat!(
            "enum WireKind { alpha, beta, gamma }\n",
            "\n",
            "String describeWire(WireKind kind) {\n",
            "  switch (kind) {\n",
            "    case WireKind.alpha:\n",
            "      return 'alpha';\n",
            "    case WireKind.beta:\n",
            "      return 'beta';\n",
            "    case WireKind.gamma:\n",
            "      return 'gamma';\n",
            "  }\n",
            "}\n",
        ),
    );
    repo.write(
        "dart/packages/assistant_dashboards_sdk/pubspec.yaml",
        "name: assistant_dashboards_sdk\nenvironment:\n  sdk: '>=3.0.0 <4.0.0'\n",
    );
    repo.write(
        "dart/packages/assistant_dashboards_sdk/lib/assistant_dashboards_sdk.dart",
        "export 'src/client.dart';\n",
    );
    repo.write(
        "dart/packages/assistant_dashboards_sdk/lib/src/client.dart",
        concat!(
            "import 'wire_enum.dart';\n",
            "\n",
            "String labelWire(WireKind kind) {\n",
            "  return describeWire(kind);\n",
            "}\n",
        ),
    );
    std::os::unix::fs::symlink(
        "../../../../../shared/wire_enum.dart",
        repo.path()
            .join("dart/packages/assistant_dashboards_sdk/lib/src/wire_enum.dart"),
    )
    .expect("create contained dart symlink");
    repo.commit_all();

    let run_check_json = |repo: &Repository| -> serde_json::Value {
        let out = repo.codeint(&["check", "--format", "json"]);
        assert_success(&out);
        serde_json::from_slice(&out.stdout).expect("check JSON")
    };

    let check_json = run_check_json(&repo);
    assert_eq!(check_json["files"], 3, "{check_json}");
    let prod = &check_json["source_sets"]["production"];
    assert_eq!(prod["duplication"]["ratio"], 0.0, "{check_json}");
    assert_eq!(
        prod["import_cycles"]["unresolved_imports"]["count"], 0,
        "{check_json}"
    );
    assert_eq!(prod["orphan_files"]["orphan_files"], 0, "{check_json}");
    assert!(check_json.get("file_diagnostics").is_none(), "{check_json}");

    repo.write(
        "shared/wire_enum.dart",
        concat!(
            "import '../dart/packages/assistant_dashboards_sdk/lib/src/client.dart';\n",
            "enum WireKind { alpha, beta, gamma }\n",
            "String describeWire(WireKind kind) => kind.name;\n",
            "String roundTrip() => labelWire(WireKind.alpha);\n",
        ),
    );
    let sdk_src = repo
        .path()
        .join("dart/packages/assistant_dashboards_sdk/lib/src");
    let outside_dart = outside.path().join("outside.dart");
    for (target, name) in [
        (outside_dart.as_path(), "escaped.dart"),
        (Path::new("missing.dart"), "broken.dart"),
        (Path::new("loop_b.dart"), "loop_a.dart"),
        (Path::new("loop_a.dart"), "loop_b.dart"),
    ] {
        std::os::unix::fs::symlink(target, sdk_src.join(name)).expect("create invalid symlink");
    }
    repo.commit_all();

    let cycle_json = run_check_json(&repo);
    assert_eq!(cycle_json["files"], 3, "{cycle_json}");
    let cycle_prod = &cycle_json["source_sets"]["production"];
    assert_eq!(
        cycle_prod["import_cycles"]["unresolved_imports"]["count"], 0,
        "{cycle_json}"
    );
    assert_eq!(
        cycle_prod["import_cycles"]["findings"][0]["modules"],
        serde_json::json!([
            "dart/packages/assistant_dashboards_sdk/lib/src/client.dart",
            "shared/wire_enum.dart"
        ]),
        "{cycle_json}"
    );
    let diag_pairs: Vec<(&str, &str)> = cycle_json["file_diagnostics"]
        .as_array()
        .expect("file_diagnostics for invalid symlinks")
        .iter()
        .map(|row| (row["path"].as_str().unwrap(), row["kind"].as_str().unwrap()))
        .collect();
    assert_eq!(
        diag_pairs,
        vec![
            (
                "dart/packages/assistant_dashboards_sdk/lib/src/broken.dart",
                "symlink-broken"
            ),
            (
                "dart/packages/assistant_dashboards_sdk/lib/src/escaped.dart",
                "symlink-escaped"
            ),
            (
                "dart/packages/assistant_dashboards_sdk/lib/src/loop_a.dart",
                "symlink-loop"
            ),
            (
                "dart/packages/assistant_dashboards_sdk/lib/src/loop_b.dart",
                "symlink-loop"
            ),
        ],
        "{cycle_json}"
    );

    let diff_out = repo.codeint(&["diff", "HEAD~1", "--format", "json"]);
    assert_eq!(
        diff_out.status.code(),
        Some(1),
        "expected regression exit code 1: {}",
        String::from_utf8_lossy(&diff_out.stderr)
    );
    let diff_json: serde_json::Value = serde_json::from_slice(&diff_out.stdout).expect("diff JSON");
    let diff_prod = &diff_json["source_sets"]["production"];
    assert_eq!(
        (
            &diff_prod["orphan_files"]["base_ratio"],
            &diff_prod["orphan_files"]["head_ratio"],
            &diff_prod["import_cycles"]["base_ratio"],
        ),
        (
            &serde_json::json!(0.0),
            &serde_json::json!(0.0),
            &serde_json::json!(0.0),
        ),
        "{diff_json}"
    );
    assert!(
        diff_prod["import_cycles"]["head_ratio"]
            .as_f64()
            .expect("head import_cycles")
            > 0.0,
        "{diff_json}"
    );
}

#[test]
fn check_dispatches_and_lowers_uppercase_and_mixed_case_extensions_across_built_ins() {
    for descriptor in codeint_plugin_host::built_in_language_descriptors() {
        for extension in &descriptor.extensions {
            assert_eq!(
                extension,
                &extension.to_ascii_lowercase(),
                "plugin {} must keep lowercase extension declarations",
                descriptor.name
            );
        }
    }

    let repo = Repository::new();
    repo.write(
        "src/App.TS",
        "export function sign(v: number): string {\n  if (v < 0) {\n    return \"neg\";\n  } else {\n    return \"pos\";\n  }\n}\n",
    );
    repo.write(
        "src/Lib.RS",
        "pub fn sign(v: i32) -> &'static str {\n    if v < 0 {\n        return \"neg\";\n    } else {\n        return \"pos\";\n    }\n}\n",
    );
    repo.write("styles/App.Css", ".btn {\n  color: #fff !important;\n}\n");
    repo.write(
        "scripts/Run.SH",
        "#!/usr/bin/env bash\nset -euo pipefail\necho ok\n",
    );
    repo.commit_all();

    let output = repo.codeint(&["check", "--format", "json", "--all"]);
    assert_success(&output);
    let report: serde_json::Value =
        serde_json::from_slice(&output.stdout).expect("valid check json");
    assert_eq!(report["files"].as_u64(), Some(4), "{report}");
    assert!(
        report.get("skipped").is_none(),
        "expected no skipped files for uppercase extensions: {report}"
    );
    let finding_paths: BTreeSet<&str> =
        report["source_sets"]["production"]["verbosity"]["findings"]
            .as_array()
            .expect("verbosity findings")
            .iter()
            .filter_map(|finding| finding["path"].as_str())
            .collect();
    assert!(
        finding_paths.contains("src/App.TS")
            && finding_paths.contains("src/Lib.RS")
            && finding_paths.contains("styles/App.Css"),
        "expected findings preserving original uppercase extension paths, got: {finding_paths:?}"
    );
}
