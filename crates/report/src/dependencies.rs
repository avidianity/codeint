use codeint_config::Codeowners;
use codeint_metrics::{
    DevInProductionDependencyFinding, FindingContext, FindingId, TestOnlyDependencyFinding,
    TypeOnlyDependencyFinding, UnlistedDependencyFinding, UnusedDependencyFinding,
    UnusedOptionalDependencyFinding,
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
}

impl OwnedFinding for UnusedDependencyRow {
    fn owners(&self) -> &[String] {
        &self.owners
    }

    fn assign_owners(&mut self, codeowners: &Codeowners) {
        self.owners = codeowners.owners_for(self.manifest.as_str());
    }
}

impl OwnedFinding for UnusedOptionalDependencyRow {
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

fn unused_optional_row(
    id: FindingId,
    context: FindingContext,
    package_root: &str,
    manifest: &RepoPath,
    dependency: &str,
    metric: Metric,
) -> UnusedOptionalDependencyRow {
    let (id, manifest, anchor) = single_path_id_and_anchor(id, context, manifest);
    let (actions, auto_fixable) = metric_remediation(metric).to_fields();
    UnusedOptionalDependencyRow {
        id,
        package: package_label(package_root),
        manifest,
        dependency: dependency.to_owned(),
        owners: Vec::new(),
        actions,
        auto_fixable,
        anchor,
    }
}

impl From<&UnusedDependencyFinding> for UnusedDependencyRow {
    fn from(finding: &UnusedDependencyFinding) -> UnusedDependencyRow {
        let base = unused_optional_row(
            finding.id,
            finding.context,
            &finding.package_root,
            &finding.manifest,
            &finding.dependency,
            Metric::UnusedDependencies,
        );
        UnusedDependencyRow {
            id: base.id,
            package: base.package,
            manifest: base.manifest,
            dependency: base.dependency,
            kind: finding.kind.key().to_owned(),
            owners: base.owners,
            actions: base.actions,
            auto_fixable: base.auto_fixable,
            anchor: base.anchor,
        }
    }
}

impl From<&UnusedOptionalDependencyFinding> for UnusedOptionalDependencyRow {
    fn from(finding: &UnusedOptionalDependencyFinding) -> UnusedOptionalDependencyRow {
        unused_optional_row(
            finding.id,
            finding.context,
            &finding.package_root,
            &finding.manifest,
            &finding.dependency,
            Metric::UnusedOptionalDependencies,
        )
    }
}
