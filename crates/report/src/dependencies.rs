use codeint_config::{Codeowners, FindingAnchor};
use codeint_metrics::{
    DevInProductionDependencyFinding, FindingContext, FindingId, UnlistedBinaryFinding,
    UnlistedDependencyFinding, UnusedDependencyFinding,
};
use codeint_model::RepoPath;
use serde::{Deserialize, Serialize};

use crate::baseline::single_path_id_and_anchor;
use crate::ownership::OwnedFinding;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub(crate) struct UnusedDependencyRow {
    pub(crate) id: String,
    pub(crate) package: String,
    pub(crate) manifest: String,
    pub(crate) dependency: String,
    pub(crate) kind: String,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub(crate) owners: Vec<String>,
    #[serde(skip)]
    pub(crate) anchor: Option<FindingAnchor>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub(crate) struct ImportedDependencyRow {
    pub(crate) id: String,
    pub(crate) package: String,
    pub(crate) manifest: String,
    pub(crate) dependency: String,
    pub(crate) importers: Vec<String>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub(crate) owners: Vec<String>,
    #[serde(skip)]
    pub(crate) anchor: Option<FindingAnchor>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub(crate) struct UnlistedBinaryRow {
    pub(crate) id: String,
    pub(crate) package: String,
    pub(crate) manifest: String,
    pub(crate) binary: String,
    pub(crate) scripts: Vec<String>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub(crate) owners: Vec<String>,
    #[serde(skip)]
    pub(crate) anchor: Option<FindingAnchor>,
}

impl OwnedFinding for UnusedDependencyRow {
    fn owners(&self) -> &[String] {
        &self.owners
    }

    fn assign_owners(&mut self, codeowners: &Codeowners) {
        self.owners = codeowners.owners_for(self.manifest.as_str());
    }
}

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

trait DependencyMeta {
    fn meta(&self) -> (FindingId, FindingContext, &str, &RepoPath);
}

impl DependencyMeta for UnusedDependencyFinding {
    fn meta(&self) -> (FindingId, FindingContext, &str, &RepoPath) {
        (self.id, self.context, &self.package_root, &self.manifest)
    }
}

impl DependencyMeta for UnlistedBinaryFinding {
    fn meta(&self) -> (FindingId, FindingContext, &str, &RepoPath) {
        (self.id, self.context, &self.package_root, &self.manifest)
    }
}

fn dependency_meta_fields(
    finding: &impl DependencyMeta,
) -> (String, String, String, Option<FindingAnchor>) {
    let (id, context, package_root, manifest) = finding.meta();
    let (id, manifest_path, anchor) = single_path_id_and_anchor(id, context, manifest);
    (id, package_label(package_root), manifest_path, anchor)
}

fn imported_row(
    id: FindingId,
    context: FindingContext,
    package_root: &str,
    manifest: &RepoPath,
    dependency: &str,
    importers: &[RepoPath],
) -> ImportedDependencyRow {
    let (id, manifest_path, anchor) = single_path_id_and_anchor(id, context, manifest);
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

impl From<&UnusedDependencyFinding> for UnusedDependencyRow {
    fn from(finding: &UnusedDependencyFinding) -> UnusedDependencyRow {
        let (id, package, manifest, anchor) = dependency_meta_fields(finding);
        UnusedDependencyRow {
            id,
            package,
            manifest,
            dependency: finding.dependency.clone(),
            kind: finding.kind.key().to_owned(),
            owners: Vec::new(),
            anchor,
        }
    }
}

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

impl From<&UnlistedBinaryFinding> for UnlistedBinaryRow {
    fn from(finding: &UnlistedBinaryFinding) -> UnlistedBinaryRow {
        let (id, package, manifest, anchor) = dependency_meta_fields(finding);
        UnlistedBinaryRow {
            id,
            package,
            manifest,
            binary: finding.binary.clone(),
            scripts: finding.scripts.clone(),
            owners: Vec::new(),
            anchor,
        }
    }
}
