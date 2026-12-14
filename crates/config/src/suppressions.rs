use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct SuppressionsConfig {
    pub require_reason: bool,
}

impl SuppressionsConfig {
    pub(crate) fn from_file(file: SuppressionsConfigFile) -> SuppressionsConfig {
        SuppressionsConfig {
            require_reason: file.require_reason.unwrap_or(false),
        }
    }
}

#[derive(Debug, Clone, Copy, Default, Deserialize, Serialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub(crate) struct SuppressionsConfigFile {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[schemars(
        with = "bool",
        description = "When true, every inline suppression comment (codeint-ignore-next-line or codeint-ignore-file) must include a reason after --; a suppression without a reason is not applied and is reported as a stale suppression Finding. False by default."
    )]
    pub(crate) require_reason: Option<bool>,
}

impl SuppressionsConfigFile {
    pub(crate) fn normalized(self) -> SuppressionsConfigFile {
        SuppressionsConfigFile {
            require_reason: self.require_reason.filter(|&enabled| enabled),
        }
    }
}

pub(crate) fn is_suppressions_unset(file: &SuppressionsConfigFile) -> bool {
    file.require_reason.is_none()
}
