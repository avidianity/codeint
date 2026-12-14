use std::collections::{BTreeMap, BTreeSet, HashMap, HashSet};

use codeint_model::language::ImportKind;
use codeint_model::{
    ExportKind, ExportSymbol, FileExports, ImportedNames, LowerError, ReExportEdge, ReExportKind,
    RepoPath, SymbolImport,
};
use oxc_allocator::Allocator;
use oxc_ast::ast::{
    BindingPattern, CallExpression, ComputedMemberExpression, Declaration, ExportAllDeclaration,
    ExportDefaultDeclaration, ExportDefaultDeclarationKind, ExportFromDeclaration,
    ExportNamedDeclaration, Expression, IdentifierReference, ImportDeclarationSpecifier,
    ImportExpression, JSXIdentifier, JSXMemberExpression, JSXMemberExpressionObject, Program,
    PropertyKey, Statement, StaticMemberExpression, TSImportEqualsDeclaration, TSModuleReference,
    TSQualifiedName, TSTypeName, VariableDeclarator,
};
use oxc_ast_visit::{Visit, walk};
use oxc_parser::Parser;
use oxc_span::{GetSpan, SourceType};

use crate::export_hygiene::{
    AliasCandidate, collect_duplicate_export_aliases, collect_private_type_leaks,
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
    extract_script_exports(text, st).map(Some)
}

fn extract_sfc_exports(path: &str, text: &str) -> Result<Option<FileExports>, LowerError> {
    let extracted = sfc::extract(path, text).map_err(LowerError::from)?;
    let mut combined = FileExports::default();
    for block in extracted.scripts {
        let padded = pad_lines(block.start_line, block.body);
        let part = extract_script_exports(&padded, block.source_type)?;
        combined.exports.extend(part.exports);
        combined.symbol_imports.extend(part.symbol_imports);
        combined.re_exports.extend(part.re_exports);
        combined
            .duplicate_export_aliases
            .extend(part.duplicate_export_aliases);
        combined.private_type_leaks.extend(part.private_type_leaks);
    }
    Ok(Some(combined))
}

fn extract_script_exports(text: &str, source_type: SourceType) -> Result<FileExports, LowerError> {
    nesting::check_nesting_depth(text).map_err(LowerError::from)?;
    let allocator = Allocator::default();
    let parsed = Parser::new(&allocator, text, source_type).parse();
    if !parsed.diagnostics.is_empty() {
        return Ok(FileExports::default());
    }
    Ok(collect_file_exports(&parsed.program, text))
}

pub(crate) struct LineIndex {
    line_starts: Vec<u32>,
}

impl LineIndex {
    fn new(text: &str) -> Self {
        let mut line_starts = vec![0u32];
        for (idx, byte) in text.bytes().enumerate() {
            if byte == b'\n'
                && let Ok(next) = u32::try_from(idx + 1)
            {
                line_starts.push(next);
            }
        }
        Self { line_starts }
    }

    pub(crate) fn line_of(&self, offset: u32) -> u32 {
        let idx = self.line_starts.partition_point(|&start| start <= offset);
        u32::try_from(idx.max(1)).unwrap_or(u32::MAX)
    }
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
    imported_locals: HashSet<String>,
}

fn collect_file_exports(program: &Program<'_>, text: &str) -> FileExports {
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

    let ns_locals: BTreeMap<String, NamespaceUsage> = collected
        .namespace_imports
        .iter()
        .map(|(local, _, _)| (local.clone(), NamespaceUsage::default()))
        .collect();
    let mut analyzer = ReferenceAnalyzer {
        referenced_names: HashSet::new(),
        namespace_usages: ns_locals,
        dynamic_imports: Vec::new(),
    };
    analyzer.visit_program(program);

    let mut symbol_imports = collected.symbol_imports;
    symbol_imports.extend(analyzer.dynamic_imports);
    for (local, specifier, is_type_only) in collected.namespace_imports {
        let usage = analyzer.namespace_usages.remove(&local).unwrap_or_default();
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
    let exported_local_names: HashSet<String> = collected
        .pending_exports
        .iter()
        .filter_map(|item| {
            item.alias_local_name
                .clone()
                .or_else(|| item.local_name.clone())
        })
        .collect();
    let private_type_leaks = collect_private_type_leaks(
        program,
        &|offset| lines.line_of(offset),
        &exported_local_names,
    );

    FileExports {
        exports: finalize_exports(
            collected.pending_exports,
            &analyzer.referenced_names,
            &collected.imported_locals,
        ),
        symbol_imports,
        re_exports: collected.re_exports,
        duplicate_export_aliases,
        private_type_leaks,
    }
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

fn merge_tags(base: &[String], extra: Option<&Vec<String>>) -> Vec<String> {
    let mut combined = base.to_vec();
    if let Some(extra_tags) = extra {
        for tag in extra_tags {
            if !combined.contains(tag) {
                combined.push(tag.clone());
            }
        }
    }
    combined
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
                named.push(spec.imported.name().as_str().to_owned());
                imported_locals.insert(spec.local.name.as_str().to_owned());
            }
            ImportDeclarationSpecifier::ImportDefaultSpecifier(spec) => {
                named.push("default".to_owned());
                imported_locals.insert(spec.local.name.as_str().to_owned());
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

    fn record_escape(&mut self, name: &str) {
        self.referenced_names.insert(name.to_owned());
        if let Some(usage) = self.namespace_usages.get_mut(name) {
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

    fn visit_static_member_expression(&mut self, expr: &StaticMemberExpression<'a>) {
        if let Expression::Identifier(id) = &expr.object
            && self.record_ns_member(id.name.as_str(), expr.property.name.as_str())
        {
            return;
        }
        walk::walk_static_member_expression(self, expr);
    }

    fn visit_computed_member_expression(&mut self, expr: &ComputedMemberExpression<'a>) {
        if let Expression::Identifier(id) = &expr.object
            && let Some(usage) = self.namespace_usages.get_mut(id.name.as_str())
        {
            if let Some(member) = literal_text(&expr.expression) {
                usage.members.insert(member.to_owned());
            } else {
                usage.escapes = true;
            }
            self.visit_expression(&expr.expression);
            return;
        }
        walk::walk_computed_member_expression(self, expr);
    }

    fn visit_variable_declarator(&mut self, declarator: &VariableDeclarator<'a>) {
        if let Some(Expression::Identifier(init_id)) = &declarator.init
            && let BindingPattern::ObjectPattern(obj) = &declarator.id
            && let Some(usage) = self.namespace_usages.get_mut(init_id.name.as_str())
        {
            if obj.rest.is_some() {
                usage.escapes = true;
            }
            for prop in &obj.properties {
                if let Some(name) = static_property_key_name(&prop.key, prop.computed) {
                    usage.members.insert(name);
                } else {
                    usage.escapes = true;
                }
            }
            self.visit_binding_pattern(&declarator.id);
            return;
        }
        walk::walk_variable_declarator(self, declarator);
    }

    fn visit_ts_qualified_name(&mut self, name: &TSQualifiedName<'a>) {
        let handled = matches!(&name.left, TSTypeName::IdentifierReference(id) if self.record_ns_member(id.name.as_str(), name.right.name.as_str()));
        if !handled {
            walk::walk_ts_qualified_name(self, name);
        }
    }

    fn visit_jsx_member_expression(&mut self, expr: &JSXMemberExpression<'a>) {
        let handled = matches!(&expr.object, JSXMemberExpressionObject::IdentifierReference(id) if self.record_ns_member(id.name.as_str(), expr.property.name.as_str()));
        if !handled {
            walk::walk_jsx_member_expression(self, expr);
        }
    }

    fn visit_identifier_reference(&mut self, ident: &IdentifierReference<'a>) {
        self.record_escape(ident.name.as_str());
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

fn leading_jsdoc_tags(program: &Program<'_>, text: &str, decl_start: u32) -> Vec<String> {
    let mut tags = Vec::new();
    let mut boundary = decl_start as usize;
    for comment in program.comments.iter().rev() {
        let start = comment.span.start as usize;
        let end = comment.span.end as usize;
        if end > boundary {
            continue;
        }
        if !text
            .get(end..boundary)
            .unwrap_or("")
            .chars()
            .all(char::is_whitespace)
        {
            break;
        }
        boundary = start;
        let raw = text.get(start..end).unwrap_or("");
        if raw.starts_with("/**") {
            extract_jsdoc_tags(raw, &mut tags);
        }
    }
    tags.sort();
    tags.dedup();
    tags
}

fn extract_jsdoc_tags(comment: &str, out: &mut Vec<String>) {
    let bytes = comment.as_bytes();
    for (idx, &byte) in bytes.iter().enumerate() {
        if byte == b'@'
            && is_tag_boundary(bytes, idx)
            && let Some(tag) = read_tag_name(comment, idx + 1)
        {
            out.push(tag);
        }
    }
}

fn is_tag_boundary(bytes: &[u8], at_idx: usize) -> bool {
    at_idx == 0
        || matches!(
            bytes[at_idx - 1],
            b' ' | b'\t' | b'\r' | b'\n' | b'*' | b'{'
        )
}

fn read_tag_name(comment: &str, start: usize) -> Option<String> {
    let tail = comment.get(start..)?;
    let len = tail
        .bytes()
        .take_while(|b| b.is_ascii_alphanumeric() || *b == b'_' || *b == b'-')
        .count();
    (len > 0).then(|| tail[..len].to_ascii_lowercase())
}
