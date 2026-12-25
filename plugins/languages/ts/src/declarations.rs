use oxc_ast::ast::{BindingPattern, Declaration};

pub(crate) fn declaration_names_and_is_type(decl: &Declaration<'_>) -> (Vec<String>, bool) {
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
