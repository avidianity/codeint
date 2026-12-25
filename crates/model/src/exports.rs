use std::collections::{BTreeMap, BTreeSet, HashSet};

use serde::{Deserialize, Serialize};

use crate::{
    ImportResolution, LanguagePlugin, Manifest, PackageFrameworkProfiles, RepoPath, ResolveError,
    RuntimeImport, language,
};

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ExportKind {
    Value,
    Type,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ExportSymbol {
    pub name: String,
    pub kind: ExportKind,
    pub line: u32,
    pub tags: Vec<String>,
    pub used_in_file: bool,
    pub is_local_definition: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ExportHygieneRules {
    pub duplicate_exports: bool,
    pub duplicate_export_aliases: bool,
    pub private_type_leaks: bool,
    pub test_only_exports: bool,
}

impl ExportHygieneRules {
    pub const DEFAULT: ExportHygieneRules = ExportHygieneRules {
        duplicate_exports: true,
        duplicate_export_aliases: true,
        private_type_leaks: false,
        test_only_exports: false,
    };

    pub const fn any_enabled(self) -> bool {
        self.duplicate_exports
            || self.duplicate_export_aliases
            || self.private_type_leaks
            || self.test_only_exports
    }
}

impl Default for ExportHygieneRules {
    fn default() -> ExportHygieneRules {
        ExportHygieneRules::DEFAULT
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct DuplicateExportAlias {
    pub binding: String,
    pub aliases: Vec<String>,
    pub line: u32,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PrivateTypeLeak {
    pub export_name: String,
    pub leaked_type: String,
    pub line: u32,
}

impl ExportKind {
    pub const fn key(self) -> &'static str {
        if matches!(self, ExportKind::Value) {
            "value"
        } else {
            "type"
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ImportedNames {
    Named(Vec<String>),
    Namespace { members: Vec<String>, escapes: bool },
    All,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SymbolImport {
    pub specifier: String,
    pub kind: language::ImportKind,
    pub is_type_only: bool,
    pub names: ImportedNames,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ReExportKind {
    Named {
        source_name: String,
        exported_name: String,
        is_type_only: bool,
    },
    All {
        is_type_only: bool,
    },
    Namespace {
        exported_name: String,
        is_type_only: bool,
    },
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ReExportEdge {
    pub specifier: String,
    pub kind: ReExportKind,
    pub line: u32,
    pub tags: Vec<String>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum MemberKind {
    EnumMember,
    ClassMethod,
    ClassProperty,
    ClassGetter,
    ClassSetter,
}

impl MemberKind {
    pub const fn key(self) -> &'static str {
        match self {
            MemberKind::EnumMember => "enum_member",
            MemberKind::ClassMethod => "class_method",
            MemberKind::ClassProperty => "class_property",
            MemberKind::ClassGetter => "class_getter",
            MemberKind::ClassSetter => "class_setter",
        }
    }

    pub const fn label(self) -> &'static str {
        match self {
            MemberKind::EnumMember => "enum member",
            MemberKind::ClassMethod => "class method",
            MemberKind::ClassProperty => "class property",
            MemberKind::ClassGetter => "class getter",
            MemberKind::ClassSetter => "class setter",
        }
    }

    pub const fn is_enum_member(self) -> bool {
        matches!(self, MemberKind::EnumMember)
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum MemberVisibility {
    Public,
    Protected,
    Private,
}

impl MemberVisibility {
    pub const fn is_private(self) -> bool {
        matches!(self, MemberVisibility::Private)
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct EnumMemberDecl {
    pub name: String,
    pub line: u32,
    pub tags: Vec<String>,
}

impl EnumMemberDecl {
    pub fn has_tags(&self) -> bool {
        !self.tags.is_empty()
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct EnumDecl {
    pub name: String,
    pub line: u32,
    pub exported: bool,
    pub tags: Vec<String>,
    pub members: Vec<EnumMemberDecl>,
}

impl EnumDecl {
    pub fn has_members(&self) -> bool {
        !self.members.is_empty()
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ClassMemberDecl {
    pub name: String,
    pub kind: MemberKind,
    pub line: u32,
    pub visibility: MemberVisibility,
    pub is_static: bool,
    pub has_decorator: bool,
    pub tags: Vec<String>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ClassDecl {
    pub name: String,
    pub line: u32,
    pub exported: bool,
    pub extends: Option<String>,
    pub implements: Vec<String>,
    pub has_decorator: bool,
    pub tags: Vec<String>,
    pub members: Vec<ClassMemberDecl>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SymbolMemberUsage {
    pub members: Vec<String>,
    pub escapes: bool,
}

impl SymbolMemberUsage {
    pub fn is_active(&self) -> bool {
        !self.members.is_empty() || self.escapes
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ImportedSymbolUsage {
    pub specifier: String,
    pub imported_name: String,
    pub members: Vec<String>,
    pub escapes: bool,
}

impl ImportedSymbolUsage {
    pub fn is_active(&self) -> bool {
        !self.members.is_empty() || self.escapes
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum SignaturePart {
    Type,
    Value,
    CallResult,
}

#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct SignatureNode {
    pub name: String,
    pub part: SignaturePart,
}

impl SignatureNode {
    pub fn new(part: SignaturePart, name: &str) -> SignatureNode {
        SignatureNode {
            name: name.to_owned(),
            part,
        }
    }
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct ExportSignatures {
    pub exports: BTreeMap<String, BTreeSet<SignatureNode>>,
    pub names: BTreeMap<SignatureNode, BTreeSet<SignatureNode>>,
    pub value_lines_beside_types: BTreeMap<String, u32>,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct FileExports {
    pub exports: Vec<ExportSymbol>,
    pub symbol_imports: Vec<SymbolImport>,
    pub re_exports: Vec<ReExportEdge>,
    pub enums: Vec<EnumDecl>,
    pub classes: Vec<ClassDecl>,
    pub local_symbol_usages: BTreeMap<String, SymbolMemberUsage>,
    pub imported_symbol_usages: Vec<ImportedSymbolUsage>,
    pub accessed_members: BTreeSet<String>,
    pub duplicate_export_aliases: Vec<DuplicateExportAlias>,
    pub private_type_leaks: Vec<PrivateTypeLeak>,
    pub export_aliases: BTreeMap<String, String>,
    pub signatures: ExportSignatures,
}

impl FileExports {
    pub fn has_member_declarations(&self) -> bool {
        !self.enums.is_empty() || !self.classes.is_empty()
    }
}

pub fn resolve_export_imports(
    plugin: &dyn LanguagePlugin,
    repository_paths: &[RepoPath],
    manifests: Vec<Manifest>,
    file_exports: &BTreeMap<RepoPath, FileExports>,
    already_resolved: &[RuntimeImport],
    package_profiles: &[PackageFrameworkProfiles],
) -> Result<Vec<RuntimeImport>, ResolveError> {
    if !plugin.has_imports() || file_exports.is_empty() {
        return Ok(Vec::new());
    }
    let pending = collect_pending_export_imports(file_exports, already_resolved);
    crate::runtime_imports::resolve_pending_imports(
        plugin,
        repository_paths,
        manifests,
        pending,
        package_profiles,
    )
}

fn collect_pending_export_imports<'a>(
    file_exports: &'a BTreeMap<RepoPath, FileExports>,
    already_resolved: &[RuntimeImport],
) -> Vec<(&'a RepoPath, &'a str, language::ImportKind)> {
    let resolved_pairs: HashSet<(&str, &str)> = already_resolved
        .iter()
        .map(|item| (item.importer.as_str(), item.specifier.as_str()))
        .collect();
    let mut seen: HashSet<(&str, &str)> = HashSet::new();
    let mut pending = Vec::new();
    for (path, exports) in file_exports {
        let edges = exports
            .symbol_imports
            .iter()
            .map(|imp| (imp.specifier.as_str(), imp.kind))
            .chain(
                exports
                    .re_exports
                    .iter()
                    .map(|re| (re.specifier.as_str(), language::ImportKind::Import)),
            );
        for (specifier, kind) in edges {
            let pair = (path.as_str(), specifier);
            if !resolved_pairs.contains(&pair) && seen.insert(pair) {
                pending.push((path, specifier, kind));
            }
        }
    }
    pending
}

pub fn merge_export_resolutions(
    runtime_imports: &[RuntimeImport],
    type_imports: &[RuntimeImport],
) -> BTreeMap<(RepoPath, String), Vec<RepoPath>> {
    let mut map: BTreeMap<(RepoPath, String), Vec<RepoPath>> = BTreeMap::new();
    for import in runtime_imports.iter().chain(type_imports.iter()) {
        if let ImportResolution::Resolved(targets) = &import.resolution {
            let entry = map
                .entry((import.importer.clone(), import.specifier.clone()))
                .or_default();
            for target in targets {
                if !entry.contains(target) {
                    entry.push(target.clone());
                }
            }
        }
    }
    map
}
