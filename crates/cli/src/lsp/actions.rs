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
    let sections: Vec<String> = findings
        .iter()
        .map(|finding| format_hover_section(finding))
        .collect();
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
        let comment = format_comment_for_file(path, source_text, insert_line as usize, &directive);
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
) -> String {
    let ext = path
        .extension()
        .and_then(|ext| ext.to_str())
        .map(|ext| ext.to_ascii_lowercase());
    match ext.as_deref() {
        Some("py" | "pyi" | "sh" | "bash" | "zsh") => format!("# {directive}"),
        Some("sql") => format!("-- {directive}"),
        Some("css" | "scss") => format!("/* {directive} */"),
        Some("vue" | "svelte" | "astro") => {
            if is_inside_script_block(source_text, target_line) {
                format!("// {directive}")
            } else {
                format!("<!-- {directive} -->")
            }
        }
        _ => format!("// {directive}"),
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
    use super::*;

    #[test]
    fn formats_comments_for_each_language_family() {
        assert_eq!(
            format_comment_for_file(
                Path::new("a.ts"),
                None,
                0,
                "codeint-ignore-next-line erosion"
            ),
            "// codeint-ignore-next-line erosion"
        );
        assert_eq!(
            format_comment_for_file(
                Path::new("a.rs"),
                None,
                0,
                "codeint-ignore-next-line erosion"
            ),
            "// codeint-ignore-next-line erosion"
        );
        assert_eq!(
            format_comment_for_file(
                Path::new("a.py"),
                None,
                0,
                "codeint-ignore-next-line erosion"
            ),
            "# codeint-ignore-next-line erosion"
        );
        assert_eq!(
            format_comment_for_file(
                Path::new("a.sh"),
                None,
                0,
                "codeint-ignore-next-line erosion"
            ),
            "# codeint-ignore-next-line erosion"
        );
        assert_eq!(
            format_comment_for_file(
                Path::new("a.sql"),
                None,
                0,
                "codeint-ignore-next-line select-star"
            ),
            "-- codeint-ignore-next-line select-star"
        );
        let vue = "<template><div /></template>\n<script setup>\nconst x = 1;\n</script>\n";
        assert_eq!(
            format_comment_for_file(
                Path::new("App.vue"),
                Some(vue),
                0,
                "codeint-ignore-file erosion"
            ),
            "<!-- codeint-ignore-file erosion -->"
        );
        assert_eq!(
            format_comment_for_file(
                Path::new("App.vue"),
                Some(vue),
                2,
                "codeint-ignore-next-line erosion"
            ),
            "// codeint-ignore-next-line erosion"
        );
    }
}
