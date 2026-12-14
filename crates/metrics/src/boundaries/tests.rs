use std::collections::{BTreeMap, BTreeSet};

use codeint_model::{
    ImportResolution, RepoPath, RuntimeImport, SourceFile, SourceSet, SourceSetModel,
};

use super::{Boundaries, BoundaryEdgeCheck, BoundaryFindingKind, BoundaryPolicy};
use crate::test_support::{empty_source_file, repo_path as path};

fn production_file(name: &str) -> SourceFile {
    empty_source_file(name, SourceSet::Production, 1)
}

struct StubPolicy {
    zones: BTreeMap<String, String>,
    public_files: BTreeMap<String, BTreeSet<String>>,
    decisions: BTreeMap<(String, String), BoundaryEdgeCheck>,
    type_only_decisions: BTreeMap<(String, String), BoundaryEdgeCheck>,
    external_rules_enabled: bool,
    external_decisions: BTreeMap<(String, String), BoundaryEdgeCheck>,
}

impl StubPolicy {
    fn new(zones: &[(&str, &str)]) -> StubPolicy {
        StubPolicy {
            zones: zones
                .iter()
                .map(|&(file, zone)| (file.to_owned(), zone.to_owned()))
                .collect(),
            public_files: BTreeMap::new(),
            decisions: BTreeMap::new(),
            type_only_decisions: BTreeMap::new(),
            external_rules_enabled: false,
            external_decisions: BTreeMap::new(),
        }
    }

    fn with_decision(
        mut self,
        source_zone: &str,
        target_zone: &str,
        decision: BoundaryEdgeCheck,
    ) -> StubPolicy {
        self.decisions
            .insert((source_zone.to_owned(), target_zone.to_owned()), decision);
        self
    }

    fn with_type_only_decision(
        mut self,
        source_zone: &str,
        target_zone: &str,
        decision: BoundaryEdgeCheck,
    ) -> StubPolicy {
        self.type_only_decisions
            .insert((source_zone.to_owned(), target_zone.to_owned()), decision);
        self
    }

    fn with_external_decision(
        mut self,
        source_zone: &str,
        package: &str,
        decision: BoundaryEdgeCheck,
    ) -> StubPolicy {
        self.external_rules_enabled = true;
        self.external_decisions
            .insert((source_zone.to_owned(), package.to_owned()), decision);
        self
    }

    fn with_public_files(mut self, zone: &str, files: &[&str]) -> StubPolicy {
        self.public_files.insert(
            zone.to_owned(),
            files.iter().map(|file| (*file).to_owned()).collect(),
        );
        self
    }
}

impl BoundaryPolicy for StubPolicy {
    fn zone_of(&self, target: &RepoPath) -> Option<&str> {
        self.zones.get(target.as_str()).map(String::as_str)
    }

    fn has_public_files(&self, zone: &str) -> bool {
        self.public_files.contains_key(zone)
    }

    fn is_public_file(&self, zone: &str, target: &RepoPath) -> bool {
        self.public_files
            .get(zone)
            .is_none_or(|allowed| allowed.contains(target.as_str()))
    }

    fn check_import(&self, source_zone: &str, target_zone: &str) -> BoundaryEdgeCheck {
        self.decisions
            .get(&(source_zone.to_owned(), target_zone.to_owned()))
            .cloned()
            .unwrap_or(BoundaryEdgeCheck::Allowed)
    }

    fn check_type_only_import(&self, source_zone: &str, target_zone: &str) -> BoundaryEdgeCheck {
        self.type_only_decisions
            .get(&(source_zone.to_owned(), target_zone.to_owned()))
            .cloned()
            .unwrap_or_else(|| self.check_import(source_zone, target_zone))
    }

    fn has_external_rules(&self) -> bool {
        self.external_rules_enabled
    }

    fn check_external_import(&self, source_zone: &str, package: &str) -> BoundaryEdgeCheck {
        self.external_decisions
            .get(&(source_zone.to_owned(), package.to_owned()))
            .cloned()
            .unwrap_or(BoundaryEdgeCheck::Allowed)
    }

    fn strict_zones(&self) -> bool {
        false
    }
}

fn model_with_multi_target_import(
    files: &[&str],
    importer: &str,
    specifier: &str,
    targets: &[&str],
) -> SourceSetModel {
    SourceSetModel {
        files: files.iter().copied().map(production_file).collect(),
        runtime_imports: vec![RuntimeImport {
            importer: path(importer),
            specifier: specifier.to_owned(),
            resolution: ImportResolution::Resolved(targets.iter().copied().map(path).collect()),
        }],
        ..SourceSetModel::default()
    }
}

#[test]
fn multi_file_import_flags_only_targets_on_the_forbidden_side() {
    let model = model_with_multi_target_import(
        &["ui/page.fld", "shared/public.fld", "shared/secret.fld"],
        "ui/page.fld",
        "shared",
        &["shared/public.fld", "shared/secret.fld"],
    );
    let policy = StubPolicy::new(&[
        ("ui/page.fld", "ui"),
        ("shared/public.fld", "public"),
        ("shared/secret.fld", "secret"),
    ])
    .with_decision(
        "ui",
        "secret",
        BoundaryEdgeCheck::DeniedByDenyRule {
            reason: Some("UI must not depend on secret files".to_owned()),
        },
    );

    let measured = Boundaries::measure(&model, &policy);

    assert_eq!(measured.resolved_imports(), 2);
    assert_eq!(measured.ratio(), 0.5);
    let findings = measured.findings();
    assert_eq!(findings.len(), 1);
    assert_eq!(findings[0].kind, BoundaryFindingKind::ZoneRule);
    assert_eq!(findings[0].importer, path("ui/page.fld"));
    assert_eq!(findings[0].target, Some(path("shared/secret.fld")));
    assert_eq!(findings[0].specifier.as_deref(), Some("shared"));
    assert_eq!(findings[0].source_zone.as_deref(), Some("ui"));
    assert_eq!(findings[0].target_zone.as_deref(), Some("secret"));
    assert_eq!(
        findings[0].reason.as_deref(),
        Some("UI must not depend on secret files")
    );
}

#[test]
fn multi_file_import_with_public_files_flags_only_non_public_targets() {
    let model = model_with_multi_target_import(
        &["ui/page.fld", "shared/public.fld", "shared/secret.fld"],
        "ui/page.fld",
        "shared",
        &["shared/public.fld", "shared/secret.fld"],
    );
    let policy = StubPolicy::new(&[
        ("ui/page.fld", "ui"),
        ("shared/public.fld", "shared"),
        ("shared/secret.fld", "shared"),
    ])
    .with_public_files("shared", &["shared/public.fld"]);

    let measured = Boundaries::measure(&model, &policy);

    assert_eq!(measured.resolved_imports(), 2);
    let findings = measured.findings();
    assert_eq!(findings.len(), 1);
    assert_eq!(findings[0].kind, BoundaryFindingKind::PublicFiles);
    assert_eq!(findings[0].importer, path("ui/page.fld"));
    assert_eq!(findings[0].target, Some(path("shared/secret.fld")));
    assert_eq!(findings[0].specifier.as_deref(), Some("shared"));
    assert_eq!(findings[0].source_zone.as_deref(), Some("ui"));
    assert_eq!(findings[0].target_zone.as_deref(), Some("shared"));
}

#[test]
fn multi_file_import_to_multiple_forbidden_targets_emits_distinct_stable_findings() {
    let policy = StubPolicy::new(&[
        ("ui/page.fld", "ui"),
        ("secret/a.fld", "secret"),
        ("secret/b.fld", "secret"),
    ])
    .with_decision(
        "ui",
        "secret",
        BoundaryEdgeCheck::DeniedByAllowRule {
            reason: Some("UI may import public modules only".to_owned()),
        },
    );
    let reversed = model_with_multi_target_import(
        &["ui/page.fld", "secret/a.fld", "secret/b.fld"],
        "ui/page.fld",
        "secret",
        &["secret/b.fld", "secret/a.fld"],
    );
    let ordered = model_with_multi_target_import(
        &["ui/page.fld", "secret/a.fld", "secret/b.fld"],
        "ui/page.fld",
        "secret",
        &["secret/a.fld", "secret/b.fld"],
    );

    let from_reversed = Boundaries::measure(&reversed, &policy);
    let from_ordered = Boundaries::measure(&ordered, &policy);

    assert_eq!(from_reversed.resolved_imports(), 2);
    assert_eq!(from_reversed.ratio(), 1.0);
    assert_eq!(from_reversed.findings(), from_ordered.findings());
    let findings = from_reversed.findings();
    assert_eq!(findings.len(), 2);
    assert_eq!(findings[0].importer, path("ui/page.fld"));
    assert_eq!(findings[0].target, Some(path("secret/a.fld")));
    assert_eq!(findings[1].importer, path("ui/page.fld"));
    assert_eq!(findings[1].target, Some(path("secret/b.fld")));
    assert_ne!(findings[0].id, findings[1].id);
}

#[test]
fn duplicate_targets_in_a_single_resolved_import_are_counted_once() {
    let policy = StubPolicy::new(&[("ui/page.fld", "ui"), ("secret/a.fld", "secret")])
        .with_decision(
            "ui",
            "secret",
            BoundaryEdgeCheck::DeniedByDenyRule {
                reason: Some("no direct secret import".to_owned()),
            },
        );
    let model = model_with_multi_target_import(
        &["ui/page.fld", "secret/a.fld"],
        "ui/page.fld",
        "secret",
        &["secret/a.fld", "secret/a.fld"],
    );

    let measured = Boundaries::measure(&model, &policy);

    assert_eq!(measured.resolved_imports(), 1);
    assert_eq!(measured.findings().len(), 1);
    assert_eq!(measured.findings()[0].target, Some(path("secret/a.fld")));
}

#[test]
fn external_imports_are_ignored_when_no_external_rules_exist_and_checked_when_configured() {
    let model = SourceSetModel {
        files: vec![
            production_file("src/domain/order.ts"),
            production_file("src/domain/helper.ts"),
        ],
        runtime_imports: vec![
            RuntimeImport {
                importer: path("src/domain/order.ts"),
                specifier: "./helper".to_owned(),
                resolution: ImportResolution::Resolved(vec![path("src/domain/helper.ts")]),
            },
            RuntimeImport {
                importer: path("src/domain/order.ts"),
                specifier: "node:path".to_owned(),
                resolution: ImportResolution::Builtin,
            },
            RuntimeImport {
                importer: path("src/domain/order.ts"),
                specifier: "@aws-sdk/client-s3".to_owned(),
                resolution: ImportResolution::External("@aws-sdk/client-s3".to_owned()),
            },
            RuntimeImport {
                importer: path("src/domain/order.ts"),
                specifier: "prisma".to_owned(),
                resolution: ImportResolution::External("prisma".to_owned()),
            },
        ],
        ..SourceSetModel::default()
    };

    let internal_only = StubPolicy::new(&[
        ("src/domain/order.ts", "domain"),
        ("src/domain/helper.ts", "domain"),
    ]);
    let without_external = Boundaries::measure(&model, &internal_only);
    assert_eq!(without_external.resolved_imports(), 1);
    assert!(without_external.findings().is_empty());

    let with_external = [
        (
            "prisma",
            BoundaryEdgeCheck::DeniedByDenyRule {
                reason: Some("No ORM in domain".to_owned()),
            },
        ),
        (
            "@aws-sdk/client-s3",
            BoundaryEdgeCheck::DeniedByAllowRule {
                reason: Some("No cloud SDK in domain".to_owned()),
            },
        ),
    ]
    .into_iter()
    .fold(internal_only, |policy, (pkg, decision)| {
        policy.with_external_decision("domain", pkg, decision)
    });
    let measured = Boundaries::measure(&model, &with_external);
    assert_eq!(measured.resolved_imports(), 3);
    let findings = measured.findings();
    let packages: Vec<(BoundaryFindingKind, Option<&str>)> = findings
        .iter()
        .map(|finding| (finding.kind, finding.external_package.as_deref()))
        .collect();
    assert_eq!(
        packages,
        vec![
            (
                BoundaryFindingKind::ExternalPackage,
                Some("@aws-sdk/client-s3")
            ),
            (BoundaryFindingKind::ExternalPackage, Some("prisma")),
        ]
    );
    assert_ne!(findings[0].id, findings[1].id);
}

struct CountingPolicy {
    inner: StubPolicy,
    strict: bool,
    zone_calls: std::cell::RefCell<BTreeMap<String, usize>>,
}

impl BoundaryPolicy for CountingPolicy {
    fn zone_of(&self, target: &RepoPath) -> Option<&str> {
        *self
            .zone_calls
            .borrow_mut()
            .entry(target.as_str().to_owned())
            .or_default() += 1;
        self.inner.zone_of(target)
    }

    fn has_public_files(&self, zone: &str) -> bool {
        self.inner.has_public_files(zone)
    }

    fn is_public_file(&self, zone: &str, target: &RepoPath) -> bool {
        self.inner.is_public_file(zone, target)
    }

    fn check_import(&self, source_zone: &str, target_zone: &str) -> BoundaryEdgeCheck {
        self.inner.check_import(source_zone, target_zone)
    }

    fn has_external_rules(&self) -> bool {
        self.inner.has_external_rules()
    }

    fn check_external_import(&self, source_zone: &str, package: &str) -> BoundaryEdgeCheck {
        self.inner.check_external_import(source_zone, package)
    }

    fn strict_zones(&self) -> bool {
        self.strict
    }
}

#[test]
fn boundary_evaluation_memoizes_zone_lookup_once_per_unique_file() {
    let model = SourceSetModel {
        files: vec![
            production_file("ui/page.ts"),
            production_file("core/a.ts"),
            production_file("core/b.ts"),
            production_file("misc/unzoned.ts"),
        ],
        runtime_imports: vec![
            RuntimeImport {
                importer: path("ui/page.ts"),
                specifier: "../core/a".to_owned(),
                resolution: ImportResolution::Resolved(vec![path("core/a.ts")]),
            },
            RuntimeImport {
                importer: path("ui/page.ts"),
                specifier: "../core/b".to_owned(),
                resolution: ImportResolution::Resolved(vec![path("core/b.ts")]),
            },
            RuntimeImport {
                importer: path("ui/page.ts"),
                specifier: "axios".to_owned(),
                resolution: ImportResolution::External("axios".to_owned()),
            },
            RuntimeImport {
                importer: path("core/a.ts"),
                specifier: "./b".to_owned(),
                resolution: ImportResolution::Resolved(vec![path("core/b.ts")]),
            },
            RuntimeImport {
                importer: path("misc/unzoned.ts"),
                specifier: "../core/a".to_owned(),
                resolution: ImportResolution::Resolved(vec![path("core/a.ts")]),
            },
        ],
        ..SourceSetModel::default()
    };
    let policy = CountingPolicy {
        inner: StubPolicy::new(&[
            ("ui/page.ts", "ui"),
            ("core/a.ts", "core"),
            ("core/b.ts", "core"),
        ])
        .with_external_decision(
            "ui",
            "axios",
            BoundaryEdgeCheck::DeniedByDenyRule {
                reason: Some("no direct http in ui".to_owned()),
            },
        ),
        strict: true,
        zone_calls: std::cell::RefCell::new(BTreeMap::new()),
    };

    let measured = Boundaries::measure(&model, &policy);

    assert_eq!(measured.resolved_imports(), 5);
    assert_eq!(measured.findings().len(), 2);
    let calls = policy.zone_calls.borrow();
    for (file, count) in calls.iter() {
        assert_eq!(*count, 1, "expected exactly 1 zone_of lookup for {file}");
    }
    assert_eq!(calls.len(), 4);
}

fn strict_counting_policy(zones: &[(&str, &str)]) -> CountingPolicy {
    CountingPolicy {
        inner: StubPolicy::new(zones),
        strict: true,
        zone_calls: std::cell::RefCell::new(BTreeMap::new()),
    }
}

#[test]
fn strict_zones_uses_combined_denominator_without_clamping_while_non_strict_keeps_resolved_imports()
{
    let model = SourceSetModel {
        files: vec![
            production_file("src/domain/a.ts"),
            production_file("src/unzoned_one.ts"),
            production_file("src/unzoned_two.ts"),
        ],
        runtime_imports: vec![RuntimeImport {
            importer: path("src/domain/a.ts"),
            specifier: "./a".to_owned(),
            resolution: ImportResolution::Resolved(vec![path("src/domain/a.ts")]),
        }],
        ..SourceSetModel::default()
    };

    let strict_measured = Boundaries::measure(
        &model,
        &strict_counting_policy(&[("src/domain/a.ts", "domain")]),
    );
    assert_eq!(strict_measured.resolved_imports(), 1);
    assert_eq!(strict_measured.findings().len(), 2);
    assert_eq!(strict_measured.ratio(), 0.5);

    let non_strict_model = model_with_multi_target_import(
        &[
            "ui/page.ts",
            "shared/public.ts",
            "shared/secret.ts",
            "misc/unzoned.ts",
        ],
        "ui/page.ts",
        "shared",
        &["shared/public.ts", "shared/secret.ts"],
    );
    let non_strict_policy = StubPolicy::new(&[
        ("ui/page.ts", "ui"),
        ("shared/public.ts", "public"),
        ("shared/secret.ts", "secret"),
    ])
    .with_decision(
        "ui",
        "secret",
        BoundaryEdgeCheck::DeniedByDenyRule { reason: None },
    );
    let non_strict_measured = Boundaries::measure(&non_strict_model, &non_strict_policy);
    assert_eq!(non_strict_measured.resolved_imports(), 2);
    assert_eq!(non_strict_measured.findings().len(), 1);
    assert_eq!(non_strict_measured.ratio(), 0.5);
}

#[test]
fn strict_zones_empty_model_reports_zero_ratio() {
    let measured = Boundaries::measure(&SourceSetModel::default(), &strict_counting_policy(&[]));
    assert_eq!(measured.resolved_imports(), 0);
    assert_eq!(measured.evaluated_files(), 0);
    assert_eq!(measured.denominator(), 0);
    assert!(measured.findings().is_empty());
    assert_eq!(measured.ratio(), 0.0);
}

#[test]
fn strict_zones_without_imports_divides_unzoned_files_by_evaluated_files() {
    let model = SourceSetModel {
        files: vec![
            production_file("src/domain/a.ts"),
            production_file("src/unzoned_one.ts"),
            production_file("src/unzoned_two.ts"),
        ],
        ..SourceSetModel::default()
    };
    let measured = Boundaries::measure(
        &model,
        &strict_counting_policy(&[("src/domain/a.ts", "domain")]),
    );
    assert_eq!(measured.resolved_imports(), 0);
    assert_eq!(measured.evaluated_files(), 3);
    assert_eq!(measured.denominator(), 3);
    assert_eq!(measured.findings().len(), 2);
    assert_eq!(measured.ratio(), 2.0 / 3.0);
}

fn resolved_import(importer: &str, specifier: &str, target: &str) -> RuntimeImport {
    RuntimeImport {
        importer: path(importer),
        specifier: specifier.to_owned(),
        resolution: ImportResolution::Resolved(vec![path(target)]),
    }
}

#[test]
fn type_only_imports_are_checked_and_respect_type_only_allow_overrides() {
    let model = SourceSetModel {
        files: ["src/domain/a.ts", "src/infra/db.ts", "src/ui/view.ts"]
            .into_iter()
            .map(production_file)
            .collect(),
        runtime_imports: vec![resolved_import(
            "src/domain/a.ts",
            "../infra/db",
            "src/infra/db.ts",
        )],
        type_only_imports: vec![
            resolved_import("src/domain/a.ts", "../infra/db", "src/infra/db.ts"),
            resolved_import("src/domain/a.ts", "../ui/view", "src/ui/view.ts"),
        ],
        ..SourceSetModel::default()
    };
    let policy = StubPolicy::new(&[
        ("src/domain/a.ts", "domain"),
        ("src/infra/db.ts", "infra"),
        ("src/ui/view.ts", "ui"),
    ])
    .with_decision(
        "domain",
        "infra",
        BoundaryEdgeCheck::DeniedByDenyRule {
            reason: Some("no runtime infra in domain".to_owned()),
        },
    )
    .with_type_only_decision("domain", "infra", BoundaryEdgeCheck::Allowed)
    .with_decision(
        "domain",
        "ui",
        BoundaryEdgeCheck::DeniedByDenyRule {
            reason: Some("no ui in domain".to_owned()),
        },
    );

    let measured = Boundaries::measure(&model, &policy);
    assert_eq!(measured.resolved_imports(), 3);
    let targets: Vec<Option<&str>> = measured
        .findings()
        .iter()
        .map(|finding| finding.target.as_ref().map(RepoPath::as_str))
        .collect();
    assert_eq!(
        targets,
        vec![Some("src/infra/db.ts"), Some("src/ui/view.ts")]
    );
}
