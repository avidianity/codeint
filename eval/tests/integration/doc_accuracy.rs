use std::fs;
use std::path::{Path, PathBuf};

use codeint_eval::{AuditCategory, EvaluationSummary};

fn workspace_root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .expect("eval crate lives inside workspace root")
        .to_path_buf()
}

fn load_published_summary() -> EvaluationSummary {
    let path = workspace_root().join("docs/evaluation-summary.json");
    let text = fs::read_to_string(&path).expect("read docs/evaluation-summary.json");
    serde_json::from_str(&text).expect("parse docs/evaluation-summary.json")
}

fn audited_version_tag(summary: &EvaluationSummary) -> String {
    let version = summary
        .codeint_version
        .strip_prefix("codeint ")
        .unwrap_or(&summary.codeint_version);
    format!("v{version}")
}

#[test]
fn verbosity_docs_qualify_accuracy_claims_against_published_audit() {
    let summary = load_published_summary();
    let review = summary
        .audit_review
        .as_ref()
        .expect("published summary includes audit_review");
    let flagged_lines = review
        .categories
        .iter()
        .find(|category| category.category == AuditCategory::FlaggedLines)
        .expect("audit_review includes flagged_lines");

    if flagged_lines.false_positives > 0 {
        for relative in [
            "README.md",
            "docs/guide/philosophy-and-architecture.md",
            "docs/guide/go.md",
        ] {
            let content = fs::read_to_string(workspace_root().join(relative))
                .unwrap_or_else(|error| panic!("read {relative}: {error}"));
            let lower = content.to_ascii_lowercase();
            assert!(
                !lower.contains("zero-false-positive") && !lower.contains("zero false positive"),
                "{relative} makes an unqualified zero-false-positive claim, but docs/evaluation-summary.json records {} false positives in {} reviewed Flagged lines",
                flagged_lines.false_positives,
                flagged_lines.reviewed,
            );
        }
    }

    let readme = fs::read_to_string(workspace_root().join("README.md")).expect("read README.md");
    let version_tag = audited_version_tag(&summary);
    let expected_counts = format!(
        "{} false positives in {} sampled Flagged lines",
        flagged_lines.false_positives, flagged_lines.reviewed
    );
    assert!(
        readme.contains(&expected_counts),
        "README.md must cite `{expected_counts}` from docs/evaluation-summary.json"
    );
    assert!(
        readme.contains(&version_tag),
        "README.md must name the audited version `{version_tag}` alongside the Verbosity accuracy note"
    );
    assert!(
        readme.contains("./docs/evaluation.md#audit-sample"),
        "README.md must link to `./docs/evaluation.md#audit-sample` alongside the Verbosity accuracy note"
    );
}
