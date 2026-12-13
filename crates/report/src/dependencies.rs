use codeint_config::{Codeowners, FindingAnchor};
use codeint_metrics::{
    CatalogOverrideFinding, DevInProductionDependencyFinding, FindingContext, FindingId,
    UnlistedDependencyFinding, UnusedDependencyFinding,
};
use codeint_model::RepoPath;
use serde::{Deserialize, Serialize};

use crate::baseline::{id_and_anchor, single_path_id_and_anchor};
use crate::ownership::OwnedFinding;

macro_rules! dependency_row {
    ($name:ident { $($(#[$meta:meta])* $field:ident : $ty:ty),* $(,)? }) => {
        #[derive(Debug, Clone, Serialize, Deserialize)]
        pub(crate) struct $name {
            pub(crate) id: String,
            pub(crate) package: String,
            pub(crate) manifest: String,
            pub(crate) dependency: String,
            $($(#[$meta])* pub(crate) $field: $ty,)*
            #[serde(default, skip_serializing_if = "Vec::is_empty")]
            pub(crate) owners: Vec<String>,
            #[serde(skip)]
            pub(crate) anchor: Option<FindingAnchor>,
        }
    };
}

dependency_row!(UnusedDependencyRow { kind: String });
dependency_row!(ImportedDependencyRow {
    importers: Vec<String>
});
dependency_row!(CatalogOverrideRow {
    kind: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    catalog: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    reason: Option<String>,
});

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

impl_manifest_owned!(UnusedDependencyRow, CatalogOverrideRow);

impl OwnedFinding for ImportedDependencyRow {
    fn owners(&self) -> &[String] {
        &self.owners
    }

    fn assign_owners(&mut self, codeowners: &Codeowners) {
        let paths = self.importers.iter().map(String::as_str);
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

fn imported_row(
    id: FindingId,
    context: FindingContext,
    package_root: &str,
    manifest: &RepoPath,
    dependency: &str,
    importers: &[RepoPath],
) -> ImportedDependencyRow {
    let manifest_path = manifest.to_string();
    let (id, anchor) = id_and_anchor(id, context, vec![manifest_path.clone()]);
    ImportedDependencyRow {
        id,
        package: package_label(package_root),
        manifest: manifest_path,
        dependency: dependency.to_owned(),
        importers: importers.iter().map(ToString::to_string).collect(),
        owners: Vec::new(),
        anchor,
    }
}

macro_rules! impl_manifest_row_from {
    ($src:ty => $dst:ident, |$finding:ident| { $($field:ident : $expr:expr),* $(,)? }) => {
        impl From<&$src> for $dst {
            fn from($finding: &$src) -> $dst {
                let (id, manifest, anchor) = single_path_id_and_anchor(
                    $finding.id,
                    $finding.context,
                    &$finding.manifest,
                );
                $dst {
                    id,
                    package: package_label(&$finding.package_root),
                    manifest,
                    dependency: $finding.dependency.clone(),
                    $($field: $expr,)*
                    owners: Vec::new(),
                    anchor,
                }
            }
        }
    };
}

impl_manifest_row_from!(UnusedDependencyFinding => UnusedDependencyRow, |finding| {
    kind: finding.kind.key().to_owned(),
});

impl_manifest_row_from!(CatalogOverrideFinding => CatalogOverrideRow, |finding| {
    kind: finding.kind.key().to_owned(),
    catalog: finding.catalog.clone(),
    reason: finding.reason.clone(),
});

impl From<&UnlistedDependencyFinding> for ImportedDependencyRow {
    fn from(finding: &UnlistedDependencyFinding) -> ImportedDependencyRow {
        imported_row(
            finding.id,
            finding.context,
            &finding.package_root,
            &finding.manifest,
            &finding.dependency,
            &finding.importers,
        )
    }
}

impl From<&DevInProductionDependencyFinding> for ImportedDependencyRow {
    fn from(finding: &DevInProductionDependencyFinding) -> ImportedDependencyRow {
        imported_row(
            finding.id,
            finding.context,
            &finding.package_root,
            &finding.manifest,
            &finding.dependency,
            &finding.importers,
        )
    }
}
