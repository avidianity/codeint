use std::num::NonZeroU32;

use codeint_model::RepoPath;

pub const DEFAULT_MAX_FUNCTION_SOURCE_LINES: u32 = 60;
pub const DEFAULT_MAX_CYCLOMATIC_COMPLEXITY: u32 = 10;
pub const DEFAULT_MAX_COGNITIVE_COMPLEXITY: u32 = 15;
pub const DEFAULT_MAX_CRAP: f64 = 30.0;

pub trait ThresholdPolicy: Sync {
    fn max_source_lines(&self, path: &RepoPath, function_name: Option<&str>) -> Option<NonZeroU32> {
        let _ = (path, function_name);
        None
    }

    fn max_cyclomatic_complexity(
        &self,
        path: &RepoPath,
        function_name: Option<&str>,
    ) -> Option<NonZeroU32> {
        let _ = (path, function_name);
        None
    }

    fn max_cognitive_complexity(
        &self,
        path: &RepoPath,
        function_name: Option<&str>,
    ) -> Option<NonZeroU32> {
        let _ = (path, function_name);
        None
    }

    fn max_crap(&self, path: &RepoPath, function_name: Option<&str>) -> Option<f64> {
        let _ = (path, function_name);
        None
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct NoThresholdOverrides;

impl ThresholdPolicy for NoThresholdOverrides {}
