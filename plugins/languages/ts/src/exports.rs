use std::collections::{BTreeMap, BTreeSet, HashMap, HashSet};

use codeint_model::language::ImportKind;
use codeint_model::{
    ExportKind, ExportSymbol, FileExports, ImportedNames, ImportedSymbolUsage, LowerError,
    ReExportEdge, ReExportKind, RepoPath, SymbolImport, SymbolMemberUsage,
};
use oxc_allocator::Allocator;
use oxc_ast::ast::{
    BindingPattern, CallExpression, ComputedMemberExpression, Declaration, ExportAllDeclaration,
    ExportDefaultDeclaration, ExportDefaultDeclarationKind, ExportFromDeclaration,
    ExportNamedDeclaration, Expression, IdentifierReference, ImportDeclarationSpecifier,
    ImportExpression, JSXIdentifier, JSXMemberExpression, JSXMemberExpressionObject, ObjectPattern,
    PrivateFieldExpression, Program, PropertyKey, Statement, StaticMemberExpression,
    TSEnumDeclaration, TSImportEqualsDeclaration, TSImportType, TSImportTypeQualifier,
    TSModuleReference, TSQualifiedName, TSTypeName, TSTypeReference, VariableDeclarator,
};
use oxc_ast_visit::{Visit, walk};
use oxc_parser::Parser;
use oxc_span::{GetSpan, SourceType};

use crate::export_hygiene::{
    AliasCandidate, collect_duplicate_export_aliases, collect_private_type_leaks,
};
pub(crate) use crate::members::LineIndex;
use crate::members::{
    collect_member_declarations, enum_member_name_set, leading_jsdoc_tags, merge_tags,
};
use crate::runtime_imports::literal_text;
use crate::{nesting, pad_lines, sfc, source_type};

pub(crate) fn extract_exports(
    path: &RepoPath,
    text: &str,
) -> Result<Option<FileExports>, LowerError> {
    let raw = path.as_str();
    if sfc::is_sfc(raw) {
        return extract_sfc_exports(raw, text);
    }
    let st = source_type(raw).map_err(LowerError::from)?;
    if st.is_typescript_definition() {
        return Ok(None);
    }
    extract_script_exports(text, st, &[]).map(Some)
}

fn extract_sfc_exports(path: &str, text: &str) -> Result<Option<FileExports>, LowerError> {
    let extracted = sfc::extract(path, text).map_err(LowerError::from)?;
    let mut combined = FileExports::default();
    for block in extracted.scripts {
        let padded = pad_lines(block.start_line, block.body);
        let part = extract_script_exports(&padded, block.source_type, &extracted.templates)?;
        combined.exports.extend(part.exports);
        combined.symbol_imports.extend(part.symbol_imports);
        combined.re_exports.extend(part.re_exports);
        combined.enums.extend(part.enums);
        combined.classes.extend(part.classes);
        for (name, usage) in part.local_symbol_usages {
            let entry =
                combined
                    .local_symbol_usages
                    .entry(name)
                    .or_insert_with(|| SymbolMemberUsage {
                        members: Vec::new(),
                        escapes: false,
                    });
            entry.escapes |= usage.escapes;
            for member in usage.members {
                if !entry.members.contains(&member) {
                    entry.members.push(member);
                }
            }
        }
        combined
            .imported_symbol_usages
            .extend(part.imported_symbol_usages);
        combined.accessed_members.extend(part.accessed_members);
        combined
            .duplicate_export_aliases
            .extend(part.duplicate_export_aliases);
        combined.private_type_leaks.extend(part.private_type_leaks);
        combined.export_aliases.extend(part.export_aliases);
    }
    Ok(Some(combined))
}

fn extract_script_exports(
    text: &str,
    source_type: SourceType,
    templates: &[&str],
) -> Result<FileExports, LowerError> {
    nesting::check_nesting_depth(text).map_err(LowerError::from)?;
    let allocator = Allocator::default();
    let parsed = Parser::new(&allocator, text, source_type).parse();
    if !parsed.diagnostics.is_empty() {
        return Ok(FileExports::default());
    }
    Ok(collect_file_exports(&parsed.program, text, templates))
}

struct PendingExport {
    name: String,
    local_name: Option<String>,
    alias_local_name: Option<String>,
    kind: ExportKind,
    line: u32,
    tags: Vec<String>,
    is_local_definition: bool,
}

#[derive(Default)]
struct NamespaceUsage {
    members: BTreeSet<String>,
    escapes: bool,
}

#[derive(Default)]
struct CollectedStatements {
    pending_exports: Vec<PendingExport>,
    re_exports: Vec<ReExportEdge>,
    symbol_imports: Vec<SymbolImport>,
    namespace_imports: Vec<(String, String, bool)>,
    imported_bindings: Vec<(String, String, String)>,
    imported_locals: HashSet<String>,
}

fn collect_file_exports(program: &Program<'_>, text: &str, templates: &[&str]) -> FileExports {
    let lines = LineIndex::new(text);
    let (local_types, local_tags) = collect_local_metadata(program, text);
    let mut collected = CollectedStatements::default();
    for stmt in &program.body {
        collect_statement(
            stmt,
            program,
            text,
            &lines,
            &local_types,
            &local_tags,
            &mut collected,
        );
    }

    let exported_locals: HashSet<String> = collected
        .pending_exports
        .iter()
        .filter_map(|item| {
            item.alias_local_name
                .clone()
                .or_else(|| item.local_name.clone())
        })
        .collect();
    let (enums, classes) = collect_member_declarations(program, text, &lines, &exported_locals);

    let ns_locals: BTreeMap<String, NamespaceUsage> = collected
        .namespace_imports
        .iter()
        .map(|(local, _, _)| (local.clone(), NamespaceUsage::default()))
        .collect();
    let mut tracked_symbols: BTreeMap<String, NamespaceUsage> = BTreeMap::new();
    for item in &enums {
        tracked_symbols.insert(item.name.clone(), NamespaceUsage::default());
    }
    for (local, _, _) in &collected.imported_bindings {
        tracked_symbols.entry(local.clone()).or_default();
    }
    let mut analyzer = ReferenceAnalyzer {
        referenced_names: HashSet::new(),
        namespace_usages: ns_locals,
        tracked_symbols,
        ns_symbol_usages: BTreeMap::new(),
        accessed_members: BTreeSet::new(),
        active_enum_stack: Vec::new(),
        dynamic_imports: Vec::new(),
    };
    analyzer.visit_program(program);
    if !templates.is_empty() {
        scan_sfc_templates(templates, &mut analyzer);
    }

    let mut symbol_imports = collected.symbol_imports;
    symbol_imports.extend(analyzer.dynamic_imports);
    let imported_symbol_usages = build_imported_symbol_usages(
        collected.imported_bindings,
        &collected.namespace_imports,
        &mut analyzer.tracked_symbols,
        analyzer.ns_symbol_usages,
    );
    append_namespace_imports(
        collected.namespace_imports,
        &mut analyzer.namespace_usages,
        &mut symbol_imports,
    );
    let local_symbol_usages = build_local_symbol_usages(analyzer.tracked_symbols);
    let alias_candidates: Vec<AliasCandidate<'_>> = collected
        .pending_exports
        .iter()
        .map(|item| AliasCandidate {
            exported_name: item.name.as_str(),
            local_name: item
                .alias_local_name
                .as_deref()
                .or(item.local_name.as_deref()),
            line: item.line,
        })
        .collect();
    let duplicate_export_aliases =
        collect_duplicate_export_aliases(&alias_candidates, &collected.re_exports);
    let mut export_aliases = BTreeMap::new();
    for item in &collected.pending_exports {
        if let Some(local) = item
            .alias_local_name
            .as_deref()
            .or(item.local_name.as_deref())
            && local != item.name
        {
            export_aliases
                .entry(item.name.clone())
                .or_insert_with(|| local.to_owned());
        }
    }
    let private_type_leaks =
        collect_private_type_leaks(program, &|offset| lines.line_of(offset), &exported_locals);

    FileExports {
        exports: finalize_exports(
            collected.pending_exports,
            &analyzer.referenced_names,
            &collected.imported_locals,
        ),
        symbol_imports,
        re_exports: collected.re_exports,
        enums,
        classes,
        local_symbol_usages,
        imported_symbol_usages,
        accessed_members: analyzer.accessed_members,
        duplicate_export_aliases,
        private_type_leaks,
        export_aliases,
    }
}

fn build_imported_symbol_usages(
    imported_bindings: Vec<(String, String, String)>,
    namespace_imports: &[(String, String, bool)],
    tracked_symbols: &mut BTreeMap<String, NamespaceUsage>,
    ns_symbol_usages: BTreeMap<(String, String), NamespaceUsage>,
) -> Vec<ImportedSymbolUsage> {
    let mut imported_symbol_usages = Vec::new();
    for (local, specifier, imported_name) in imported_bindings {
        if let Some(usage) = tracked_symbols.remove(&local)
            && (!usage.members.is_empty() || usage.escapes)
        {
            imported_symbol_usages.push(ImportedSymbolUsage {
                specifier,
                imported_name,
                members: usage.members.into_iter().collect(),
                escapes: usage.escapes,
            });
        }
    }
    let ns_specifiers: HashMap<&str, &str> = namespace_imports
        .iter()
        .map(|(local, spec, _)| (local.as_str(), spec.as_str()))
        .collect();
    for ((ns_local, symbol_name), usage) in ns_symbol_usages {
        if let Some(&specifier) = ns_specifiers.get(ns_local.as_str())
            && (!usage.members.is_empty() || usage.escapes)
        {
            imported_symbol_usages.push(ImportedSymbolUsage {
                specifier: specifier.to_owned(),
                imported_name: symbol_name,
                members: usage.members.into_iter().collect(),
                escapes: usage.escapes,
            });
        }
    }
    imported_symbol_usages
}

fn append_namespace_imports(
    namespace_imports: Vec<(String, String, bool)>,
    namespace_usages: &mut BTreeMap<String, NamespaceUsage>,
    symbol_imports: &mut Vec<SymbolImport>,
) {
    for (local, specifier, is_type_only) in namespace_imports {
        let usage = namespace_usages.remove(&local).unwrap_or_default();
        symbol_imports.push(SymbolImport {
            specifier,
            kind: ImportKind::Import,
            is_type_only,
            names: ImportedNames::Namespace {
                members: usage.members.into_iter().collect(),
                escapes: usage.escapes,
            },
        });
    }
}

fn build_local_symbol_usages(
    tracked_symbols: BTreeMap<String, NamespaceUsage>,
) -> BTreeMap<String, SymbolMemberUsage> {
    tracked_symbols
        .into_iter()
        .filter(|(_, usage)| !usage.members.is_empty() || usage.escapes)
        .map(|(name, usage)| {
            (
                name,
                SymbolMemberUsage {
                    members: usage.members.into_iter().collect(),
                    escapes: usage.escapes,
                },
            )
        })
        .collect()
}

fn collect_local_metadata(
    program: &Program<'_>,
    text: &str,
) -> (HashSet<String>, HashMap<String, Vec<String>>) {
    let mut local_types = HashSet::new();
    let mut local_tags = HashMap::new();
    for stmt in &program.body {
        record_local_declaration(stmt, program, text, &mut local_types, &mut local_tags);
    }
    (local_types, local_tags)
}

fn finalize_exports(
    pending_exports: Vec<PendingExport>,
    referenced_names: &HashSet<String>,
    imported_locals: &HashSet<String>,
) -> Vec<ExportSymbol> {
    let mut seen = HashSet::new();
    let mut exports = Vec::with_capacity(pending_exports.len());
    for item in pending_exports {
        if !seen.insert(item.name.clone()) {
            continue;
        }
        let used_in_file = item
            .local_name
            .as_deref()
            .is_some_and(|local| referenced_names.contains(local));
        let is_local_definition = item.is_local_definition
            && !item
                .local_name
                .as_deref()
                .is_some_and(|local| imported_locals.contains(local));
        exports.push(ExportSymbol {
            name: item.name,
            kind: item.kind,
            line: item.line,
            tags: item.tags,
            used_in_file,
            is_local_definition,
        });
    }
    exports
}

fn collect_statement(
    stmt: &Statement<'_>,
    program: &Program<'_>,
    text: &str,
    lines: &LineIndex,
    local_types: &HashSet<String>,
    local_tags: &HashMap<String, Vec<String>>,
    out: &mut CollectedStatements,
) {
    match stmt {
        Statement::ImportDeclaration(decl) => {
            collect_import_declaration(
                decl,
                &mut out.symbol_imports,
                &mut out.namespace_imports,
                &mut out.imported_bindings,
                &mut out.imported_locals,
            );
        }
        Statement::ExportFromDeclaration(decl) => {
            let tags = leading_jsdoc_tags(program, text, decl.span.start);
            collect_export_from(decl, lines, &tags, &mut out.re_exports);
        }
        Statement::ExportDeclaration(decl) => {
            let tags = leading_jsdoc_tags(program, text, decl.span.start);
            collect_declaration_exports(&decl.declaration, lines, &tags, &mut out.pending_exports);
        }
        Statement::ExportNamedDeclaration(decl) => {
            let tags = leading_jsdoc_tags(program, text, decl.span.start);
            collect_named_exports(
                decl,
                lines,
                &tags,
                local_types,
                local_tags,
                &mut out.pending_exports,
            );
        }
        Statement::ExportDefaultDeclaration(decl) => {
            let tags = leading_jsdoc_tags(program, text, decl.span.start);
            out.pending_exports
                .push(build_default_export(decl, lines, tags));
        }
        Statement::ExportAllDeclaration(decl) => {
            let tags = leading_jsdoc_tags(program, text, decl.span.start);
            collect_export_all(decl, lines, tags, &mut out.re_exports);
        }
        _ => {}
    }
}

fn collect_export_from(
    decl: &ExportFromDeclaration<'_>,
    lines: &LineIndex,
    tags: &[String],
    re_exports: &mut Vec<ReExportEdge>,
) {
    let Some(specifier) = decl.source.value.as_str() else {
        return;
    };
    for spec in &decl.specifiers {
        re_exports.push(ReExportEdge {
            specifier: specifier.to_owned(),
            kind: ReExportKind::Named {
                source_name: spec.local.name().as_str().to_owned(),
                exported_name: spec.exported.name().as_str().to_owned(),
                is_type_only: decl.export_kind.is_type() || spec.export_kind.is_type(),
            },
            line: lines.line_of(spec.span.start),
            tags: tags.to_vec(),
        });
    }
}

fn collect_named_exports(
    decl: &ExportNamedDeclaration<'_>,
    lines: &LineIndex,
    tags: &[String],
    local_types: &HashSet<String>,
    local_tags: &HashMap<String, Vec<String>>,
    out: &mut Vec<PendingExport>,
) {
    for spec in &decl.specifiers {
        let local = spec.local.name().as_str();
        let kind = if decl.export_kind.is_type()
            || spec.export_kind.is_type()
            || local_types.contains(local)
        {
            ExportKind::Type
        } else {
            ExportKind::Value
        };
        out.push(PendingExport {
            name: spec.exported.name().as_str().to_owned(),
            local_name: Some(local.to_owned()),
            alias_local_name: None,
            kind,
            line: lines.line_of(spec.span.start),
            tags: merge_tags(tags, local_tags.get(local)),
            is_local_definition: true,
        });
    }
}

fn build_default_export(
    decl: &ExportDefaultDeclaration<'_>,
    lines: &LineIndex,
    tags: Vec<String>,
) -> PendingExport {
    let (kind, local_name, alias_local_name) = match &decl.declaration {
        ExportDefaultDeclarationKind::TSInterfaceDeclaration(iface) => (
            ExportKind::Type,
            Some(iface.id.name.as_str().to_owned()),
            None,
        ),
        ExportDefaultDeclarationKind::FunctionDeclaration(func) => (
            ExportKind::Value,
            func.id.as_ref().map(|id| id.name.as_str().to_owned()),
            None,
        ),
        ExportDefaultDeclarationKind::ClassDeclaration(class) => (
            ExportKind::Value,
            class.id.as_ref().map(|id| id.name.as_str().to_owned()),
            None,
        ),
        ExportDefaultDeclarationKind::Identifier(id) => {
            (ExportKind::Value, None, Some(id.name.as_str().to_owned()))
        }
        _ => (ExportKind::Value, None, None),
    };
    PendingExport {
        name: "default".to_owned(),
        local_name,
        alias_local_name,
        kind,
        line: lines.line_of(decl.span.start),
        tags,
        is_local_definition: true,
    }
}

fn collect_export_all(
    decl: &ExportAllDeclaration<'_>,
    lines: &LineIndex,
    tags: Vec<String>,
    re_exports: &mut Vec<ReExportEdge>,
) {
    let Some(specifier) = decl.source.value.as_str() else {
        return;
    };
    let is_type_only = decl.export_kind.is_type();
    let kind = match &decl.exported {
        Some(exported) => ReExportKind::Namespace {
            exported_name: exported.name().as_str().to_owned(),
            is_type_only,
        },
        None => ReExportKind::All { is_type_only },
    };
    re_exports.push(ReExportEdge {
        specifier: specifier.to_owned(),
        kind,
        line: lines.line_of(decl.span.start),
        tags,
    });
}

fn record_local_declaration(
    stmt: &Statement<'_>,
    program: &Program<'_>,
    text: &str,
    local_types: &mut HashSet<String>,
    local_tags: &mut HashMap<String, Vec<String>>,
) {
    let Some(decl) = stmt.as_declaration() else {
        return;
    };
    let tags = leading_jsdoc_tags(program, text, stmt.span().start);
    let (names, is_type) = declaration_names_and_is_type(decl);
    for name in names {
        if is_type {
            local_types.insert(name.clone());
        }
        if !tags.is_empty() {
            local_tags.insert(name, tags.clone());
        }
    }
}

fn declaration_names_and_is_type(decl: &Declaration<'_>) -> (Vec<String>, bool) {
    match decl {
        Declaration::TSTypeAliasDeclaration(d) => (vec![d.id.name.as_str().to_owned()], true),
        Declaration::TSInterfaceDeclaration(d) => (vec![d.id.name.as_str().to_owned()], true),
        Declaration::FunctionDeclaration(d) => (
            d.id.iter().map(|id| id.name.as_str().to_owned()).collect(),
            false,
        ),
        Declaration::ClassDeclaration(d) => (
            d.id.iter().map(|id| id.name.as_str().to_owned()).collect(),
            false,
        ),
        Declaration::TSEnumDeclaration(d) => (vec![d.id.name.as_str().to_owned()], false),
        Declaration::TSNamespaceDeclaration(d) => (
            (!d.id.name.is_empty())
                .then(|| d.id.name.as_str().to_owned())
                .into_iter()
                .collect(),
            false,
        ),
        Declaration::TSImportEqualsDeclaration(d) => (vec![d.id.name.as_str().to_owned()], false),
        Declaration::VariableDeclaration(var_decl) => {
            let mut names = Vec::new();
            for declarator in &var_decl.declarations {
                collect_binding_names(&declarator.id, &mut names);
            }
            (names, false)
        }
        _ => (Vec::new(), false),
    }
}

fn collect_declaration_exports(
    declaration: &Declaration<'_>,
    lines: &LineIndex,
    tags: &[String],
    out: &mut Vec<PendingExport>,
) {
    if let Declaration::VariableDeclaration(var_decl) = declaration {
        for declarator in &var_decl.declarations {
            let line = lines.line_of(declarator.span.start);
            let mut names = Vec::new();
            collect_binding_names(&declarator.id, &mut names);
            push_named_exports(names, ExportKind::Value, line, tags, out);
        }
        return;
    }
    let (names, is_type) = declaration_names_and_is_type(declaration);
    let kind = if is_type {
        ExportKind::Type
    } else {
        ExportKind::Value
    };
    push_named_exports(
        names,
        kind,
        lines.line_of(declaration.span().start),
        tags,
        out,
    );
}

fn push_named_exports(
    names: Vec<String>,
    kind: ExportKind,
    line: u32,
    tags: &[String],
    out: &mut Vec<PendingExport>,
) {
    for name in names {
        out.push(PendingExport {
            local_name: Some(name.clone()),
            alias_local_name: None,
            name,
            kind,
            line,
            tags: tags.to_vec(),
            is_local_definition: true,
        });
    }
}

pub(crate) fn collect_binding_names(pattern: &BindingPattern<'_>, out: &mut Vec<String>) {
    match pattern {
        BindingPattern::BindingIdentifier(id) => out.push(id.name.as_str().to_owned()),
        BindingPattern::ObjectPattern(obj) => {
            for prop in &obj.properties {
                collect_binding_names(&prop.value, out);
            }
            if let Some(rest) = &obj.rest {
                collect_binding_names(&rest.argument, out);
            }
        }
        BindingPattern::ArrayPattern(arr) => {
            for elem in arr.elements.iter().flatten() {
                collect_binding_names(elem, out);
            }
            if let Some(rest) = &arr.rest {
                collect_binding_names(&rest.argument, out);
            }
        }
        BindingPattern::AssignmentPattern(assign) => {
            collect_binding_names(&assign.left, out);
        }
    }
}

fn collect_import_declaration(
    decl: &oxc_ast::ast::ImportDeclaration<'_>,
    symbol_imports: &mut Vec<SymbolImport>,
    namespace_imports: &mut Vec<(String, String, bool)>,
    imported_bindings: &mut Vec<(String, String, String)>,
    imported_locals: &mut HashSet<String>,
) {
    let Some(specifiers) = &decl.specifiers else {
        return;
    };
    let Some(specifier) = decl.source.value.as_str() else {
        return;
    };
    let specifier = specifier.to_owned();
    let mut named = Vec::new();
    let mut all_type_only = decl.import_kind.is_type();
    if !all_type_only && !specifiers.is_empty() {
        all_type_only = specifiers.iter().all(|item| {
            matches!(
                item,
                ImportDeclarationSpecifier::ImportSpecifier(spec) if spec.import_kind.is_type()
            )
        });
    }
    for item in specifiers {
        match item {
            ImportDeclarationSpecifier::ImportSpecifier(spec) => {
                let imported_name = spec.imported.name().as_str().to_owned();
                let local_name = spec.local.name.as_str().to_owned();
                named.push(imported_name.clone());
                imported_locals.insert(local_name.clone());
                imported_bindings.push((local_name, specifier.clone(), imported_name));
            }
            ImportDeclarationSpecifier::ImportDefaultSpecifier(spec) => {
                let local_name = spec.local.name.as_str().to_owned();
                named.push("default".to_owned());
                imported_locals.insert(local_name.clone());
                imported_bindings.push((local_name, specifier.clone(), "default".to_owned()));
            }
            ImportDeclarationSpecifier::ImportNamespaceSpecifier(ns) => {
                imported_locals.insert(ns.local.name.as_str().to_owned());
                namespace_imports.push((
                    ns.local.name.as_str().to_owned(),
                    specifier.clone(),
                    decl.import_kind.is_type(),
                ));
            }
        }
    }
    if !named.is_empty() {
        symbol_imports.push(SymbolImport {
            specifier,
            kind: ImportKind::Import,
            is_type_only: all_type_only,
            names: ImportedNames::Named(named),
        });
    }
}

struct ReferenceAnalyzer {
    referenced_names: HashSet<String>,
    namespace_usages: BTreeMap<String, NamespaceUsage>,
    tracked_symbols: BTreeMap<String, NamespaceUsage>,
    ns_symbol_usages: BTreeMap<(String, String), NamespaceUsage>,
    accessed_members: BTreeSet<String>,
    active_enum_stack: Vec<(String, HashSet<String>)>,
    dynamic_imports: Vec<SymbolImport>,
}

impl ReferenceAnalyzer {
    fn record_ns_member(&mut self, object_name: &str, member: &str) -> bool {
        let Some(usage) = self.namespace_usages.get_mut(object_name) else {
            return false;
        };
        usage.members.insert(member.to_owned());
        true
    }

    fn record_tracked_member(&mut self, object_name: &str, member: &str) -> bool {
        let Some(usage) = self.tracked_symbols.get_mut(object_name) else {
            return false;
        };
        usage.members.insert(member.to_owned());
        self.referenced_names.insert(object_name.to_owned());
        true
    }

    fn record_escape(&mut self, name: &str) {
        self.referenced_names.insert(name.to_owned());
        if let Some(usage) = self.namespace_usages.get_mut(name) {
            usage.escapes = true;
        }
        if let Some(usage) = self.tracked_symbols.get_mut(name) {
            usage.escapes = true;
        }
    }

    fn push_all_import(&mut self, specifier: &str, kind: ImportKind, is_type_only: bool) {
        self.dynamic_imports.push(SymbolImport {
            specifier: specifier.to_owned(),
            kind,
            is_type_only,
            names: ImportedNames::All,
        });
    }
}

impl<'a> Visit<'a> for ReferenceAnalyzer {
    fn visit_export_specifier(&mut self, _specifier: &oxc_ast::ast::ExportSpecifier<'a>) {}

    fn visit_ts_enum_declaration(&mut self, decl: &TSEnumDeclaration<'a>) {
        let enum_name = decl.id.name.as_str().to_owned();
        let member_names = enum_member_name_set(decl);
        self.active_enum_stack.push((enum_name, member_names));
        walk::walk_ts_enum_declaration(self, decl);
        self.active_enum_stack.pop();
    }

    fn visit_static_member_expression(&mut self, expr: &StaticMemberExpression<'a>) {
        let prop = expr.property.name.as_str();
        self.accessed_members.insert(prop.to_owned());
        if let Expression::StaticMemberExpression(inner) = &expr.object
            && let Expression::Identifier(ns_id) = &inner.object
            && self.namespace_usages.contains_key(ns_id.name.as_str())
        {
            let symbol_name = inner.property.name.as_str();
            self.accessed_members.insert(symbol_name.to_owned());
            self.record_ns_member(ns_id.name.as_str(), symbol_name);
            self.ns_symbol_usages
                .entry((ns_id.name.as_str().to_owned(), symbol_name.to_owned()))
                .or_default()
                .members
                .insert(prop.to_owned());
            return;
        }
        if let Expression::Identifier(id) = &expr.object
            && (self.record_ns_member(id.name.as_str(), prop)
                || self.record_tracked_member(id.name.as_str(), prop))
        {
            return;
        }
        walk::walk_static_member_expression(self, expr);
    }

    fn visit_private_field_expression(&mut self, expr: &PrivateFieldExpression<'a>) {
        self.accessed_members
            .insert(format!("#{}", expr.field.name.as_str()));
        walk::walk_private_field_expression(self, expr);
    }

    fn visit_computed_member_expression(&mut self, expr: &ComputedMemberExpression<'a>) {
        let literal = literal_text(&expr.expression).map(str::to_owned);
        if let Some(member) = &literal {
            self.accessed_members.insert(member.clone());
        }
        if let Expression::Identifier(id) = &expr.object {
            if let Some(usage) = self.namespace_usages.get_mut(id.name.as_str()) {
                if let Some(member) = literal {
                    usage.members.insert(member);
                } else {
                    usage.escapes = true;
                }
                self.visit_expression(&expr.expression);
                return;
            }
            if let Some(usage) = self.tracked_symbols.get_mut(id.name.as_str()) {
                if let Some(member) = literal {
                    usage.members.insert(member);
                } else {
                    usage.escapes = true;
                }
                self.referenced_names.insert(id.name.as_str().to_owned());
                self.visit_expression(&expr.expression);
                return;
            }
        }
        walk::walk_computed_member_expression(self, expr);
    }

    fn visit_object_pattern(&mut self, pattern: &ObjectPattern<'a>) {
        for prop in &pattern.properties {
            if let Some(name) = static_property_key_name(&prop.key, prop.computed) {
                self.accessed_members.insert(name);
            }
        }
        walk::walk_object_pattern(self, pattern);
    }

    fn visit_variable_declarator(&mut self, declarator: &VariableDeclarator<'a>) {
        if let Some(Expression::Identifier(init_id)) = &declarator.init
            && let BindingPattern::ObjectPattern(obj) = &declarator.id
        {
            if let Some(usage) = self.namespace_usages.get_mut(init_id.name.as_str()) {
                record_object_pattern_usage(obj, usage, &mut self.accessed_members);
                self.visit_binding_pattern(&declarator.id);
                return;
            }
            if let Some(usage) = self.tracked_symbols.get_mut(init_id.name.as_str()) {
                record_object_pattern_usage(obj, usage, &mut self.accessed_members);
                self.referenced_names
                    .insert(init_id.name.as_str().to_owned());
                self.visit_binding_pattern(&declarator.id);
                return;
            }
        }
        walk::walk_variable_declarator(self, declarator);
    }

    fn visit_ts_type_reference(&mut self, type_ref: &TSTypeReference<'a>) {
        if let TSTypeName::IdentifierReference(id) = &type_ref.type_name {
            self.referenced_names.insert(id.name.as_str().to_owned());
            if let Some(args) = &type_ref.type_arguments {
                self.visit_ts_type_parameter_instantiation(args);
            }
            return;
        }
        walk::walk_ts_type_reference(self, type_ref);
    }

    fn visit_ts_qualified_name(&mut self, name: &TSQualifiedName<'a>) {
        let right = name.right.name.as_str();
        self.accessed_members.insert(right.to_owned());
        let handled = matches!(
            &name.left,
            TSTypeName::IdentifierReference(id)
                if self.record_ns_member(id.name.as_str(), right)
                    || self.record_tracked_member(id.name.as_str(), right)
        );
        if !handled {
            walk::walk_ts_qualified_name(self, name);
        }
    }

    fn visit_jsx_member_expression(&mut self, expr: &JSXMemberExpression<'a>) {
        let prop = expr.property.name.as_str();
        self.accessed_members.insert(prop.to_owned());
        let handled = matches!(
            &expr.object,
            JSXMemberExpressionObject::IdentifierReference(id)
                if self.record_ns_member(id.name.as_str(), prop)
                    || self.record_tracked_member(id.name.as_str(), prop)
        );
        if !handled {
            walk::walk_jsx_member_expression(self, expr);
        }
    }

    fn visit_identifier_reference(&mut self, ident: &IdentifierReference<'a>) {
        let name = ident.name.as_str();
        if let Some((enum_name, members)) = self.active_enum_stack.last()
            && members.contains(name)
        {
            let target = enum_name.clone();
            if let Some(usage) = self.tracked_symbols.get_mut(&target) {
                usage.members.insert(name.to_owned());
            }
            return;
        }
        self.record_escape(name);
    }

    fn visit_jsx_identifier(&mut self, ident: &JSXIdentifier<'a>) {
        self.record_escape(ident.name.as_str());
    }

    fn visit_import_expression(&mut self, expr: &ImportExpression<'a>) {
        if let Some(specifier) = literal_text(&expr.source) {
            self.push_all_import(specifier, ImportKind::Import, false);
        }
        walk::walk_import_expression(self, expr);
    }

    fn visit_call_expression(&mut self, call: &CallExpression<'a>) {
        if let Some(specifier) = call.common_js_require()
            && let Some(text) = specifier.value.as_str()
        {
            self.push_all_import(text, ImportKind::Require, false);
        }
        walk::walk_call_expression(self, call);
    }

    fn visit_ts_import_equals_declaration(&mut self, decl: &TSImportEqualsDeclaration<'a>) {
        if let TSModuleReference::ExternalModuleReference(reference) = &decl.module_reference
            && let Some(text) = reference.expression.value.as_str()
        {
            self.push_all_import(text, ImportKind::Require, decl.import_kind.is_type());
        }
        walk::walk_ts_import_equals_declaration(self, decl);
    }

    fn visit_ts_import_type(&mut self, it: &TSImportType<'a>) {
        if let Some(specifier) = it.source.value.as_str() {
            match &it.qualifier {
                Some(qualifier) => {
                    let name = ts_import_type_root_name(qualifier).to_owned();
                    self.dynamic_imports.push(SymbolImport {
                        specifier: specifier.to_owned(),
                        kind: ImportKind::Import,
                        is_type_only: true,
                        names: ImportedNames::Named(vec![name]),
                    });
                }
                None => {
                    self.push_all_import(specifier, ImportKind::Import, true);
                }
            }
        }
        walk::walk_ts_import_type(self, it);
    }
}

fn ts_import_type_root_name<'a>(qualifier: &'a TSImportTypeQualifier<'a>) -> &'a str {
    let mut current = qualifier;
    loop {
        match current {
            TSImportTypeQualifier::Identifier(id) => return id.name.as_str(),
            TSImportTypeQualifier::QualifiedName(qn) => current = &qn.left,
        }
    }
}

fn record_object_pattern_usage(
    obj: &ObjectPattern<'_>,
    usage: &mut NamespaceUsage,
    accessed_members: &mut BTreeSet<String>,
) {
    if obj.rest.is_some() {
        usage.escapes = true;
    }
    for prop in &obj.properties {
        if let Some(name) = static_property_key_name(&prop.key, prop.computed) {
            usage.members.insert(name.clone());
            accessed_members.insert(name);
        } else {
            usage.escapes = true;
        }
    }
}

fn static_property_key_name(key: &PropertyKey<'_>, computed: bool) -> Option<String> {
    if !computed {
        return match key {
            PropertyKey::StaticIdentifier(id) => Some(id.name.as_str().to_owned()),
            PropertyKey::StringLiteral(lit) => lit.value.as_str().map(str::to_owned),
            _ => None,
        };
    }
    match key {
        PropertyKey::StringLiteral(lit) => lit.value.as_str().map(str::to_owned),
        _ => None,
    }
}

enum MemberAccess<'a> {
    Static(&'a str),
    Dynamic,
}

fn scan_sfc_templates(templates: &[&str], analyzer: &mut ReferenceAnalyzer) {
    for template in templates {
        scan_vue_template(template, analyzer);
    }
}

fn scan_vue_template(template: &str, analyzer: &mut ReferenceAnalyzer) {
    let bytes = template.as_bytes();
    let mut pos = 0usize;
    while pos < bytes.len() {
        if bytes[pos] == b'<' {
            pos = step_vue_lt(template, pos, analyzer);
            continue;
        }
        if bytes[pos] == b'{' && bytes.get(pos + 1) == Some(&b'{') {
            pos = step_vue_mustache(template, pos, analyzer);
            continue;
        }
        pos += 1;
    }
}

fn step_vue_lt(template: &str, pos: usize, analyzer: &mut ReferenceAnalyzer) -> usize {
    if template[pos..].starts_with("<!--") {
        return template[pos + 4..]
            .find("-->")
            .map_or(template.len(), |rel| pos + 4 + rel + 3);
    }
    scan_vue_tag(template, pos, analyzer)
}

fn step_vue_mustache(template: &str, pos: usize, analyzer: &mut ReferenceAnalyzer) -> usize {
    let expr_start = pos + 2;
    let Some(end_rel) = template[expr_start..].find("}}") else {
        return template.len();
    };
    scan_vue_expr(&template[expr_start..expr_start + end_rel], analyzer);
    expr_start + end_rel + 2
}

fn scan_vue_tag(template: &str, start: usize, analyzer: &mut ReferenceAnalyzer) -> usize {
    let rest = &template[start..];
    let Some(tag_end) = sfc::find_tag_end(rest) else {
        return template.len();
    };
    let inner = rest[1..tag_end].trim();
    if inner.is_empty() || inner.starts_with('/') || inner.starts_with('!') {
        return start + tag_end + 1;
    }
    let name_end = inner
        .find(|c: char| c.is_ascii_whitespace() || c == '/')
        .unwrap_or(inner.len());
    record_vue_tag_name(&inner[..name_end], analyzer);
    if name_end < inner.len() {
        scan_vue_tag_attributes(&inner[name_end..], analyzer);
    }
    start + tag_end + 1
}

fn record_vue_tag_name(tag_name: &str, analyzer: &mut ReferenceAnalyzer) {
    if tag_name.contains('.') {
        scan_vue_expr(tag_name, analyzer);
        return;
    }
    if tag_name.contains('-') {
        let pascal = kebab_to_pascal(tag_name);
        if !pascal.is_empty() {
            analyzer.record_escape(&pascal);
        }
        return;
    }
    if tag_name
        .as_bytes()
        .first()
        .is_some_and(u8::is_ascii_uppercase)
        || analyzer.tracked_symbols.contains_key(tag_name)
    {
        analyzer.record_escape(tag_name);
    }
}

fn kebab_to_pascal(name: &str) -> String {
    let mut out = String::with_capacity(name.len());
    for part in name.split('-').filter(|segment| !segment.is_empty()) {
        let mut chars = part.chars();
        if let Some(first) = chars.next() {
            for upper in first.to_uppercase() {
                out.push(upper);
            }
            out.push_str(chars.as_str());
        }
    }
    out
}

fn scan_vue_tag_attributes(attrs: &str, analyzer: &mut ReferenceAnalyzer) {
    let bytes = attrs.as_bytes();
    let mut pos = 0usize;
    while pos < bytes.len() {
        pos = skip_ascii_ws(bytes, pos);
        let name = sfc::read_attr_key(attrs, &mut pos);
        pos = skip_ascii_ws(bytes, pos);
        let value = if bytes.get(pos) == Some(&b'=') {
            pos += 1;
            Some(sfc::read_attr_value(attrs, &mut pos))
        } else {
            None
        };
        if let Some(val) = value
            && !val.is_empty()
            && is_vue_directive_attr(name)
        {
            scan_vue_expr(val, analyzer);
        }
        if name.is_empty() && pos < bytes.len() {
            pos += 1;
        }
    }
}

fn is_vue_directive_attr(name: &str) -> bool {
    name.starts_with(':')
        || name.starts_with('@')
        || name.starts_with('#')
        || name.starts_with("v-")
}

fn scan_vue_expr(expr: &str, analyzer: &mut ReferenceAnalyzer) {
    let bytes = expr.as_bytes();
    let mut pos = 0usize;
    while pos < bytes.len() {
        let ch = bytes[pos];
        if matches!(ch, b'"' | b'\'' | b'`') {
            pos = skip_quoted_literal(bytes, pos);
            continue;
        }
        if is_js_ident_start(ch) {
            let (ident, after_ident) = read_js_ident(expr, pos);
            pos = scan_ident_or_member_chain(expr, ident, after_ident, analyzer);
            continue;
        }
        pos += 1;
    }
}

fn scan_ident_or_member_chain(
    expr: &str,
    root: &str,
    after_root: usize,
    analyzer: &mut ReferenceAnalyzer,
) -> usize {
    let Some((first_access, after_first)) = read_member_access(expr, after_root) else {
        analyzer.record_escape(root);
        return after_root;
    };
    let MemberAccess::Static(first_member) = first_access else {
        analyzer.record_escape(root);
        return after_first;
    };
    analyzer.accessed_members.insert(first_member.to_owned());
    if analyzer.namespace_usages.contains_key(root) {
        return record_ns_chain(expr, root, first_member, after_first, analyzer);
    }
    if !analyzer.record_tracked_member(root, first_member) {
        analyzer.referenced_names.insert(root.to_owned());
    }
    after_first
}

fn record_ns_chain(
    expr: &str,
    root: &str,
    first_member: &str,
    after_first: usize,
    analyzer: &mut ReferenceAnalyzer,
) -> usize {
    analyzer.record_ns_member(root, first_member);
    if let Some((MemberAccess::Static(second_member), after_second)) =
        read_member_access(expr, after_first)
    {
        analyzer.accessed_members.insert(second_member.to_owned());
        analyzer
            .ns_symbol_usages
            .entry((root.to_owned(), first_member.to_owned()))
            .or_default()
            .members
            .insert(second_member.to_owned());
        return after_second;
    }
    after_first
}

fn read_member_access(expr: &str, start: usize) -> Option<(MemberAccess<'_>, usize)> {
    let bytes = expr.as_bytes();
    let mut pos = skip_ascii_ws(bytes, start);
    if bytes.get(pos) == Some(&b'?') && bytes.get(pos + 1) == Some(&b'.') {
        pos += 2;
    } else if bytes.get(pos) == Some(&b'.') {
        pos += 1;
    } else if bytes.get(pos) == Some(&b'[') {
        return Some(read_bracket_member(expr, pos + 1));
    } else {
        return None;
    }
    pos = skip_ascii_ws(bytes, pos);
    if bytes.get(pos) == Some(&b'[') {
        return Some(read_bracket_member(expr, pos + 1));
    }
    if bytes.get(pos).is_some_and(|&b| is_js_ident_start(b)) {
        let (member, end) = read_js_ident(expr, pos);
        return Some((MemberAccess::Static(member), end));
    }
    None
}

fn read_bracket_member(expr: &str, inside_start: usize) -> (MemberAccess<'_>, usize) {
    let bytes = expr.as_bytes();
    let pos = skip_ascii_ws(bytes, inside_start);
    let Some(&quote @ (b'"' | b'\'')) = bytes.get(pos) else {
        return (MemberAccess::Dynamic, inside_start);
    };
    let end_quote = skip_quoted_literal(bytes, pos);
    if end_quote <= pos + 1 || bytes.get(end_quote - 1) != Some(&quote) {
        return (MemberAccess::Dynamic, inside_start);
    }
    let after_ws = skip_ascii_ws(bytes, end_quote);
    if bytes.get(after_ws) != Some(&b']') {
        return (MemberAccess::Dynamic, inside_start);
    }
    let literal = &expr[pos + 1..end_quote - 1];
    (MemberAccess::Static(literal), after_ws + 1)
}

fn skip_quoted_literal(bytes: &[u8], start: usize) -> usize {
    let quote = bytes[start];
    let mut pos = start + 1;
    while pos < bytes.len() {
        if bytes[pos] == b'\\' && pos + 1 < bytes.len() {
            pos += 2;
            continue;
        }
        if bytes[pos] == quote {
            return pos + 1;
        }
        pos += 1;
    }
    bytes.len()
}

fn skip_ascii_ws(bytes: &[u8], mut pos: usize) -> usize {
    while pos < bytes.len() && bytes[pos].is_ascii_whitespace() {
        pos += 1;
    }
    pos
}

fn is_js_ident_start(byte: u8) -> bool {
    byte.is_ascii_alphabetic() || byte == b'_' || byte == b'$'
}

fn is_js_ident_continue(byte: u8) -> bool {
    byte.is_ascii_alphanumeric() || byte == b'_' || byte == b'$'
}

fn read_js_ident(text: &str, start: usize) -> (&str, usize) {
    let bytes = text.as_bytes();
    let mut end = start + 1;
    while end < bytes.len() && is_js_ident_continue(bytes[end]) {
        end += 1;
    }
    (&text[start..end], end)
}

#[cfg(test)]
mod tests {
    use codeint_model::{ImportedNames, RepoPath};

    use super::extract_exports;

    #[test]
    fn records_ts_import_type_symbol_imports_and_export_aliases() {
        let path = RepoPath::new("src/mod.ts").expect("valid path");
        let source = concat!(
            r#"export type Remote = import("external-types").User;"#,
            "\n",
            r#"export type Local = import("./types").User;"#,
            "\n",
            "enum State { Open, Closed }\n",
            "export { State as Status };\n",
            "class Foo { bar() {} }\n",
            "export { Foo as PublicFoo };\n",
        );
        let fe = extract_exports(&path, source)
            .expect("extract")
            .expect("file exports");

        assert!(fe.symbol_imports.iter().any(|imp| {
            imp.specifier == "external-types"
                && imp.is_type_only
                && imp.names == ImportedNames::Named(vec!["User".to_owned()])
        }));
        assert!(fe.symbol_imports.iter().any(|imp| {
            imp.specifier == "./types"
                && imp.is_type_only
                && imp.names == ImportedNames::Named(vec!["User".to_owned()])
        }));
        assert_eq!(
            fe.export_aliases.get("Status").map(String::as_str),
            Some("State")
        );
        assert_eq!(
            fe.export_aliases.get("PublicFoo").map(String::as_str),
            Some("Foo")
        );
        assert!(fe.enums.iter().any(|e| e.name == "State" && e.exported));
        assert!(fe.classes.iter().any(|c| c.name == "Foo" && c.exported));
    }

    fn assert_ns_members(fe: &codeint_model::FileExports, specifier: &str, expected: &[&str]) {
        let ns = fe
            .symbol_imports
            .iter()
            .find(|imp| imp.specifier == specifier)
            .expect("namespace import");
        assert_eq!(
            ns.names,
            ImportedNames::Namespace {
                members: expected.iter().map(|s| (*s).to_owned()).collect(),
                escapes: false,
            }
        );
    }

    #[test]
    fn vue_template_credits_namespace_members_and_named_imports() {
        let path = RepoPath::new("src/App.vue").expect("valid path");
        let source = concat!(
            "<script setup lang=\"ts\">\n",
            "import * as helpers from './helpers';\n",
            "import { formatTitle } from './title';\n",
            "import MyButton from './MyButton.vue';\n",
            "</script>\n",
            "<template>\n",
            "  <div class=\"helpers-box\">\n",
            "    {{ helpers.formatDate(now) }}\n",
            "    {{ helpers?.formatTime(now) }}\n",
            "    {{ helpers['formatIso'](now) }}\n",
            "    {{ formatTitle() }}\n",
            "    <my-button />\n",
            "  </div>\n",
            "</template>\n",
        );
        let fe = extract_exports(&path, source)
            .expect("extract")
            .expect("file exports");

        assert_ns_members(&fe, "./helpers", &["formatDate", "formatIso", "formatTime"]);
        assert!(fe.imported_symbol_usages.iter().any(|usage| {
            usage.specifier == "./title" && usage.imported_name == "formatTitle" && usage.escapes
        }));
        assert!(fe.imported_symbol_usages.iter().any(|usage| {
            usage.specifier == "./MyButton.vue" && usage.imported_name == "default" && usage.escapes
        }));
    }

    #[test]
    fn vue_template_directive_and_chained_namespace_member_credit() {
        let path = RepoPath::new("src/Panel.vue").expect("valid path");
        let source = concat!(
            "<script setup lang=\"ts\">\n",
            "import * as helpers from './helpers';\n",
            "import MyCard from './MyCard.vue';\n",
            "</script>\n",
            "<template>\n",
            "  <MyCard :title='helpers[\"formatShort\"]()' @click=\"helpers.Status.Active\" />\n",
            "</template>\n",
        );
        let fe = extract_exports(&path, source)
            .expect("extract")
            .expect("file exports");

        assert_ns_members(&fe, "./helpers", &["Status", "formatShort"]);
        assert!(fe.imported_symbol_usages.iter().any(|usage| {
            usage.specifier == "./helpers"
                && usage.imported_name == "Status"
                && usage.members == vec!["Active".to_owned()]
        }));
        assert!(fe.imported_symbol_usages.iter().any(|usage| {
            usage.specifier == "./MyCard.vue" && usage.imported_name == "default" && usage.escapes
        }));
    }
}
