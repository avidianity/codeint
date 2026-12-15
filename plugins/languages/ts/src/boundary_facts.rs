use codeint_model::{EnvRead, EnvSource, FileBoundaryFacts};
use oxc_ast::ast::{
    BindingPattern, CallExpression, ChainElement, ComputedMemberExpression, ExportAllDeclaration,
    ExportFromDeclaration, Expression, ImportDeclaration, Program, PropertyKey,
    StaticMemberExpression, VariableDeclarator,
};
use oxc_ast_visit::{Visit, walk};

use crate::runtime_imports::{is_type_only_export_from, is_type_only_import};

pub(crate) fn extract_boundary_facts(program: &Program<'_>, text: &str) -> FileBoundaryFacts {
    let mut collector = BoundaryFactsCollector {
        text,
        facts: FileBoundaryFacts::default(),
    };
    for directive in &program.directives {
        match directive.directive.as_str() {
            "use client" => collector.facts.is_use_client = true,
            "use server" => collector.facts.is_use_server = true,
            _ => {}
        }
    }
    collector.visit_program(program);
    collector.facts
}

pub(crate) fn merge_boundary_facts(target: &mut FileBoundaryFacts, other: FileBoundaryFacts) {
    target.is_use_client |= other.is_use_client;
    target.is_use_server |= other.is_use_server;
    target.imports_server_only |= other.imports_server_only;
    target.env_reads.extend(other.env_reads);
    for specifier in other.re_export_specifiers {
        if !target.re_export_specifiers.contains(&specifier) {
            target.re_export_specifiers.push(specifier);
        }
    }
}

struct BoundaryFactsCollector<'text> {
    text: &'text str,
    facts: FileBoundaryFacts,
}

impl<'text> BoundaryFactsCollector<'text> {
    fn line_of(&self, offset: u32) -> u32 {
        let end = (offset as usize).min(self.text.len());
        let before = self.text.get(..end).unwrap_or(self.text);
        (before.matches('\n').count() + 1) as u32
    }

    fn push_re_export(&mut self, specifier: &str) {
        if !self
            .facts
            .re_export_specifiers
            .iter()
            .any(|item| item == specifier)
        {
            self.facts.re_export_specifiers.push(specifier.to_owned());
        }
    }

    fn push_env_read(&mut self, source: EnvSource, variable: Option<String>, offset: u32) {
        self.facts.env_reads.push(EnvRead {
            source,
            variable,
            line: self.line_of(offset),
        });
    }
}

impl<'a> Visit<'a> for BoundaryFactsCollector<'_> {
    fn visit_import_declaration(&mut self, declaration: &ImportDeclaration<'a>) {
        if !is_type_only_import(declaration)
            && declaration.source.value.as_str() == Some("server-only")
        {
            self.facts.imports_server_only = true;
        }
    }

    fn visit_export_from_declaration(&mut self, declaration: &ExportFromDeclaration<'a>) {
        if !is_type_only_export_from(declaration)
            && let Some(specifier) = declaration.source.value.as_str()
        {
            self.push_re_export(specifier);
        }
    }

    fn visit_export_all_declaration(&mut self, declaration: &ExportAllDeclaration<'a>) {
        if !declaration.export_kind.is_type()
            && let Some(specifier) = declaration.source.value.as_str()
        {
            self.push_re_export(specifier);
        }
    }

    fn visit_call_expression(&mut self, call: &CallExpression<'a>) {
        if let Some(specifier) = call.common_js_require()
            && specifier.value.as_str() == Some("server-only")
        {
            self.facts.imports_server_only = true;
        }
        walk::walk_call_expression(self, call);
    }

    fn visit_variable_declarator(&mut self, declarator: &VariableDeclarator<'a>) {
        if let Some(init) = &declarator.init
            && let Some(source) = env_source_of(init)
            && let BindingPattern::ObjectPattern(pattern) = &declarator.id
        {
            for property in &pattern.properties {
                let variable = property_key_name(&property.key).map(str::to_owned);
                self.push_env_read(source, variable, property.span.start);
            }
            if let Some(rest) = &pattern.rest {
                self.push_env_read(source, None, rest.span.start);
            }
            self.visit_binding_pattern(&declarator.id);
            return;
        }
        walk::walk_variable_declarator(self, declarator);
    }

    fn visit_static_member_expression(&mut self, member: &StaticMemberExpression<'a>) {
        if let Some(source) = env_source_of(&member.object) {
            self.push_env_read(
                source,
                Some(member.property.name.as_str().to_owned()),
                member.span.start,
            );
            return;
        }
        if let Some(source) = env_source_of_static_member(member) {
            self.push_env_read(source, None, member.span.start);
            return;
        }
        walk::walk_static_member_expression(self, member);
    }

    fn visit_computed_member_expression(&mut self, member: &ComputedMemberExpression<'a>) {
        if let Some(source) = env_source_of(&member.object) {
            let variable = static_string_expression(&member.expression).map(str::to_owned);
            self.push_env_read(source, variable, member.span.start);
            self.visit_expression(&member.expression);
            return;
        }
        if let Some(source) = env_source_of_computed_member(member) {
            self.push_env_read(source, None, member.span.start);
            return;
        }
        walk::walk_computed_member_expression(self, member);
    }
}

fn strip_wrappers<'a>(expr: &'a Expression<'a>) -> &'a Expression<'a> {
    expr.get_inner_expression()
}

fn env_source_of(expr: &Expression<'_>) -> Option<EnvSource> {
    match strip_wrappers(expr) {
        Expression::StaticMemberExpression(member) => env_source_of_static_member(member),
        Expression::ComputedMemberExpression(member) => env_source_of_computed_member(member),
        Expression::ChainExpression(chain) => match &chain.expression {
            ChainElement::StaticMemberExpression(member) => env_source_of_static_member(member),
            ChainElement::ComputedMemberExpression(member) => env_source_of_computed_member(member),
            _ => None,
        },
        _ => None,
    }
}

fn env_source_of_static_member(member: &StaticMemberExpression<'_>) -> Option<EnvSource> {
    if member.property.name.as_str() != "env" {
        return None;
    }
    env_source_of_object(&member.object)
}

fn env_source_of_computed_member(member: &ComputedMemberExpression<'_>) -> Option<EnvSource> {
    if static_string_expression(&member.expression) != Some("env") {
        return None;
    }
    env_source_of_object(&member.object)
}

fn env_source_of_object(object: &Expression<'_>) -> Option<EnvSource> {
    match strip_wrappers(object) {
        Expression::Identifier(ident) if ident.name.as_str() == "process" => {
            Some(EnvSource::ProcessEnv)
        }
        Expression::StaticMemberExpression(inner)
            if inner.property.name.as_str() == "process" && is_global_object(&inner.object) =>
        {
            Some(EnvSource::ProcessEnv)
        }
        Expression::ComputedMemberExpression(inner)
            if static_string_expression(&inner.expression) == Some("process")
                && is_global_object(&inner.object) =>
        {
            Some(EnvSource::ProcessEnv)
        }
        Expression::ImportMeta(_) => Some(EnvSource::ImportMetaEnv),
        _ => None,
    }
}

fn is_global_object(expr: &Expression<'_>) -> bool {
    matches!(
        strip_wrappers(expr),
        Expression::Identifier(global)
            if matches!(global.name.as_str(), "globalThis" | "window")
    )
}

fn property_key_name<'a>(key: &'a PropertyKey<'a>) -> Option<&'a str> {
    match key {
        PropertyKey::StaticIdentifier(ident) => Some(ident.name.as_str()),
        PropertyKey::StringLiteral(literal) => literal.value.as_str(),
        PropertyKey::TemplateLiteral(template) if template.expressions.is_empty() => template
            .quasis
            .first()
            .and_then(|quasi| quasi.value.cooked.as_ref())
            .and_then(|cooked| cooked.as_str()),
        _ => None,
    }
}

fn static_string_expression<'a>(expr: &'a Expression<'a>) -> Option<&'a str> {
    crate::functions::static_string_literal(strip_wrappers(expr))
}

#[cfg(test)]
mod tests {
    use codeint_model::EnvSource;
    use oxc_allocator::Allocator;
    use oxc_parser::Parser;
    use oxc_span::SourceType;

    use super::extract_boundary_facts;

    fn env_reads(source: &str) -> Vec<(EnvSource, Option<String>)> {
        let allocator = Allocator::default();
        let parsed = Parser::new(&allocator, source, SourceType::ts()).parse();
        assert!(parsed.diagnostics.is_empty());
        extract_boundary_facts(&parsed.program, source)
            .env_reads
            .into_iter()
            .map(|read| (read.source, read.variable))
            .collect()
    }

    #[test]
    fn computed_env_accesses_match_dot_notation_controls() {
        let dot_control = env_reads(
            r#"
const a = process.env.DB_PASSWORD;
const b = globalThis.process.env.DB_PASSWORD;
const c = import.meta.env.SECRET;
"#,
        );
        let computed = env_reads(
            r#"
const a = process["env"].DB_PASSWORD;
const b = globalThis["process"]["env"].DB_PASSWORD;
const c = import.meta["env"].SECRET;
"#,
        );
        assert_eq!(computed, dot_control);
        assert_eq!(
            env_reads(r#"const x = process["env"]["DB_PASSWORD"];"#),
            vec![(EnvSource::ProcessEnv, Some("DB_PASSWORD".to_owned()))]
        );
        assert_eq!(
            env_reads(r#"const raw = process["env"];"#),
            vec![(EnvSource::ProcessEnv, None)]
        );
    }
}
