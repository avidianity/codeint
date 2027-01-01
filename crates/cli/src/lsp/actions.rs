use std::path::Path;

use codeint_model::SuppressionKind;
use codeint_report::{LspFinding, LspSeverity};
use serde_json::{Value, json};

const REFERENCE_BASE_URL: &str = "https://github.com/avidianity/codeint/blob/main/";

pub(super) fn diagnostic_to_json(finding: &LspFinding, source_text: Option<&str>) -> Value {
    let range = finding_range(finding, source_text);
    let severity = match finding.severity {
        LspSeverity::Error => 1,
        LspSeverity::Warning => 2,
        LspSeverity::Information => 3,
    };
    let href = format!("{REFERENCE_BASE_URL}{}", finding.reference_anchor);
    json!({
        "range": range,
        "severity": severity,
        "code": finding.code,
        "codeDescription": { "href": href },
        "source": "codeint",
        "message": finding.message,
    })
}

pub(super) fn finding_range(finding: &LspFinding, source_text: Option<&str>) -> Value {
    let start_line = finding.start_line.saturating_sub(1);
    let end_line = finding.end_line.max(finding.start_line).saturating_sub(1);
    let end_char = source_text
        .and_then(|text| text.lines().nth(end_line as usize))
        .map(|line| line.encode_utf16().count() as u32)
        .unwrap_or(0);
    json!({
        "start": { "line": start_line, "character": 0 },
        "end": { "line": end_line, "character": end_char },
    })
}

pub(super) fn build_hover(findings: &[&LspFinding], source_text: Option<&str>) -> Option<Value> {
    if findings.is_empty() {
        return None;
    }
    let sections: Vec<String> = findings.iter().copied().map(format_hover_section).collect();
    let range = finding_range(findings[0], source_text);
    Some(json!({
        "contents": {
            "kind": "markdown",
            "value": sections.join("\n\n---\n\n"),
        },
        "range": range,
    }))
}

fn format_hover_section(finding: &LspFinding) -> String {
    let url = format!("{REFERENCE_BASE_URL}{}", finding.reference_anchor);
    let mut parts = vec![format!(
        "**codeint: {}** (`{}`)",
        finding.metric_name, finding.code
    )];
    if !finding.metric_description.is_empty() {
        parts.push(finding.metric_description.clone());
    }
    if !finding.metric_help.is_empty() {
        parts.push(finding.metric_help.clone());
    }
    parts.push(format!("Reference: [{}]({url})", finding.reference_anchor));
    parts.join("\n\n")
}

pub(super) fn build_code_actions(
    uri: &str,
    path: &Path,
    source_text: Option<&str>,
    findings: &[&LspFinding],
    require_reason: bool,
) -> Vec<Value> {
    let mut actions = Vec::new();
    for finding in findings {
        let Some(suppression) = &finding.suppression else {
            continue;
        };
        let (insert_line, indent, directive_prefix) = match suppression.kind {
            SuppressionKind::NextLine => {
                let line_index = finding.start_line.saturating_sub(1);
                let indent = leading_whitespace_on_line(source_text, line_index as usize);
                (line_index, indent, "codeint-ignore-next-line")
            }
            SuppressionKind::File => {
                let line_index = file_suppression_insert_line(source_text);
                (line_index, "", "codeint-ignore-file")
            }
        };
        let reason_suffix = if require_reason { " -- reason" } else { "" };
        let directive = format!("{directive_prefix} {}{reason_suffix}", suppression.target);
        let Some(comment) =
            format_comment_for_file(path, source_text, insert_line as usize, &directive)
        else {
            continue;
        };
        let new_text = format!("{indent}{comment}\n");
        let title = match suppression.kind {
            SuppressionKind::NextLine => {
                format!(
                    "Suppress `{}` on this line with codeint-ignore-next-line",
                    suppression.target
                )
            }
            SuppressionKind::File => {
                format!(
                    "Suppress `{}` in this file with codeint-ignore-file",
                    suppression.target
                )
            }
        };
        let diagnostic = diagnostic_to_json(finding, source_text);
        actions.push(json!({
            "title": title,
            "kind": "quickfix",
            "diagnostics": [diagnostic],
            "edit": {
                "changes": {
                    uri: [{
                        "range": {
                            "start": { "line": insert_line, "character": 0 },
                            "end": { "line": insert_line, "character": 0 }
                        },
                        "newText": new_text
                    }]
                }
            }
        }));
    }
    actions
}

fn leading_whitespace_on_line(source_text: Option<&str>, line_index: usize) -> &str {
    let Some(line) = source_text.and_then(|text| text.lines().nth(line_index)) else {
        return "";
    };
    let indent_len = line
        .bytes()
        .take_while(|byte| *byte == b' ' || *byte == b'\t')
        .count();
    &line[..indent_len]
}

fn file_suppression_insert_line(source_text: Option<&str>) -> u32 {
    let Some(first_line) = source_text.and_then(|text| text.lines().next()) else {
        return 0;
    };
    let trimmed = first_line.trim_start();
    if trimmed.starts_with("#!") || trimmed.starts_with("<?php") {
        1
    } else {
        0
    }
}

fn format_comment_for_file(
    path: &Path,
    source_text: Option<&str>,
    target_line: usize,
    directive: &str,
) -> Option<String> {
    let ext = path
        .extension()
        .and_then(|ext| ext.to_str())
        .map(|ext| ext.to_ascii_lowercase());
    match ext.as_deref() {
        Some(
            "ts" | "tsx" | "mts" | "cts" | "js" | "jsx" | "mjs" | "cjs" | "rs" | "go" | "dart"
            | "php" | "cs",
        ) => Some(format!("// {directive}")),
        Some("py" | "pyi" | "sh" | "bash" | "zsh" | "ps1" | "psm1") => {
            Some(format!("# {directive}"))
        }
        Some("sql") => Some(format!("-- {directive}")),
        Some("bat" | "cmd") => Some(format!("REM {directive}")),
        Some("css" | "scss" | "less") => Some(format!("/* {directive} */")),
        Some("vue" | "svelte" | "astro") => {
            if is_inside_script_block(source_text, target_line) {
                Some(format!("// {directive}"))
            } else {
                Some(format!("<!-- {directive} -->"))
            }
        }
        _ => None,
    }
}

fn is_inside_script_block(source_text: Option<&str>, target_line: usize) -> bool {
    let Some(source) = source_text else {
        return false;
    };
    let mut in_script = false;
    for (index, line) in source.lines().enumerate() {
        if index >= target_line {
            break;
        }
        let lower = line.to_ascii_lowercase();
        if lower.contains("<script") && !lower.contains("</script>") {
            in_script = true;
        } else if lower.contains("</script>") {
            in_script = false;
        }
    }
    in_script
}

#[cfg(test)]
mod tests {
    use codeint_report::LspSuppressionTarget;

    use super::*;

    fn sample_file_finding(path: &str, target: &str) -> LspFinding {
        LspFinding {
            path: path.to_owned(),
            start_line: 1,
            end_line: 1,
            severity: LspSeverity::Warning,
            code: target.to_owned(),
            metric_name: target.to_owned(),
            metric_description: String::new(),
            metric_help: String::new(),
            reference_anchor: "docs/reference.md".to_owned(),
            message: format!("finding in {path}"),
            suppression: Some(LspSuppressionTarget {
                kind: SuppressionKind::File,
                target: target.to_owned(),
            }),
        }
    }

    #[test]
    fn formats_comments_for_each_language_family() {
        assert_eq!(
            format_comment_for_file(
                Path::new("a.ts"),
                None,
                0,
                "codeint-ignore-next-line erosion"
            )
            .as_deref(),
            Some("// codeint-ignore-next-line erosion")
        );
        assert_eq!(
            format_comment_for_file(
                Path::new("a.rs"),
                None,
                0,
                "codeint-ignore-next-line erosion"
            )
            .as_deref(),
            Some("// codeint-ignore-next-line erosion")
        );
        assert_eq!(
            format_comment_for_file(
                Path::new("a.py"),
                None,
                0,
                "codeint-ignore-next-line erosion"
            )
            .as_deref(),
            Some("# codeint-ignore-next-line erosion")
        );
        assert_eq!(
            format_comment_for_file(
                Path::new("a.sh"),
                None,
                0,
                "codeint-ignore-next-line erosion"
            )
            .as_deref(),
            Some("# codeint-ignore-next-line erosion")
        );
        assert_eq!(
            format_comment_for_file(
                Path::new("a.ps1"),
                None,
                0,
                "codeint-ignore-next-line invoke-expression"
            )
            .as_deref(),
            Some("# codeint-ignore-next-line invoke-expression")
        );
        assert_eq!(
            format_comment_for_file(
                Path::new("App.PSM1"),
                None,
                0,
                "codeint-ignore-file erosion"
            )
            .as_deref(),
            Some("# codeint-ignore-file erosion")
        );
        assert_eq!(
            format_comment_for_file(
                Path::new("a.sql"),
                None,
                0,
                "codeint-ignore-next-line select-star"
            )
            .as_deref(),
            Some("-- codeint-ignore-next-line select-star")
        );
        assert_eq!(
            format_comment_for_file(
                Path::new("a.bat"),
                None,
                0,
                "codeint-ignore-next-line missing-setlocal"
            )
            .as_deref(),
            Some("REM codeint-ignore-next-line missing-setlocal")
        );
        assert_eq!(
            format_comment_for_file(Path::new("A.CMD"), None, 0, "codeint-ignore-file verbosity")
                .as_deref(),
            Some("REM codeint-ignore-file verbosity")
        );
        assert_eq!(
            format_comment_for_file(Path::new("a.css"), None, 0, "codeint-ignore-file important")
                .as_deref(),
            Some("/* codeint-ignore-file important */")
        );
        assert_eq!(
            format_comment_for_file(
                Path::new("a.less"),
                None,
                0,
                "codeint-ignore-file important"
            )
            .as_deref(),
            Some("/* codeint-ignore-file important */")
        );
        let vue = "<template><div /></template>\n<script setup>\nconst x = 1;\n</script>\n";
        assert_eq!(
            format_comment_for_file(
                Path::new("App.vue"),
                Some(vue),
                0,
                "codeint-ignore-file erosion"
            )
            .as_deref(),
            Some("<!-- codeint-ignore-file erosion -->")
        );
        assert_eq!(
            format_comment_for_file(
                Path::new("App.vue"),
                Some(vue),
                2,
                "codeint-ignore-next-line erosion"
            )
            .as_deref(),
            Some("// codeint-ignore-next-line erosion")
        );
        for unsupported in [
            "package.json",
            "composer.json",
            "tsconfig.jsonc",
            "pubspec.yaml",
            "pubspec.yml",
            "Cargo.toml",
            "pyproject.toml",
            "go.mod",
            "App.csproj",
            "App.psd1",
            "Makefile",
        ] {
            assert_eq!(
                format_comment_for_file(
                    Path::new(unsupported),
                    None,
                    0,
                    "codeint-ignore-file unused_dependencies"
                ),
                None,
                "expected no comment syntax for {unsupported}"
            );
        }
    }

    #[test]
    fn build_code_actions_skips_manifests_and_emits_for_source_languages() {
        for manifest in [
            "package.json",
            "pubspec.yaml",
            "Cargo.toml",
            "App.csproj",
            "go.mod",
            "pyproject.toml",
        ] {
            let finding = sample_file_finding(manifest, "unused_dependencies");
            let uri = format!("file:///{manifest}");
            let actions = build_code_actions(&uri, Path::new(manifest), None, &[&finding], false);
            assert!(
                actions.is_empty(),
                "expected no suppression quickfix for {manifest}"
            );
        }

        let cases = [
            ("src/app.ts", "// codeint-ignore-file erosion\n"),
            ("src/lib.rs", "// codeint-ignore-file erosion\n"),
            ("src/app.py", "# codeint-ignore-file erosion\n"),
            ("scripts/deploy.ps1", "# codeint-ignore-file erosion\n"),
            ("db/query.sql", "-- codeint-ignore-file erosion\n"),
            ("scripts/deploy.bat", "REM codeint-ignore-file erosion\n"),
            ("scripts/build.cmd", "REM codeint-ignore-file erosion\n"),
            ("styles/app.css", "/* codeint-ignore-file erosion */\n"),
            ("src/App.vue", "<!-- codeint-ignore-file erosion -->\n"),
        ];
        for (file, expected_text) in cases {
            let finding = sample_file_finding(file, "erosion");
            let uri = format!("file:///{file}");
            let actions = build_code_actions(&uri, Path::new(file), None, &[&finding], false);
            assert_eq!(actions.len(), 1, "expected 1 quickfix for {file}");
            let new_text = actions[0]["edit"]["changes"][&uri][0]["newText"]
                .as_str()
                .expect("newText string");
            assert_eq!(new_text, expected_text);
        }
    }
}
