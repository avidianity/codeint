use std::collections::BTreeSet;

use super::{ProjectOwnership, ProjectPolicy};
use crate::ExportFate;

struct DefaultPolicy;

impl ProjectPolicy for DefaultPolicy {}

struct MinimalOwnership;

impl ProjectOwnership for MinimalOwnership {
    fn owning_package_root(&self, path: &str, _prefer_test: bool) -> Option<&str> {
        path.starts_with("pkg/").then_some("pkg")
    }
}

#[test]
fn default_project_policy_is_a_no_op() {
    let policy = DefaultPolicy;
    assert!(policy.project_ownership(&[]).is_none());
    assert!(!policy.manifest_applies_to_package("src/app", "root.props"));
    assert!(policy.import_resolver_for_files(&[]).is_none());
}

#[test]
fn one_kept_export_outweighs_unknown_and_deleted_ones() {
    let deleted = ExportFate::Deleted(BTreeSet::new());
    assert_eq!(
        deleted.clone().and(ExportFate::Unknown),
        ExportFate::Unknown
    );
    assert_eq!(ExportFate::Unknown.and(ExportFate::Kept), ExportFate::Kept);
    assert_eq!(deleted.clone().and(deleted.clone()), deleted);
}

#[test]
fn default_project_ownership_methods_fall_back_safely() {
    let ownership = MinimalOwnership;
    assert_eq!(
        ownership.owning_package_root("pkg/a.txt", false),
        Some("pkg")
    );
    assert_eq!(ownership.owning_package_root("other/a.txt", false), None);
    assert!(!ownership.is_test_project_file("pkg/a.txt"));
    assert!(ownership.inherited_dependency_sources().is_empty());
}
