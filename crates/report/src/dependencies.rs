use codeint_config::Codeowners;
use codeint_metrics::{
    CatalogOverrideFinding, DevInProductionDependencyFinding, FindingContext, FindingId,
    TestOnlyDependencyFinding, TypeOnlyDependencyFinding, UnlistedBinaryFinding,
    UnlistedDependencyFinding, UnusedDependencyFinding, UnusedOptionalDependencyFinding,
};
use codeint_model::{Metric, RepoPath};
use serde::{Deserialize, Serialize};

use crate::baseline::{id_and_anchor, single_path_id_and_anchor};
use crate::finding_actions::metric_remediation;
use crate::ownership::OwnedFinding;

crate_structs! {
    @finding
    #[derive(Debug, Clone, Serialize, Deserialize)]
    struct UnusedDependencyRow {
        package: String,
        manifest: String,
        dependency: String,
        kind: String,
    }

    #[derive(Debug, Clone, Serialize, Deserialize)]
    struct UnusedOptionalDependencyRow {
        package: String,
        manifest: String,
        dependency: String,
    }

    #[derive(Debug, Clone, Serialize, Deserialize)]
    struct ImportedDependencyRow {
        package: String,
        manifest: String,
        dependency: String,
        importers: Vec<String>,
    }
    #[derive(Debug, Clone, Serialize, Deserialize)]
    struct UnlistedBinaryRow {
        package: String,
        manifest: String,
        binary: String,
        scripts: Vec<String>,
    }

    #[derive(Debug, Clone, Serialize, Deserialize)]
    struct CatalogOverrideRow {
        package: String,
        manifest: String,
        dependency: String,
        kind: String,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        catalog: Option<String>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        reason: Option<String>,
    }
}

macro_rules! impl_manifest_owned {
    ($($ty:ty),+ $(,)?) => {
        $(impl OwnedFinding for $ty {
            fn owners(&self) -> &[String] {
                &self.owners
            }

            fn assign_owners(&mut self, codeowners: &Codeowners) {
                self.owners = codeowners.owners_for(self.manifest.as_str());
            }
        })+
    };
}

impl_manifest_owned!(
    UnusedDependencyRow,
    UnusedOptionalDependencyRow,
    CatalogOverrideRow
);
impl OwnedFinding for ImportedDependencyRow {
    fn owners(&self) -> &[String] {
        &self.owners
    }

    fn assign_owners(&mut self, codeowners: &Codeowners) {
        let paths = self.importers.iter().map(String::as_str);
        self.owners = codeowners.owners_for_many(paths);
    }
}

impl OwnedFinding for UnlistedBinaryRow {
    fn owners(&self) -> &[String] {
        &self.owners
    }

    fn assign_owners(&mut self, codeowners: &Codeowners) {
        let paths = self.scripts.iter().map(|entry| {
            entry
                .split_once('#')
                .map_or(entry.as_str(), |(path, _)| path)
        });
        self.owners = codeowners.owners_for_many(paths);
    }
}

fn package_label(package_root: &str) -> String {
    if package_root.is_empty() {
        ".".to_owned()
    } else {
        package_root.to_owned()
    }
}

macro_rules! impl_single_manifest_row {
    ($from:ty => $to:ident, $metric:expr, |$finding:ident| { $($field:ident: $value:expr),+ $(,)? }) => {
        impl From<&$from> for $to {
            fn from($finding: &$from) -> $to {
                let (id, manifest, anchor) =
                    single_path_id_and_anchor($finding.id, $finding.context, &$finding.manifest);
                let (actions, auto_fixable) = metric_remediation($metric).to_fields();
                $to {
                    id,
                    package: package_label(&$finding.package_root),
                    manifest,
                    $($field: $value,)+
                    owners: Vec::new(),
                    actions,
                    auto_fixable,
                    anchor,
                }
            }
        }
    };
}

fn imported_row(
    id: FindingId,
    context: FindingContext,
    package_root: &str,
    manifest: &RepoPath,
    dependency: &str,
    importers: &[RepoPath],
    metric: Metric,
) -> ImportedDependencyRow {
    let manifest_path = manifest.to_string();
    let (id, anchor) = id_and_anchor(id, context, vec![manifest_path.clone()]);
    let (actions, auto_fixable) = metric_remediation(metric).to_fields();
    ImportedDependencyRow {
        id,
        package: package_label(package_root),
        manifest: manifest_path,
        dependency: dependency.to_owned(),
        importers: importers.iter().map(ToString::to_string).collect(),
        owners: Vec::new(),
        actions,
        auto_fixable,
        anchor,
    }
}

macro_rules! impl_manifest_row_from {
    ($src:ty => $dst:ident, $metric:expr, |$finding:ident| { $($field:ident : $expr:expr),* $(,)? }) => {
        impl From<&$src> for $dst {
            fn from($finding: &$src) -> $dst {
                let (id, manifest, anchor) = single_path_id_and_anchor(
                    $finding.id,
                    $finding.context,
                    &$finding.manifest,
                );
                let (actions, auto_fixable) = metric_remediation($metric).to_fields();
                $dst {
                    id,
                    package: package_label(&$finding.package_root),
                    manifest,
                    dependency: $finding.dependency.clone(),
                    $($field: $expr,)*
                    owners: Vec::new(),
                    actions,
                    auto_fixable,
                    anchor,
                }
            }
        }
    };
}

macro_rules! impl_from_imported_finding {
    ($(($finding:ty, $metric:expr)),+ $(,)?) => {
        $(
            impl From<&$finding> for ImportedDependencyRow {
                fn from(finding: &$finding) -> ImportedDependencyRow {
                    imported_row(
                        finding.id,
                        finding.context,
                        &finding.package_root,
                        &finding.manifest,
                        &finding.dependency,
                        &finding.importers,
                        $metric,
                    )
                }
            }
        )+
    };
}

impl_from_imported_finding!(
    (UnlistedDependencyFinding, Metric::UnlistedDependencies),
    (
        DevInProductionDependencyFinding,
        Metric::DevInProductionDependencies
    ),
    (TypeOnlyDependencyFinding, Metric::TypeOnlyDependencies),
    (TestOnlyDependencyFinding, Metric::TestOnlyDependencies),
);

impl_manifest_row_from!(
    UnusedDependencyFinding => UnusedDependencyRow,
    Metric::UnusedDependencies,
    |finding| {
        kind: finding.kind.key().to_owned(),
    }
);

impl_manifest_row_from!(
    UnusedOptionalDependencyFinding => UnusedOptionalDependencyRow,
    Metric::UnusedOptionalDependencies,
    |_finding| {}
);

impl_manifest_row_from!(
    CatalogOverrideFinding => CatalogOverrideRow,
    Metric::DependencyCatalogsAndOverrides,
    |finding| {
        kind: finding.kind.key().to_owned(),
        catalog: finding.catalog.clone(),
        reason: finding.reason.clone(),
    }
);

impl_single_manifest_row!(
    UnlistedBinaryFinding => UnlistedBinaryRow,
    Metric::UnlistedBinaries,
    |finding| {
        binary: finding.binary.clone(),
        scripts: finding.scripts.clone(),
    }
);
