use std::fmt;

use codeint_model::RepoPath;
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

use crate::config_error::{ConfigFileKind, ConfigurationFileError, KeyPath, KeySegment};

#[derive(Debug, Clone, PartialEq, Eq, Deserialize, Serialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct AcceptedTestRemoval {
    #[schemars(
        description = "The repository-relative path of the Test file, as the weakened_tests Finding shows it."
    )]
    pub path: String,
    #[serde(default)]
    #[schemars(
        description = "The exact number of removed test cases that the Finding shows; 0 by default."
    )]
    pub test_cases: usize,
    #[serde(default)]
    #[schemars(
        description = "The exact number of removed assertions that the Finding shows; 0 by default."
    )]
    pub assertions: usize,
    #[schemars(description = "Why the removal is correct; must not be empty.")]
    pub reason: String,
}

impl fmt::Display for AcceptedTestRemoval {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            formatter,
            "{}  {} test {}, {} {}: {}",
            self.path,
            self.test_cases,
            if self.test_cases == 1 {
                "case"
            } else {
                "cases"
            },
            self.assertions,
            if self.assertions == 1 {
                "assertion"
            } else {
                "assertions"
            },
            self.reason
        )
    }
}

pub(crate) fn parse_accepted_test_removals(
    entries: Vec<AcceptedTestRemoval>,
) -> Result<Vec<AcceptedTestRemoval>, ConfigurationFileError> {
    let list_key = KeyPath::nested("diff_checks", "accepted_test_removals");
    let parse = |(index, entry): (usize, AcceptedTestRemoval)| {
        let entry_key = list_key.child(KeySegment::Index(index));
        let field = |name: &str| entry_key.child(KeySegment::Key(name.to_owned()));
        let reason = entry
            .reason
            .split_whitespace()
            .collect::<Vec<_>>()
            .join(" ");
        let invalid = if RepoPath::new(entry.path.as_str()).is_err() {
            Some((field("path"), "must be a repository-relative file path"))
        } else if entry.test_cases == 0 && entry.assertions == 0 {
            Some((
                entry_key.clone(),
                "must set test_cases or assertions to at least 1",
            ))
        } else {
            reason
                .is_empty()
                .then(|| (field("reason"), "must not be empty"))
        };
        match invalid {
            Some((key, problem)) => Err(ConfigurationFileError::InvalidAcceptedTestRemoval {
                file: ConfigFileKind::Json,
                key,
                problem,
            }),
            None => Ok(AcceptedTestRemoval { reason, ..entry }),
        }
    };
    entries.into_iter().enumerate().map(parse).collect()
}
