use std::fmt::Write as _;

use codeint_config::{StateCheckComparison, StateCheckFormat, StateCheckViolation};
use serde::{Deserialize, Serialize};

use crate::{BaseCommit, Head, ReportError, render_text_report};

#[cfg(test)]
mod tests;

pub const STATE_CHECK_SCHEMA_VERSION: u32 = 1;

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct StateCheckBase {
    #[serde(rename = "ref")]
    pub git_ref: String,
    pub merge_base: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum StateCheckHead {
    WorkingTree,
    Commit {
        #[serde(rename = "ref")]
        git_ref: String,
        commit: String,
    },
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct StateCheckReport {
    pub schema_version: u32,
    pub base: StateCheckBase,
    pub head: StateCheckHead,
    pub ratchet_path: String,
    pub baseline_path: String,
    pub passed: bool,
    pub violations: Vec<StateCheckViolation>,
}

impl StateCheckReport {
    pub fn from_comparison(
        base: BaseCommit,
        head: Head,
        ratchet_path: impl Into<String>,
        baseline_path: impl Into<String>,
        comparison: StateCheckComparison,
    ) -> StateCheckReport {
        let head = match head {
            Head::WorkingTree => StateCheckHead::WorkingTree,
            Head::Commit(commit) => StateCheckHead::Commit {
                git_ref: commit.git_ref,
                commit: commit.commit,
            },
        };
        StateCheckReport {
            schema_version: STATE_CHECK_SCHEMA_VERSION,
            base: StateCheckBase {
                git_ref: base.git_ref,
                merge_base: base.merge_base,
            },
            head,
            ratchet_path: ratchet_path.into(),
            baseline_path: baseline_path.into(),
            passed: comparison.passed(),
            violations: comparison.violations,
        }
    }

    pub fn render(&self, format: StateCheckFormat) -> Result<String, ReportError> {
        render_text_report(self, format.into(), StateCheckReport::render_text)
    }

    pub fn failure_messages(&self) -> Vec<String> {
        self.violations.iter().map(ToString::to_string).collect()
    }

    fn render_text(&self) -> String {
        let status = if self.passed { "PASS" } else { "FAIL" };
        let head_line = match &self.head {
            StateCheckHead::WorkingTree => "head: working tree".to_owned(),
            StateCheckHead::Commit { git_ref, commit } => format!("head: {git_ref} ({commit})"),
        };
        let mut out = format!(
            "state check: {status}\nbase: {} (merge-base {})\n{head_line}\nratchet: {}\nbaseline: {}\n",
            self.base.git_ref, self.base.merge_base, self.ratchet_path, self.baseline_path,
        );
        if self.violations.is_empty() {
            let _ = write!(out, "violations: none");
        } else {
            let _ = writeln!(out, "violations ({}):", self.violations.len());
            for violation in &self.violations {
                let _ = writeln!(out, "  - {violation}");
            }
        }
        out.trim_end_matches('\n').to_owned()
    }
}
