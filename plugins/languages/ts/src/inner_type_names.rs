use std::collections::HashMap;
use std::collections::hash_map::Entry;

use oxc_ast::ast::{Declaration, Statement, TSConditionalType, TSInferType, TSModuleBlock, TSType};
use oxc_ast_visit::{Visit, walk};

use crate::declarations::declaration_names_and_is_type;
use crate::local_bindings::declaration_of;

#[derive(Default)]
pub(crate) struct ShadowedNames {
    names: Vec<String>,
    counts: HashMap<String, usize>,
}

impl ShadowedNames {
    pub(crate) fn len(&self) -> usize {
        self.names.len()
    }

    pub(crate) fn contains(&self, name: &str) -> bool {
        self.counts.contains_key(name)
    }

    pub(crate) fn extend(&mut self, names: impl IntoIterator<Item = String>) {
        for name in names {
            *self.counts.entry(name.clone()).or_default() += 1;
            self.names.push(name);
        }
    }

    pub(crate) fn truncate(&mut self, length: usize) {
        for name in self.names.drain(length..) {
            if let Entry::Occupied(mut count) = self.counts.entry(name) {
                *count.get_mut() -= 1;
                if *count.get() == 0 {
                    count.remove();
                }
            }
        }
    }
}

pub(crate) fn inferred_type_names(extends_type: &TSType<'_>) -> Vec<String> {
    let mut collector = InferredTypeNames::default();
    collector.visit_ts_type(extends_type);
    collector.names
}

pub(crate) fn namespace_type_names(block: &TSModuleBlock<'_>) -> Vec<String> {
    block
        .body
        .iter()
        .filter_map(declared_type_names)
        .flatten()
        .collect()
}

fn declared_type_names(stmt: &Statement<'_>) -> Option<Vec<String>> {
    let decl = declaration_of(stmt)?;
    let has_no_type = matches!(
        decl,
        Declaration::VariableDeclaration(_) | Declaration::FunctionDeclaration(_)
    );
    (!has_no_type).then(|| declaration_names_and_is_type(decl).0)
}

#[derive(Default)]
struct InferredTypeNames {
    names: Vec<String>,
}

impl<'a> Visit<'a> for InferredTypeNames {
    fn visit_ts_infer_type(&mut self, inferred: &TSInferType<'a>) {
        self.names
            .push(inferred.type_parameter.name.name.as_str().to_owned());
        walk::walk_ts_infer_type(self, inferred);
    }

    fn visit_ts_conditional_type(&mut self, conditional: &TSConditionalType<'a>) {
        self.visit_ts_type(&conditional.check_type);
        self.visit_ts_type(&conditional.true_type);
        self.visit_ts_type(&conditional.false_type);
    }
}
