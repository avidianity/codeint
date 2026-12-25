use std::collections::{BTreeMap, HashSet};

use codeint_model::{DuplicateExportAlias, PrivateTypeLeak, ReExportEdge, ReExportKind};
use oxc_ast::ast::{Declaration, Program};

use crate::signatures::Signatures;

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
    signatures: &Signatures,
    line_of: &dyn Fn(u32) -> u32,
    exported_local_names: &HashSet<String>,
) -> Vec<PrivateTypeLeak> {
    let private_types = collect_private_type_names(program, exported_local_names);
    let mut leaks: Vec<PrivateTypeLeak> = signatures
        .declared_names()
        .filter(|(owner, name, _)| {
            (*owner == "default" || exported_local_names.contains(*owner))
                && private_types.contains(*name)
        })
        .map(|(owner, name, offset)| PrivateTypeLeak {
            export_name: owner.to_owned(),
            leaked_type: name.to_owned(),
            line: line_of(offset),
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

#[cfg(test)]
mod tests;
