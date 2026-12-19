use std::collections::BTreeSet;

use codeint_model::{SourceFile, SourceSet, StructuralRule, StructuralViolation, path_file_name};

use crate::manifests::{CsprojProject, owning_project_index, parent_dir};
use crate::namespace_facts::NamespaceFacts;

pub(crate) fn evaluate(
    file: &SourceFile,
    rules: &[StructuralRule],
    projects: &[CsprojProject],
) -> Vec<StructuralViolation> {
    let Some(text) = file
        .model
        .scope_artifact
        .as_deref()
        .and_then(|data| std::str::from_utf8(data).ok())
    else {
        return Vec::new();
    };
    let path = file.path.as_str();
    let filename = path_file_name(path);
    let expected = rules
        .contains(&StructuralRule::NamespaceFolderMismatch)
        .then(|| expected_namespace(path, projects, file.model.source_set == SourceSet::Test))
        .flatten();
    let mut hits = Vec::new();
    let mut namespaces = BTreeSet::new();
    let mut seen = false;
    for item in NamespaceFacts::decode(text).top_level {
        if let Some(namespace) = &expected
            && item.namespace != *namespace
            && namespaces.insert(item.namespace_line)
        {
            hits.push(StructuralViolation {
                rule: StructuralRule::NamespaceFolderMismatch,
                line: if item.namespace_line == 0 {
                    item.line
                } else {
                    item.namespace_line
                },
                target: if item.namespace.is_empty() {
                    "<global>".to_owned()
                } else {
                    item.namespace
                },
                reason: format!("The project and folder require namespace {namespace}."),
                replacement: Some(namespace.clone()),
            });
        }
        if item.partial {
            continue;
        }
        let expected_file = format!("{}.cs", item.name);
        if seen && rules.contains(&StructuralRule::MultipleTopLevelTypes) {
            hits.push(StructuralViolation {
                rule: StructuralRule::MultipleTopLevelTypes,
                line: item.line,
                target: item.name.clone(),
                reason: "Move this additional top-level type to its own file.".to_owned(),
                replacement: Some(expected_file.clone()),
            });
        }
        seen = true;
        if rules.contains(&StructuralRule::TypeFilenameMismatch) && filename != expected_file {
            hits.push(StructuralViolation {
                rule: StructuralRule::TypeFilenameMismatch,
                line: item.line,
                target: item.name,
                reason: format!(
                    "The filename must match the type name exactly. Expected {expected_file}."
                ),
                replacement: Some(expected_file),
            });
        }
    }
    hits
}

fn expected_namespace(path: &str, projects: &[CsprojProject], prefer_test: bool) -> Option<String> {
    let project = &projects[owning_project_index(path, projects, prefer_test)?];
    let logical = project.compile_path(path)?;
    let folder = parent_dir(&logical);
    if folder.contains("%(") || folder.contains("$(") {
        return None;
    }
    Some(
        std::iter::once(project.root_namespace.as_str())
            .chain(folder.split('/'))
            .filter(|part| !part.is_empty())
            .collect::<Vec<_>>()
            .join("."),
    )
}
