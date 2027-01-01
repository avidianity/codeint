use std::collections::{BTreeMap, BTreeSet};

use crate::{
    CatalogOverrideFacts, CodeModel, FileExports, LanguagePlugin, LowerError, Manifest,
    ManifestUsedDep, PackageFrameworkProfiles, RepoPath, ScriptBinaryInvocation, SourceFile,
};

#[cfg(test)]
mod tests;

#[derive(
    Clone,
    Copy,
    Debug,
    PartialEq,
    Eq,
    PartialOrd,
    Ord,
    Hash,
    serde::Serialize,
    serde::Deserialize,
    schemars::JsonSchema,
)]
#[serde(rename_all = "kebab-case")]
pub enum StructuralRule {
    MultipleTopLevelTypes,
    TypeFilenameMismatch,
    NamespaceFolderMismatch,
}

impl StructuralRule {
    pub fn key(self) -> &'static str {
        match self {
            Self::MultipleTopLevelTypes => "multiple-top-level-types",
            Self::TypeFilenameMismatch => "type-filename-mismatch",
            Self::NamespaceFolderMismatch => "namespace-folder-mismatch",
        }
    }
}

#[derive(Debug, Clone)]
pub struct StructuralViolation {
    pub rule: StructuralRule,
    pub line: u32,
    pub target: String,
    pub reason: String,
    pub replacement: Option<String>,
}

pub trait ProjectOwnership: Sync {
    fn supports_structural_rules(&self) -> bool {
        false
    }

    fn structural_violations(
        &self,
        _file: &SourceFile,
        _rules: &[StructuralRule],
    ) -> Vec<StructuralViolation> {
        Vec::new()
    }

    fn owning_package_root(&self, path: &str, prefer_test: bool) -> Option<&str>;

    fn is_test_project_file(&self, _path: &str) -> bool {
        false
    }

    fn inherited_dependency_sources(&self) -> BTreeMap<String, BTreeMap<String, String>> {
        BTreeMap::new()
    }
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct TestCounts {
    pub cases: usize,
    pub calls_without_function: usize,
    pub binds_a_test_function: bool,
    pub assertions: usize,
    pub focus_lines: Vec<u32>,
    pub skip_lines: Vec<u32>,
}

impl TestCounts {
    pub fn test_cases(&self, other_side: Option<&TestCounts>) -> usize {
        let calls_can_reach_a_helper = self.binds_a_test_function
            || other_side.is_some_and(|other| other.binds_a_test_function);
        if calls_can_reach_a_helper {
            self.cases + self.calls_without_function
        } else {
            self.cases
        }
    }
}

pub trait ProjectPolicy: Sync {
    fn project_ownership(&self, _manifests: &[Manifest]) -> Option<Box<dyn ProjectOwnership>> {
        None
    }

    fn manifest_applies_to_package(&self, _package_root: &str, _manifest_path: &str) -> bool {
        false
    }

    fn import_resolver_for_files(&self, _files: &[SourceFile]) -> Option<Box<dyn LanguagePlugin>> {
        None
    }

    fn manifest_script_binaries(&self, _manifests: &[Manifest]) -> Vec<ScriptBinaryInvocation> {
        Vec::new()
    }

    fn manifest_provided_binaries(&self, _manifests: &[Manifest]) -> Vec<ManifestUsedDep> {
        Vec::new()
    }

    fn file_script_binaries(&self, _path: &RepoPath, _text: &str) -> Vec<ScriptBinaryInvocation> {
        Vec::new()
    }

    fn catalog_override_facts(&self, _manifests: &[Manifest]) -> CatalogOverrideFacts {
        CatalogOverrideFacts::default()
    }

    fn extra_used_dependencies(
        &self,
        _model: &CodeModel,
        _package_profiles: &[PackageFrameworkProfiles],
    ) -> Vec<ManifestUsedDep> {
        Vec::new()
    }

    fn framework_read_exports(
        &self,
        _model: &CodeModel,
        _repository_paths: &[RepoPath],
        _package_profiles: &[PackageFrameworkProfiles],
    ) -> BTreeMap<RepoPath, BTreeSet<String>> {
        BTreeMap::new()
    }

    fn extract_exports(
        &self,
        _path: &RepoPath,
        _text: &str,
    ) -> Result<Option<FileExports>, LowerError> {
        Ok(None)
    }

    fn count_tests(&self, _path: &RepoPath, _text: &str) -> Option<TestCounts> {
        None
    }
}
