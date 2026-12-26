use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

use crate::accepted_test_removals::{AcceptedTestRemoval, parse_accepted_test_removals};
use crate::config_error::ConfigurationFileError;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum DiffCheckRule {
    WeakenedTests,
    AddedSuppressions,
    LoosenedChecks,
    TestOnlyBranches,
}

struct DiffCheckRuleSpec {
    rule: DiffCheckRule,
    key: &'static str,
    label: &'static str,
    description: &'static str,
}

const RULE_SPECS: [DiffCheckRuleSpec; 4] = [
    DiffCheckRuleSpec {
        rule: DiffCheckRule::WeakenedTests,
        key: "weakened_tests",
        label: "Weakened tests",
        description: "Added skip or focus markers, or removed test cases or assertions in Test files.",
    },
    DiffCheckRuleSpec {
        rule: DiffCheckRule::AddedSuppressions,
        key: "added_suppressions",
        label: "Added suppressions",
        description: "Added lint, type-check, compiler, or codeint inline suppression comments.",
    },
    DiffCheckRuleSpec {
        rule: DiffCheckRule::LoosenedChecks,
        key: "loosened_checks",
        label: "Loosened checks",
        description: "Loosened codeint Budgets, Regression limits, ignore lists, Ratchet ceilings, or Baseline entries.",
    },
    DiffCheckRuleSpec {
        rule: DiffCheckRule::TestOnlyBranches,
        key: "test_only_branches",
        label: "Test-only branches",
        description: "Added test-environment runtime branches in Production files.",
    },
];

impl DiffCheckRule {
    pub const ALL: [DiffCheckRule; 4] = [
        DiffCheckRule::WeakenedTests,
        DiffCheckRule::AddedSuppressions,
        DiffCheckRule::LoosenedChecks,
        DiffCheckRule::TestOnlyBranches,
    ];

    const fn spec(self) -> &'static DiffCheckRuleSpec {
        &RULE_SPECS[self as usize]
    }

    pub const fn key(self) -> &'static str {
        self.spec().key
    }

    pub fn from_key(key: &str) -> Option<DiffCheckRule> {
        RULE_SPECS
            .iter()
            .find(|spec| spec.key == key)
            .map(|spec| spec.rule)
    }

    pub const fn label(self) -> &'static str {
        self.spec().label
    }

    pub const fn description(self) -> &'static str {
        self.spec().description
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DiffChecksConfig {
    pub weakened_tests: bool,
    pub added_suppressions: bool,
    pub loosened_checks: bool,
    pub test_only_branches: bool,
    pub accepted_test_removals: Vec<AcceptedTestRemoval>,
}

impl Default for DiffChecksConfig {
    fn default() -> DiffChecksConfig {
        DiffChecksConfig {
            weakened_tests: true,
            added_suppressions: true,
            loosened_checks: true,
            test_only_branches: true,
            accepted_test_removals: Vec::new(),
        }
    }
}

impl DiffChecksConfig {
    pub(crate) fn from_file(
        file: DiffChecksConfigFile,
    ) -> Result<DiffChecksConfig, ConfigurationFileError> {
        Ok(DiffChecksConfig {
            weakened_tests: file.weakened_tests.unwrap_or(true),
            added_suppressions: file.added_suppressions.unwrap_or(true),
            loosened_checks: file.loosened_checks.unwrap_or(true),
            test_only_branches: file.test_only_branches.unwrap_or(true),
            accepted_test_removals: parse_accepted_test_removals(file.accepted_test_removals)?,
        })
    }

    pub fn is_enabled(&self, rule: DiffCheckRule) -> bool {
        match rule {
            DiffCheckRule::WeakenedTests => self.weakened_tests,
            DiffCheckRule::AddedSuppressions => self.added_suppressions,
            DiffCheckRule::LoosenedChecks => self.loosened_checks,
            DiffCheckRule::TestOnlyBranches => self.test_only_branches,
        }
    }

    pub fn any_enabled(&self) -> bool {
        self.weakened_tests
            || self.added_suppressions
            || self.loosened_checks
            || self.test_only_branches
    }
}

#[derive(Debug, Clone, Default, Deserialize, Serialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub(crate) struct DiffChecksConfigFile {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[schemars(
        with = "bool",
        description = "When true, codeint diff reports added skip or focus markers and removed test cases or assertions in Test files. True by default."
    )]
    pub(crate) weakened_tests: Option<bool>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[schemars(
        with = "bool",
        description = "When true, codeint diff reports newly added lint, type-check, compiler, and codeint inline suppression comments. True by default."
    )]
    pub(crate) added_suppressions: Option<bool>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[schemars(
        with = "bool",
        description = "When true, codeint diff reports loosened Budgets, Regression limits, ignore lists, Ratchet ceilings, and Baseline growth. True by default."
    )]
    pub(crate) loosened_checks: Option<bool>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[schemars(
        with = "bool",
        description = "When true, codeint diff reports added test-environment branches (such as NODE_ENV === 'test') in Production files. True by default."
    )]
    pub(crate) test_only_branches: Option<bool>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    #[schemars(
        description = "Deliberate test removals that weakened_tests accepts. An entry works only in the change that adds it, and only when both counts match the removal exactly. Remove old entries at any time."
    )]
    pub(crate) accepted_test_removals: Vec<AcceptedTestRemoval>,
}

impl DiffChecksConfigFile {
    pub(crate) fn normalized(self) -> DiffChecksConfigFile {
        DiffChecksConfigFile {
            weakened_tests: self.weakened_tests.filter(|&enabled| !enabled),
            added_suppressions: self.added_suppressions.filter(|&enabled| !enabled),
            loosened_checks: self.loosened_checks.filter(|&enabled| !enabled),
            test_only_branches: self.test_only_branches.filter(|&enabled| !enabled),
            accepted_test_removals: Vec::new(),
        }
    }
}

pub(crate) fn is_diff_checks_unset(file: &DiffChecksConfigFile) -> bool {
    file.weakened_tests.is_none()
        && file.added_suppressions.is_none()
        && file.loosened_checks.is_none()
        && file.test_only_branches.is_none()
        && file.accepted_test_removals.is_empty()
}
