use std::collections::BTreeMap;

use crate::{
    CatalogOverrideFacts, CodeModel, FileExports, LanguagePlugin, LowerError, Manifest,
    ManifestUsedDep, PackageFrameworkProfiles, RepoPath, ScriptBinaryInvocation, SourceFile,
};

#[cfg(test)]
mod tests;

pub trait ProjectOwnership: Sync {
    fn owning_package_root(&self, path: &str, prefer_test: bool) -> Option<&str>;

    fn is_test_project_file(&self, _path: &str) -> bool {
        false
    }

    fn inherited_dependency_sources(&self) -> BTreeMap<String, BTreeMap<String, String>> {
        BTreeMap::new()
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

    fn extract_exports(
        &self,
        _path: &RepoPath,
        _text: &str,
    ) -> Result<Option<FileExports>, LowerError> {
        Ok(None)
    }
}
