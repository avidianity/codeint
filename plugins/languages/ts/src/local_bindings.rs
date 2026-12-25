use std::collections::BTreeSet;

use oxc_ast::ast::{
    BindingPattern, Declaration, Expression, ImportDeclaration, ImportDeclarationSpecifier,
    Program, Statement, TSModuleReference, VariableDeclaration,
};

use crate::declarations::{collect_binding_names, declaration_names_and_is_type};
use crate::expressions::{call_shape, is_function, root_source};

#[derive(Default)]
pub(crate) struct LocalBindings {
    functions: BTreeSet<String>,
    classes: BTreeSet<String>,
    library_results: BTreeSet<String>,
    libraries: BTreeSet<String>,
    modules: BTreeSet<String>,
}

impl LocalBindings {
    pub(crate) fn of(program: &Program<'_>) -> LocalBindings {
        let mut bindings = LocalBindings::default();
        for stmt in &program.body {
            if let Statement::ImportDeclaration(import) = stmt {
                bindings.collect_imports(import);
            }
            if let Some(decl) = declaration_of(stmt) {
                bindings.collect_declaration(decl);
            }
        }
        for stmt in &program.body {
            if let Some(Declaration::VariableDeclaration(variables)) = declaration_of(stmt) {
                bindings.collect_library_results(variables);
            }
        }
        bindings
    }

    pub(crate) fn is_function(&self, name: &str) -> bool {
        self.functions.contains(name)
    }

    pub(crate) fn is_class(&self, name: &str) -> bool {
        self.classes.contains(name)
    }

    pub(crate) fn is_library_result(&self, name: &str) -> bool {
        self.library_results.contains(name)
    }

    pub(crate) fn is_from_library(&self, expression: &Expression<'_>) -> bool {
        match root_source(expression) {
            Expression::Identifier(id) => self.libraries.contains(id.name.as_str()),
            Expression::ImportExpression(_) => true,
            _ => false,
        }
    }

    pub(crate) fn is_module(&self, expression: &Expression<'_>) -> bool {
        matches!(expression, Expression::Identifier(id) if self.modules.contains(id.name.as_str()))
    }

    pub(crate) fn is_local_callee(&self, callee: &Expression<'_>) -> bool {
        match callee {
            Expression::Identifier(id) => {
                self.is_function(id.name.as_str()) || self.is_class(id.name.as_str())
            }
            _ => is_function(callee),
        }
    }

    fn collect_imports(&mut self, import: &ImportDeclaration<'_>) {
        let is_package = import.source.value.as_str().is_some_and(|source| {
            !source.starts_with(['.', '~', '#']) && !source.starts_with("@/")
        });
        for specifier in import.specifiers.iter().flatten() {
            let name = specifier.local().name.as_str();
            self.libraries.insert(name.to_owned());
            let local = match specifier {
                ImportDeclarationSpecifier::ImportNamespaceSpecifier(item) => &item.local,
                ImportDeclarationSpecifier::ImportDefaultSpecifier(item) if is_package => {
                    &item.local
                }
                _ => continue,
            };
            self.modules.insert(local.name.as_str().to_owned());
        }
    }

    fn collect_declaration(&mut self, decl: &Declaration<'_>) {
        match decl {
            Declaration::FunctionDeclaration(_) => {
                self.functions.extend(declaration_names_and_is_type(decl).0);
            }
            Declaration::ClassDeclaration(_) => {
                self.classes.extend(declaration_names_and_is_type(decl).0);
            }
            Declaration::VariableDeclaration(variables) => {
                self.functions
                    .extend(names_initialized_by(variables, is_function));
                self.classes.extend(names_initialized_by(variables, |init| {
                    matches!(init, Expression::ClassExpression(_))
                }));
            }
            Declaration::TSImportEqualsDeclaration(import) => {
                if let TSModuleReference::ExternalModuleReference(_) = import.module_reference {
                    let name = import.id.name.as_str();
                    self.libraries.insert(name.to_owned());
                    self.modules.insert(name.to_owned());
                }
            }
            _ => {}
        }
    }

    fn collect_library_results(&mut self, variables: &VariableDeclaration<'_>) {
        let names = names_initialized_by(variables, |init| self.is_library_call(init));
        self.library_results.extend(names);
        let names = names_initialized_by(variables, |init| self.is_from_library(init));
        self.libraries.extend(names);
    }

    fn is_library_call(&self, init: &Expression<'_>) -> bool {
        let init = match init {
            Expression::AwaitExpression(item) => &item.argument,
            _ => init,
        };
        call_shape(init).is_some_and(|call| !self.is_local_callee(call.callee))
    }
}

pub(crate) fn declaration_of<'b, 'a>(stmt: &'b Statement<'a>) -> Option<&'b Declaration<'a>> {
    match stmt {
        Statement::ExportDeclaration(export) => Some(&export.declaration),
        _ => stmt.as_declaration(),
    }
}

pub(crate) fn binding_names(pattern: &BindingPattern<'_>) -> Vec<String> {
    let mut names = Vec::new();
    collect_binding_names(pattern, &mut names);
    names
}

fn names_initialized_by(
    variables: &VariableDeclaration<'_>,
    is_initializer: impl Fn(&Expression<'_>) -> bool,
) -> Vec<String> {
    variables
        .declarations
        .iter()
        .filter(|declarator| {
            declarator
                .init
                .as_ref()
                .is_some_and(|init| is_initializer(init.without_parentheses()))
        })
        .flat_map(|declarator| binding_names(&declarator.id))
        .collect()
}
