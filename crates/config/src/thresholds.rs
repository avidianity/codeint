use std::num::NonZeroU32;

use codeint_model::RepoPath;
use globset::GlobMatcher;
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

use crate::config_error::{
    ConfigFileKind, ConfigurationFileError, KeyPath, KeySegment, compile_glob,
};

pub const DEFAULT_FUNCTION_SIZE_MAX_SOURCE_LINES: u32 = 60;
pub const DEFAULT_MAX_CRAP: f64 = 30.0;
const MAX_CRAP_LIMIT: f64 = 1_000_000.0;

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct FunctionSizeConfig {
    pub max_source_lines: Option<NonZeroU32>,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct CrapConfig {
    pub max_crap: f64,
}

impl Default for CrapConfig {
    fn default() -> CrapConfig {
        CrapConfig {
            max_crap: DEFAULT_MAX_CRAP,
        }
    }
}

pub(crate) fn validate_crap_limit(
    key: &KeyPath,
    value: f64,
) -> Result<f64, ConfigurationFileError> {
    if value.is_finite() && value > 0.0 && value <= MAX_CRAP_LIMIT {
        Ok(value)
    } else {
        Err(ConfigurationFileError::InvalidCrapLimit {
            file: ConfigFileKind::Json,
            key: key.clone(),
            value,
        })
    }
}

#[derive(Debug, Clone, Deserialize, Serialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub(crate) struct ThresholdOverrideFile {
    #[schemars(description = "Glob of repository-relative file paths this override applies to.")]
    pub(crate) path: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[schemars(
        description = "Optional exact function name; when omitted, applies to every function in matching files."
    )]
    pub(crate) function: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[schemars(
        with = "f64",
        range(max = 1000000),
        extend("exclusiveMinimum" = 0),
        description = "Custom CRAP ceiling for matching functions, in (0, 1000000]."
    )]
    pub(crate) max_crap: Option<f64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[schemars(description = "Optional explanation for this override, shown in reports.")]
    pub(crate) reason: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[schemars(
        with = "u32",
        range(min = 1, max = 1000000),
        description = "Custom Function size limit (maximum source lines per function) for matching functions, from 1 to 1000000."
    )]
    pub(crate) max_source_lines: Option<NonZeroU32>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[schemars(
        with = "u32",
        range(min = 1, max = 1000000),
        description = "Custom Erosion ceiling (maximum cyclomatic complexity before a function is eroded) for matching functions, from 1 to 1000000."
    )]
    pub(crate) max_cyclomatic_complexity: Option<NonZeroU32>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[schemars(
        with = "u32",
        range(min = 1, max = 1000000),
        description = "Custom Cognitive complexity ceiling (maximum cognitive complexity before a function is complex) for matching functions, from 1 to 1000000."
    )]
    pub(crate) max_cognitive_complexity: Option<NonZeroU32>,
}

#[derive(Debug, Clone)]
pub struct ThresholdOverride {
    path: String,
    matcher: GlobMatcher,
    function: Option<String>,
    max_source_lines: Option<NonZeroU32>,
    max_cyclomatic_complexity: Option<NonZeroU32>,
    max_cognitive_complexity: Option<NonZeroU32>,
    max_crap: Option<f64>,
    reason: Option<String>,
}

impl ThresholdOverride {
    pub fn path(&self) -> &str {
        &self.path
    }

    pub fn function(&self) -> Option<&str> {
        self.function.as_deref()
    }

    pub fn max_source_lines(&self) -> Option<NonZeroU32> {
        self.max_source_lines
    }

    pub fn max_cyclomatic_complexity(&self) -> Option<NonZeroU32> {
        self.max_cyclomatic_complexity
    }

    pub fn max_cognitive_complexity(&self) -> Option<NonZeroU32> {
        self.max_cognitive_complexity
    }

    pub fn max_crap(&self) -> Option<f64> {
        self.max_crap
    }

    pub fn reason(&self) -> Option<&str> {
        self.reason.as_deref()
    }

    pub fn matches(&self, path: &RepoPath, function_name: Option<&str>) -> bool {
        if !self.matcher.is_match(path.as_str()) {
            return false;
        }
        self.function
            .as_deref()
            .is_none_or(|expected| function_name == Some(expected))
    }
}

#[derive(Debug, Clone, Default)]
pub struct ThresholdOverrides {
    entries: Vec<ThresholdOverride>,
}

impl ThresholdOverrides {
    pub(crate) fn from_files(
        entries: Vec<ThresholdOverrideFile>,
    ) -> Result<ThresholdOverrides, ConfigurationFileError> {
        let root_key = KeyPath::default().child(KeySegment::Key("threshold_overrides".to_owned()));
        let compiled = entries
            .into_iter()
            .enumerate()
            .map(|(index, entry)| compile_entry(&root_key.child(KeySegment::Index(index)), entry))
            .collect::<Result<Vec<_>, _>>()?;
        Ok(ThresholdOverrides { entries: compiled })
    }

    pub fn entries(&self) -> &[ThresholdOverride] {
        &self.entries
    }

    pub fn is_empty(&self) -> bool {
        self.entries.is_empty()
    }

    pub fn max_source_lines(
        &self,
        path: &RepoPath,
        function_name: Option<&str>,
    ) -> Option<NonZeroU32> {
        self.resolve(path, function_name, ThresholdOverride::max_source_lines)
    }

    pub fn max_cyclomatic_complexity(
        &self,
        path: &RepoPath,
        function_name: Option<&str>,
    ) -> Option<NonZeroU32> {
        self.resolve(
            path,
            function_name,
            ThresholdOverride::max_cyclomatic_complexity,
        )
    }

    pub fn max_cognitive_complexity(
        &self,
        path: &RepoPath,
        function_name: Option<&str>,
    ) -> Option<NonZeroU32> {
        self.resolve(
            path,
            function_name,
            ThresholdOverride::max_cognitive_complexity,
        )
    }

    pub fn max_crap(&self, path: &RepoPath, function_name: Option<&str>) -> Option<f64> {
        self.resolve(path, function_name, ThresholdOverride::max_crap)
    }

    fn resolve<T: Copy>(
        &self,
        path: &RepoPath,
        function_name: Option<&str>,
        pick: impl Fn(&ThresholdOverride) -> Option<T>,
    ) -> Option<T> {
        let mut path_only = None;
        let mut function_specific = None;
        for entry in &self.entries {
            let Some(value) = pick(entry) else {
                continue;
            };
            if !entry.matches(path, function_name) {
                continue;
            }
            if entry.function.is_some() {
                function_specific = Some(value);
            } else {
                path_only = Some(value);
            }
        }
        function_specific.or(path_only)
    }
}

fn compile_entry(
    entry_key: &KeyPath,
    entry: ThresholdOverrideFile,
) -> Result<ThresholdOverride, ConfigurationFileError> {
    let path_key = entry_key.child(KeySegment::Key("path".to_owned()));
    if entry.path.trim().is_empty() {
        return Err(ConfigurationFileError::EmptyThresholdOverrideField {
            file: ConfigFileKind::Json,
            key: path_key,
        });
    }
    let matcher = compile_glob(&entry.path)
        .map_err(|source| ConfigurationFileError::InvalidGlob {
            file: ConfigFileKind::Json,
            key: path_key,
            source,
        })?
        .compile_matcher();
    if let Some(ref function) = entry.function
        && function.trim().is_empty()
    {
        return Err(ConfigurationFileError::EmptyThresholdOverrideField {
            file: ConfigFileKind::Json,
            key: entry_key.child(KeySegment::Key("function".to_owned())),
        });
    }
    if let Some(ref reason) = entry.reason
        && reason.trim().is_empty()
    {
        return Err(ConfigurationFileError::EmptyThresholdOverrideField {
            file: ConfigFileKind::Json,
            key: entry_key.child(KeySegment::Key("reason".to_owned())),
        });
    }
    let max_crap = validate_override_limits(entry_key, &entry)?;
    Ok(ThresholdOverride {
        path: entry.path,
        matcher,
        function: entry.function,
        max_source_lines: entry.max_source_lines,
        max_cyclomatic_complexity: entry.max_cyclomatic_complexity,
        max_cognitive_complexity: entry.max_cognitive_complexity,
        max_crap,
        reason: entry.reason,
    })
}

fn validate_override_limits(
    entry_key: &KeyPath,
    entry: &ThresholdOverrideFile,
) -> Result<Option<f64>, ConfigurationFileError> {
    let max_crap = entry
        .max_crap
        .map(|value| {
            validate_crap_limit(
                &entry_key.child(KeySegment::Key("max_crap".to_owned())),
                value,
            )
        })
        .transpose()?;
    if entry.max_source_lines.is_none()
        && entry.max_cyclomatic_complexity.is_none()
        && entry.max_cognitive_complexity.is_none()
        && max_crap.is_none()
    {
        return Err(ConfigurationFileError::EmptyThresholdOverrideLimits {
            file: ConfigFileKind::Json,
            key: entry_key.clone(),
        });
    }
    Ok(max_crap)
}

#[cfg(test)]
mod tests {
    use std::num::NonZeroU32;

    use codeint_model::RepoPath;

    use super::{ThresholdOverrideFile, ThresholdOverrides};
    use crate::ConfigurationFileError;

    fn nz(value: u32) -> Option<NonZeroU32> {
        NonZeroU32::new(value)
    }

    #[test]
    fn function_specific_override_beats_path_override_and_last_matching_wins() {
        let overrides = ThresholdOverrides::from_files(vec![
            ThresholdOverrideFile {
                path: "src/parsers/**".to_owned(),
                function: None,
                max_source_lines: nz(100),
                max_cyclomatic_complexity: nz(18),
                max_cognitive_complexity: None,
                max_crap: None,
                reason: None,
            },
            ThresholdOverrideFile {
                path: "src/parsers/sql.ts".to_owned(),
                function: Some("parseSelect".to_owned()),
                max_source_lines: nz(150),
                max_cyclomatic_complexity: None,
                max_cognitive_complexity: nz(30),
                max_crap: None,
                reason: Some("SQL grammar".to_owned()),
            },
            ThresholdOverrideFile {
                path: "src/parsers/**".to_owned(),
                function: None,
                max_source_lines: nz(120),
                max_cyclomatic_complexity: None,
                max_cognitive_complexity: None,
                max_crap: None,
                reason: None,
            },
        ])
        .expect("valid threshold overrides");

        let sql_path = RepoPath::new("src/parsers/sql.ts").expect("valid path");
        assert_eq!(
            overrides.max_source_lines(&sql_path, Some("parseSelect")),
            nz(150)
        );
        assert_eq!(
            overrides.max_source_lines(&sql_path, Some("other")),
            nz(120)
        );
        assert_eq!(
            overrides.max_cyclomatic_complexity(&sql_path, Some("parseSelect")),
            nz(18)
        );
        assert_eq!(
            overrides.max_cognitive_complexity(&sql_path, Some("parseSelect")),
            nz(30)
        );
        assert_eq!(
            overrides.max_cognitive_complexity(&sql_path, Some("other")),
            None
        );
    }

    #[test]
    fn rejects_override_without_any_limit_or_with_empty_fields() {
        let missing_limits = ThresholdOverrides::from_files(vec![ThresholdOverrideFile {
            path: "src/**".to_owned(),
            function: None,
            max_source_lines: None,
            max_cyclomatic_complexity: None,
            max_cognitive_complexity: None,
            max_crap: None,
            reason: None,
        }]);
        assert!(matches!(
            missing_limits,
            Err(ConfigurationFileError::EmptyThresholdOverrideLimits { .. })
        ));

        let empty_path = ThresholdOverrides::from_files(vec![ThresholdOverrideFile {
            path: "   ".to_owned(),
            function: None,
            max_source_lines: nz(80),
            max_cyclomatic_complexity: None,
            max_cognitive_complexity: None,
            max_crap: None,
            reason: None,
        }]);
        assert!(matches!(
            empty_path,
            Err(ConfigurationFileError::EmptyThresholdOverrideField { .. })
        ));
    }
}
