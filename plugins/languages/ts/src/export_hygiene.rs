use std::collections::{BTreeMap, BTreeSet, HashSet};

use codeint_model::{DuplicateExportAlias, PrivateTypeLeak, ReExportEdge, ReExportKind};
use oxc_ast::ast::{
    ArrowFunctionExpression, BindingPattern, Class, ClassElement, Declaration,
    ExportDefaultDeclarationKind, Expression, Function, FunctionBody, Program, PropertyKey,
    Statement, TSAccessibility, TSClassImplements, TSInterfaceHeritage, TSTypeName,
    TSTypeParameterDeclaration, TSTypeReference, VariableDeclarator,
};
use oxc_ast_visit::{Visit, walk};

pub(crate) struct AliasCandidate<'a> {
    pub(crate) exported_name: &'a str,
    pub(crate) local_name: Option<&'a str>,
    pub(crate) line: u32,
}

pub(crate) fn collect_duplicate_export_aliases(
    candidates: &[AliasCandidate<'_>],
    re_exports: &[ReExportEdge],
) -> Vec<DuplicateExportAlias> {
    let mut by_local: BTreeMap<&str, BTreeMap<&str, u32>> = BTreeMap::new();
    for item in candidates {
        let Some(local) = item.local_name else {
            continue;
        };
        let entry = by_local.entry(local).or_default();
        entry
            .entry(item.exported_name)
            .and_modify(|existing| *existing = (*existing).min(item.line))
            .or_insert(item.line);
    }

    let mut out = Vec::new();
    for (binding, exported_map) in by_local {
        push_alias_if_duplicate(binding, exported_map, &mut out);
    }

    let mut by_re_export: BTreeMap<(&str, &str), BTreeMap<&str, u32>> = BTreeMap::new();
    for edge in re_exports {
        if let ReExportKind::Named {
            source_name,
            exported_name,
            ..
        } = &edge.kind
        {
            let entry = by_re_export
                .entry((edge.specifier.as_str(), source_name.as_str()))
                .or_default();
            entry
                .entry(exported_name.as_str())
                .and_modify(|existing| *existing = (*existing).min(edge.line))
                .or_insert(edge.line);
        }
    }
    for ((_, source_name), exported_map) in by_re_export {
        push_alias_if_duplicate(source_name, exported_map, &mut out);
    }

    out.sort_by(|left, right| {
        (left.line, &left.binding, &left.aliases).cmp(&(right.line, &right.binding, &right.aliases))
    });
    out
}

fn push_alias_if_duplicate(
    binding: &str,
    exported_map: BTreeMap<&str, u32>,
    out: &mut Vec<DuplicateExportAlias>,
) {
    if exported_map.len() < 2 {
        return;
    }
    let mut lines: Vec<u32> = exported_map.values().copied().collect();
    lines.sort_unstable();
    let line = lines.get(1).copied().unwrap_or(lines[0]);
    let aliases = exported_map.keys().map(|name| (*name).to_owned()).collect();
    out.push(DuplicateExportAlias {
        binding: binding.to_owned(),
        aliases,
        line,
    });
}

pub(crate) fn collect_private_type_leaks(
    program: &Program<'_>,
    line_of: &dyn Fn(u32) -> u32,
    exported_local_names: &HashSet<String>,
) -> Vec<PrivateTypeLeak> {
    let private_types = collect_private_type_names(program, exported_local_names);
    if private_types.is_empty() {
        return Vec::new();
    }

    let mut collector = SignatureLeakCollector {
        private_types: &private_types,
        line_of,
        current_export: String::new(),
        shadowed: Vec::new(),
        leaks: BTreeMap::new(),
    };

    for stmt in &program.body {
        match stmt {
            Statement::ExportDeclaration(decl) => {
                collector.check_declaration(&decl.declaration);
            }
            Statement::ExportDefaultDeclaration(decl) => {
                collector.check_default_declaration(&decl.declaration);
            }
            _ => {
                if let Some(decl) = stmt.as_declaration() {
                    collector.check_locally_exported_declaration(decl, exported_local_names);
                }
            }
        }
    }

    let mut leaks: Vec<PrivateTypeLeak> = collector
        .leaks
        .into_iter()
        .map(|((export_name, leaked_type), line)| PrivateTypeLeak {
            export_name,
            leaked_type,
            line,
        })
        .collect();
    leaks.sort_by(|left, right| {
        (left.line, &left.export_name, &left.leaked_type).cmp(&(
            right.line,
            &right.export_name,
            &right.leaked_type,
        ))
    });
    leaks
}

fn collect_private_type_names(
    program: &Program<'_>,
    exported_local_names: &HashSet<String>,
) -> HashSet<String> {
    let mut names = HashSet::new();
    for stmt in &program.body {
        let Some(decl) = stmt.as_declaration() else {
            continue;
        };
        let declared = match decl {
            Declaration::TSTypeAliasDeclaration(d) => Some(d.id.name.as_str()),
            Declaration::TSInterfaceDeclaration(d) => Some(d.id.name.as_str()),
            Declaration::TSEnumDeclaration(d) => Some(d.id.name.as_str()),
            Declaration::ClassDeclaration(d) => d.id.as_ref().map(|id| id.name.as_str()),
            _ => None,
        };
        if let Some(name) = declared
            && !exported_local_names.contains(name)
        {
            names.insert(name.to_owned());
        }
    }
    names
}

struct SignatureLeakCollector<'a> {
    private_types: &'a HashSet<String>,
    line_of: &'a dyn Fn(u32) -> u32,
    current_export: String,
    shadowed: Vec<BTreeSet<String>>,
    leaks: BTreeMap<(String, String), u32>,
}

impl<'a> SignatureLeakCollector<'a> {
    fn is_shadowed(&self, name: &str) -> bool {
        self.shadowed.iter().any(|scope| scope.contains(name))
    }

    fn record_type_name(&mut self, name: &str, offset: u32) {
        if self.current_export.is_empty()
            || !self.private_types.contains(name)
            || self.is_shadowed(name)
        {
            return;
        }
        let line = (self.line_of)(offset);
        self.leaks
            .entry((self.current_export.clone(), name.to_owned()))
            .and_modify(|existing| *existing = (*existing).min(line))
            .or_insert(line);
    }

    fn push_type_params(&mut self, params: Option<&TSTypeParameterDeclaration<'_>>) -> bool {
        let Some(params) = params else {
            return false;
        };
        let scope: BTreeSet<String> = params
            .params
            .iter()
            .map(|param| param.name.name.as_str().to_owned())
            .collect();
        self.shadowed.push(scope);
        true
    }

    fn pop_type_params(&mut self, pushed: bool) {
        if pushed {
            self.shadowed.pop();
        }
    }

    fn with_export<F: FnOnce(&mut Self)>(&mut self, name: &str, f: F) {
        let previous = std::mem::replace(&mut self.current_export, name.to_owned());
        f(self);
        self.current_export = previous;
    }

    fn check_locally_exported_declaration(
        &mut self,
        decl: &Declaration<'a>,
        exported_local_names: &HashSet<String>,
    ) {
        match decl {
            Declaration::VariableDeclaration(var_decl) => {
                for declarator in &var_decl.declarations {
                    if let Some(name) = first_binding_name(&declarator.id)
                        && exported_local_names.contains(name)
                    {
                        self.with_export(name, |this| this.check_declarator(declarator));
                    }
                }
            }
            _ => {
                if let Some(name) = declaration_primary_name(decl)
                    && exported_local_names.contains(name)
                {
                    self.check_declaration(decl);
                }
            }
        }
    }

    fn check_default_declaration(&mut self, decl: &ExportDefaultDeclarationKind<'a>) {
        self.with_export("default", |this| match decl {
            ExportDefaultDeclarationKind::FunctionDeclaration(func) => {
                this.check_function_signature(func);
            }
            ExportDefaultDeclarationKind::ClassDeclaration(class) => {
                this.check_class_signature(class);
            }
            ExportDefaultDeclarationKind::TSInterfaceDeclaration(iface) => {
                this.check_interface_signature(iface);
            }
            ExportDefaultDeclarationKind::ArrowFunctionExpression(arrow) => {
                this.check_arrow_signature(arrow);
            }
            ExportDefaultDeclarationKind::FunctionExpression(func) => {
                this.check_function_signature(func);
            }
            _ => {}
        });
    }

    fn check_declaration(&mut self, decl: &Declaration<'a>) {
        match decl {
            Declaration::FunctionDeclaration(func) => {
                if let Some(id) = &func.id {
                    self.with_export(id.name.as_str(), |this| this.check_function_signature(func));
                }
            }
            Declaration::TSTypeAliasDeclaration(alias) => {
                self.with_export(alias.id.name.as_str(), |this| {
                    this.check_type_alias_signature(alias);
                });
            }
            Declaration::TSInterfaceDeclaration(iface) => {
                self.with_export(iface.id.name.as_str(), |this| {
                    this.check_interface_signature(iface);
                });
            }
            Declaration::ClassDeclaration(class) => {
                if let Some(id) = &class.id {
                    self.with_export(id.name.as_str(), |this| this.check_class_signature(class));
                }
            }
            Declaration::VariableDeclaration(var_decl) => {
                self.check_variable_declaration(var_decl);
            }
            _ => {}
        }
    }

    fn check_type_alias_signature(&mut self, alias: &oxc_ast::ast::TSTypeAliasDeclaration<'a>) {
        let pushed = self.push_type_params(alias.type_parameters.as_deref());
        if let Some(tp) = &alias.type_parameters {
            self.visit_ts_type_parameter_declaration(tp);
        }
        self.visit_ts_type(&alias.type_annotation);
        self.pop_type_params(pushed);
    }

    fn check_interface_signature(&mut self, iface: &oxc_ast::ast::TSInterfaceDeclaration<'a>) {
        let pushed = self.push_type_params(iface.type_parameters.as_deref());
        if let Some(tp) = &iface.type_parameters {
            self.visit_ts_type_parameter_declaration(tp);
        }
        for heritage in &iface.extends {
            self.visit_ts_interface_heritage(heritage);
        }
        self.visit_ts_interface_body(&iface.body);
        self.pop_type_params(pushed);
    }

    fn check_variable_declaration(&mut self, var_decl: &oxc_ast::ast::VariableDeclaration<'a>) {
        for declarator in &var_decl.declarations {
            if let Some(name) = first_binding_name(&declarator.id) {
                self.with_export(name, |this| this.check_declarator(declarator));
            }
        }
    }

    fn check_declarator(&mut self, declarator: &VariableDeclarator<'a>) {
        if let Some(ann) = &declarator.type_annotation {
            self.visit_ts_type_annotation(ann);
        }
        if let Some(init) = &declarator.init {
            match init {
                Expression::ArrowFunctionExpression(arrow) => self.check_arrow_signature(arrow),
                Expression::FunctionExpression(func) => self.check_function_signature(func),
                _ => {}
            }
        }
    }

    fn check_function_signature(&mut self, func: &Function<'a>) {
        let pushed = self.push_type_params(func.type_parameters.as_deref());
        if let Some(tp) = &func.type_parameters {
            self.visit_ts_type_parameter_declaration(tp);
        }
        if let Some(this_param) = &func.this_param {
            self.visit_ts_this_parameter(this_param);
        }
        self.visit_formal_parameters(&func.params);
        if let Some(ret) = &func.return_type {
            self.visit_ts_type_annotation(ret);
        }
        self.pop_type_params(pushed);
    }

    fn check_arrow_signature(&mut self, arrow: &ArrowFunctionExpression<'a>) {
        let pushed = self.push_type_params(arrow.type_parameters.as_deref());
        if let Some(tp) = &arrow.type_parameters {
            self.visit_ts_type_parameter_declaration(tp);
        }
        self.visit_formal_parameters(&arrow.params);
        if let Some(ret) = &arrow.return_type {
            self.visit_ts_type_annotation(ret);
        }
        self.pop_type_params(pushed);
    }

    fn check_class_signature(&mut self, class: &Class<'a>) {
        let pushed = self.push_type_params(class.type_parameters.as_deref());
        if let Some(tp) = &class.type_parameters {
            self.visit_ts_type_parameter_declaration(tp);
        }
        if let Some(heritage) = &class.heritage {
            if let Expression::Identifier(id) = &heritage.expression {
                self.record_type_name(id.name.as_str(), id.span.start);
            }
            if let Some(args) = &heritage.type_arguments {
                self.visit_ts_type_parameter_instantiation(args);
            }
        }
        for imp in &class.implements {
            self.visit_ts_class_implements(imp);
        }
        for element in &class.body.body {
            self.check_class_element(element);
        }
        self.pop_type_params(pushed);
    }

    fn check_class_element(&mut self, element: &ClassElement<'a>) {
        match element {
            ClassElement::PropertyDefinition(prop) => {
                if is_private_member(prop.accessibility, &prop.key) {
                    return;
                }
                if let Some(ann) = &prop.type_annotation {
                    self.visit_ts_type_annotation(ann);
                }
            }
            ClassElement::MethodDefinition(method) => {
                if is_private_member(method.accessibility, &method.key) {
                    return;
                }
                self.check_function_signature(&method.value);
            }
            ClassElement::AccessorProperty(acc) => {
                if is_private_member(acc.accessibility, &acc.key) {
                    return;
                }
                if let Some(ann) = &acc.type_annotation {
                    self.visit_ts_type_annotation(ann);
                }
            }
            _ => {}
        }
    }
}

fn is_private_member(accessibility: Option<TSAccessibility>, key: &PropertyKey<'_>) -> bool {
    matches!(accessibility, Some(TSAccessibility::Private))
        || matches!(key, PropertyKey::PrivateIdentifier(_))
}

fn declaration_primary_name<'a>(decl: &'a Declaration<'a>) -> Option<&'a str> {
    match decl {
        Declaration::TSTypeAliasDeclaration(d) => Some(d.id.name.as_str()),
        Declaration::TSInterfaceDeclaration(d) => Some(d.id.name.as_str()),
        Declaration::TSEnumDeclaration(d) => Some(d.id.name.as_str()),
        Declaration::FunctionDeclaration(d) => d.id.as_ref().map(|id| id.name.as_str()),
        Declaration::ClassDeclaration(d) => d.id.as_ref().map(|id| id.name.as_str()),
        _ => None,
    }
}

fn first_binding_name<'a>(pattern: &'a BindingPattern<'a>) -> Option<&'a str> {
    match pattern {
        BindingPattern::BindingIdentifier(id) => Some(id.name.as_str()),
        BindingPattern::AssignmentPattern(assign) => first_binding_name(&assign.left),
        _ => None,
    }
}

impl SignatureLeakCollector<'_> {
    fn record_ts_type_name(&mut self, type_name: &TSTypeName<'_>) {
        if let TSTypeName::IdentifierReference(id) = type_name {
            self.record_type_name(id.name.as_str(), id.span.start);
        }
    }
}

impl<'a> Visit<'a> for SignatureLeakCollector<'_> {
    fn visit_function_body(&mut self, _body: &FunctionBody<'a>) {}

    fn visit_ts_type_reference(&mut self, ty: &TSTypeReference<'a>) {
        self.record_ts_type_name(&ty.type_name);
        walk::walk_ts_type_reference(self, ty);
    }

    fn visit_ts_interface_heritage(&mut self, heritage: &TSInterfaceHeritage<'a>) {
        self.record_ts_type_name(&heritage.type_name);
        walk::walk_ts_interface_heritage(self, heritage);
    }

    fn visit_ts_class_implements(&mut self, imp: &TSClassImplements<'a>) {
        self.record_ts_type_name(&imp.expression);
        walk::walk_ts_class_implements(self, imp);
    }

    fn visit_ts_function_type(&mut self, ty: &oxc_ast::ast::TSFunctionType<'a>) {
        let pushed = self.push_type_params(ty.type_parameters.as_deref());
        walk::walk_ts_function_type(self, ty);
        self.pop_type_params(pushed);
    }

    fn visit_ts_method_signature(&mut self, sig: &oxc_ast::ast::TSMethodSignature<'a>) {
        let pushed = self.push_type_params(sig.type_parameters.as_deref());
        walk::walk_ts_method_signature(self, sig);
        self.pop_type_params(pushed);
    }

    fn visit_ts_call_signature_declaration(
        &mut self,
        sig: &oxc_ast::ast::TSCallSignatureDeclaration<'a>,
    ) {
        let pushed = self.push_type_params(sig.type_parameters.as_deref());
        walk::walk_ts_call_signature_declaration(self, sig);
        self.pop_type_params(pushed);
    }

    fn visit_ts_construct_signature_declaration(
        &mut self,
        sig: &oxc_ast::ast::TSConstructSignatureDeclaration<'a>,
    ) {
        let pushed = self.push_type_params(sig.type_parameters.as_deref());
        walk::walk_ts_construct_signature_declaration(self, sig);
        self.pop_type_params(pushed);
    }

    fn visit_ts_mapped_type(&mut self, ty: &oxc_ast::ast::TSMappedType<'a>) {
        self.visit_ts_type(&ty.constraint);
        let mut scope = BTreeSet::new();
        scope.insert(ty.key.name.as_str().to_owned());
        self.shadowed.push(scope);
        if let Some(name_type) = &ty.name_type {
            self.visit_ts_type(name_type);
        }
        if let Some(type_annotation) = &ty.type_annotation {
            self.visit_ts_type(type_annotation);
        }
        self.shadowed.pop();
    }
}

#[cfg(test)]
mod tests {
    use std::collections::HashSet;

    use oxc_allocator::Allocator;
    use oxc_parser::Parser;
    use oxc_span::SourceType;

    use super::collect_private_type_leaks;

    fn leaks_in(source: &str, exported: &[&str]) -> Vec<(String, String)> {
        let allocator = Allocator::default();
        let parsed = Parser::new(&allocator, source, SourceType::ts()).parse();
        assert!(parsed.diagnostics.is_empty());
        let exported_names: HashSet<String> =
            exported.iter().map(|name| (*name).to_owned()).collect();
        collect_private_type_leaks(&parsed.program, &|_| 1, &exported_names)
            .into_iter()
            .map(|leak| (leak.export_name, leak.leaked_type))
            .collect()
    }

    #[test]
    fn mapped_type_parameter_shadows_private_type_name() {
        let source = r#"
type Key = string;
export type Project = { [Key in "a" | "b"]: Key };
"#;
        assert!(leaks_in(source, &["Project"]).is_empty());
    }

    #[test]
    fn mapped_type_still_reports_unshadowed_private_type_leak() {
        let source = r#"
type Key = string;
export type Leak = { [K in "a"]: Key };
"#;
        assert_eq!(
            leaks_in(source, &["Leak"]),
            vec![("Leak".to_owned(), "Key".to_owned())]
        );
    }

    #[test]
    fn mapped_type_constraint_is_checked_outside_binder_scope() {
        let source = r#"
type Key = "a" | "b";
export type LeakConstraint = { [Key in Key]: Key };
"#;
        assert_eq!(
            leaks_in(source, &["LeakConstraint"]),
            vec![("LeakConstraint".to_owned(), "Key".to_owned())]
        );
    }
}
