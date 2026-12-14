use std::collections::HashSet;

use codeint_model::{
    ClassDecl, ClassMemberDecl, EnumDecl, EnumMemberDecl, MemberKind, MemberVisibility,
};
use oxc_ast::ast::{
    Class, ClassElement, Declaration, ExportDefaultDeclarationKind, Expression, MethodDefinition,
    MethodDefinitionKind, Program, PropertyKey, Statement, TSAccessibility, TSEnumDeclaration,
    TSEnumMemberName, TSTypeName,
};

pub(crate) struct LineIndex {
    line_starts: Vec<u32>,
}

impl LineIndex {
    pub(crate) fn new(text: &str) -> Self {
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

pub(crate) fn merge_tags(base: &[String], extra: Option<&Vec<String>>) -> Vec<String> {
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

pub(crate) fn leading_jsdoc_tags(
    program: &Program<'_>,
    text: &str,
    decl_start: u32,
) -> Vec<String> {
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

pub(crate) fn collect_member_declarations(
    program: &Program<'_>,
    text: &str,
    lines: &LineIndex,
    exported_locals: &HashSet<String>,
) -> (Vec<EnumDecl>, Vec<ClassDecl>) {
    let mut enums = Vec::new();
    let mut classes = Vec::new();
    for stmt in &program.body {
        collect_statement_members(
            stmt,
            program,
            text,
            lines,
            exported_locals,
            &mut enums,
            &mut classes,
        );
    }
    (enums, classes)
}

fn collect_statement_members(
    stmt: &Statement<'_>,
    program: &Program<'_>,
    text: &str,
    lines: &LineIndex,
    exported_locals: &HashSet<String>,
    enums: &mut Vec<EnumDecl>,
    classes: &mut Vec<ClassDecl>,
) {
    match stmt {
        Statement::TSEnumDeclaration(decl) => {
            let tags = leading_jsdoc_tags(program, text, decl.span.start);
            let exported = exported_locals.contains(decl.id.name.as_str());
            enums.push(extract_enum(decl, exported, tags, program, text, lines));
        }
        Statement::ClassDeclaration(decl) => {
            let tags = leading_jsdoc_tags(program, text, decl.span.start);
            let exported = decl
                .id
                .as_ref()
                .is_some_and(|id| exported_locals.contains(id.name.as_str()));
            if let Some(class) = extract_class(decl, exported, None, tags, program, text, lines) {
                classes.push(class);
            }
        }
        Statement::ExportDeclaration(export_decl) => {
            let outer_tags = leading_jsdoc_tags(program, text, export_decl.span.start);
            collect_exported_declaration_members(
                &export_decl.declaration,
                &outer_tags,
                program,
                text,
                lines,
                enums,
                classes,
            );
        }
        Statement::ExportDefaultDeclaration(export_decl) => {
            if let ExportDefaultDeclarationKind::ClassDeclaration(decl) = &export_decl.declaration {
                let outer_tags = leading_jsdoc_tags(program, text, export_decl.span.start);
                let inner_tags = leading_jsdoc_tags(program, text, decl.span.start);
                let tags = merge_tags(&outer_tags, Some(&inner_tags));
                if let Some(class) =
                    extract_class(decl, true, Some("default"), tags, program, text, lines)
                {
                    classes.push(class);
                }
            }
        }
        _ => {}
    }
}

fn collect_exported_declaration_members(
    declaration: &Declaration<'_>,
    outer_tags: &[String],
    program: &Program<'_>,
    text: &str,
    lines: &LineIndex,
    enums: &mut Vec<EnumDecl>,
    classes: &mut Vec<ClassDecl>,
) {
    match declaration {
        Declaration::TSEnumDeclaration(decl) => {
            let inner_tags = leading_jsdoc_tags(program, text, decl.span.start);
            let tags = merge_tags(outer_tags, Some(&inner_tags));
            enums.push(extract_enum(decl, true, tags, program, text, lines));
        }
        Declaration::ClassDeclaration(decl) => {
            let inner_tags = leading_jsdoc_tags(program, text, decl.span.start);
            let tags = merge_tags(outer_tags, Some(&inner_tags));
            if let Some(class) = extract_class(decl, true, None, tags, program, text, lines) {
                classes.push(class);
            }
        }
        _ => {}
    }
}

fn extract_enum(
    decl: &TSEnumDeclaration<'_>,
    exported: bool,
    tags: Vec<String>,
    program: &Program<'_>,
    text: &str,
    lines: &LineIndex,
) -> EnumDecl {
    let mut members = Vec::new();
    for member in &decl.body.members {
        let Some(name) = enum_member_name(&member.id) else {
            continue;
        };
        members.push(EnumMemberDecl {
            name,
            line: lines.line_of(member.span.start),
            tags: leading_jsdoc_tags(program, text, member.span.start),
        });
    }
    EnumDecl {
        name: decl.id.name.as_str().to_owned(),
        line: lines.line_of(decl.span.start),
        exported,
        tags,
        members,
    }
}

fn enum_member_name(name: &TSEnumMemberName<'_>) -> Option<String> {
    match name {
        TSEnumMemberName::Identifier(id) => Some(id.name.as_str().to_owned()),
        TSEnumMemberName::String(lit) | TSEnumMemberName::ComputedString(lit) => {
            lit.value.as_str().map(str::to_owned)
        }
        TSEnumMemberName::ComputedTemplateString(_) => None,
    }
}

fn extract_class(
    decl: &Class<'_>,
    exported: bool,
    fallback_name: Option<&str>,
    tags: Vec<String>,
    program: &Program<'_>,
    text: &str,
    lines: &LineIndex,
) -> Option<ClassDecl> {
    let name = decl
        .id
        .as_ref()
        .map(|id| id.name.as_str().to_owned())
        .or_else(|| fallback_name.map(str::to_owned))?;
    let extends = decl
        .heritage
        .as_ref()
        .and_then(|heritage| expression_type_name(&heritage.expression));
    let implements = decl
        .implements
        .iter()
        .filter_map(|imp| ts_type_name_string(&imp.expression))
        .collect();
    let mut members = Vec::new();
    for element in &decl.body.body {
        if let Some(member) = extract_class_element(element, program, text, lines) {
            members.push(member);
        }
    }
    Some(ClassDecl {
        name,
        line: lines.line_of(decl.span.start),
        exported,
        extends,
        implements,
        has_decorator: !decl.decorators.is_empty(),
        tags,
        members,
    })
}

fn extract_class_element(
    element: &ClassElement<'_>,
    program: &Program<'_>,
    text: &str,
    lines: &LineIndex,
) -> Option<ClassMemberDecl> {
    macro_rules! extract_prop {
        ($prop:expr) => {
            build_property_member(
                (&$prop.key, $prop.computed, $prop.span.start),
                (
                    $prop.accessibility,
                    $prop.r#static,
                    !$prop.decorators.is_empty(),
                ),
                program,
                text,
                lines,
            )
        };
    }
    match element {
        ClassElement::MethodDefinition(method) => {
            extract_method_definition(method, program, text, lines)
        }
        ClassElement::PropertyDefinition(prop) => extract_prop!(prop),
        ClassElement::AccessorProperty(prop) => extract_prop!(prop),
        ClassElement::StaticBlock(_) | ClassElement::TSIndexSignature(_) => None,
    }
}

fn build_property_member(
    (key, computed, span_start): (&PropertyKey<'_>, bool, u32),
    (accessibility, is_static, has_decorator): (Option<TSAccessibility>, bool, bool),
    program: &Program<'_>,
    text: &str,
    lines: &LineIndex,
) -> Option<ClassMemberDecl> {
    let (name, is_private_ident) = class_property_key(key, computed)?;
    Some(ClassMemberDecl {
        name,
        kind: MemberKind::ClassProperty,
        line: lines.line_of(span_start),
        visibility: map_visibility(accessibility, is_private_ident),
        is_static,
        has_decorator,
        tags: leading_jsdoc_tags(program, text, span_start),
    })
}

fn extract_method_definition(
    method: &MethodDefinition<'_>,
    program: &Program<'_>,
    text: &str,
    lines: &LineIndex,
) -> Option<ClassMemberDecl> {
    let kind = match method.kind {
        MethodDefinitionKind::Constructor => return None,
        MethodDefinitionKind::Method => MemberKind::ClassMethod,
        MethodDefinitionKind::Get => MemberKind::ClassGetter,
        MethodDefinitionKind::Set => MemberKind::ClassSetter,
    };
    let (name, is_private_ident) = class_property_key(&method.key, method.computed)?;
    Some(ClassMemberDecl {
        name,
        kind,
        line: lines.line_of(method.span.start),
        visibility: map_visibility(method.accessibility, is_private_ident),
        is_static: method.r#static,
        has_decorator: !method.decorators.is_empty(),
        tags: leading_jsdoc_tags(program, text, method.span.start),
    })
}

fn class_property_key(key: &PropertyKey<'_>, computed: bool) -> Option<(String, bool)> {
    match key {
        PropertyKey::PrivateIdentifier(id) => Some((format!("#{}", id.name.as_str()), true)),
        PropertyKey::StaticIdentifier(id) if !computed => {
            Some((id.name.as_str().to_owned(), false))
        }
        PropertyKey::StringLiteral(lit) => lit.value.as_str().map(|s| (s.to_owned(), false)),
        _ => None,
    }
}

fn map_visibility(
    accessibility: Option<TSAccessibility>,
    is_private_ident: bool,
) -> MemberVisibility {
    if is_private_ident {
        return MemberVisibility::Private;
    }
    match accessibility {
        Some(TSAccessibility::Private) => MemberVisibility::Private,
        Some(TSAccessibility::Protected) => MemberVisibility::Protected,
        Some(TSAccessibility::Public) | None => MemberVisibility::Public,
    }
}

fn expression_type_name(expr: &Expression<'_>) -> Option<String> {
    match expr {
        Expression::Identifier(id) => Some(id.name.as_str().to_owned()),
        Expression::StaticMemberExpression(member) => {
            let prefix = expression_type_name(&member.object)?;
            Some(format!("{prefix}.{}", member.property.name.as_str()))
        }
        Expression::ParenthesizedExpression(paren) => expression_type_name(&paren.expression),
        Expression::TSAsExpression(as_expr) => expression_type_name(&as_expr.expression),
        _ => None,
    }
}

fn ts_type_name_string(name: &TSTypeName<'_>) -> Option<String> {
    let mut segments = Vec::new();
    let mut current = name;
    loop {
        match current {
            TSTypeName::IdentifierReference(id) => {
                segments.push(id.name.as_str());
                break;
            }
            TSTypeName::QualifiedName(qual) => {
                segments.push(qual.right.name.as_str());
                current = &qual.left;
            }
            TSTypeName::ThisExpression(_) => return None,
        }
    }
    segments.reverse();
    Some(segments.join("."))
}

pub(crate) fn enum_member_name_set(decl: &TSEnumDeclaration<'_>) -> HashSet<String> {
    decl.body
        .members
        .iter()
        .filter_map(|member| enum_member_name(&member.id))
        .collect()
}
