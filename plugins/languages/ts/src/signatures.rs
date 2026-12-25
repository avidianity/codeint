use std::collections::{BTreeMap, BTreeSet};

use codeint_model::{ExportKind, ExportSymbol, FileExports};

pub(crate) const DEFAULT_EXPORT: &str = "default";
pub(crate) const COMPONENT: &str = "<component>";
const ASTRO_PROPS_TYPE: &str = "Props";

type NamedTypes = BTreeMap<String, Option<u32>>;

#[derive(Default)]
pub(crate) struct Signatures {
    by_owner: BTreeMap<String, NamedTypes>,
    is_component: bool,
}

impl Signatures {
    pub(crate) fn of_component(path: &str) -> Signatures {
        let mut signatures = Signatures {
            is_component: true,
            ..Signatures::default()
        };
        if path.ends_with(".astro") {
            signatures.record(COMPONENT, ASTRO_PROPS_TYPE, None);
        }
        signatures
    }

    pub(crate) fn merge(&mut self, other: Signatures) {
        for (owner, names) in other.by_owner {
            for (name, declared_at) in names {
                self.record(&owner, &name, declared_at);
            }
        }
    }

    pub(crate) fn declared_names(&self) -> impl Iterator<Item = (&str, &str, u32)> {
        self.by_owner.iter().flat_map(|(owner, names)| {
            names.iter().filter_map(|(name, declared_at)| {
                Some((owner.as_str(), name.as_str(), (*declared_at)?))
            })
        })
    }

    pub(crate) fn exported_types(
        &self,
        exports: &FileExports,
    ) -> BTreeMap<String, BTreeSet<String>> {
        let mut exports_by_local: BTreeMap<&str, Vec<&ExportSymbol>> = BTreeMap::new();
        for export in &exports.exports {
            let local = exports
                .export_aliases
                .get(&export.name)
                .unwrap_or(&export.name);
            exports_by_local.entry(local).or_default().push(export);
        }
        exports
            .exports
            .iter()
            .map(|export| export.name.as_str())
            .chain(self.is_component.then_some(DEFAULT_EXPORT))
            .filter_map(|owner| {
                let alias = exports.export_aliases.get(owner).map(String::as_str);
                let types = self.types_named_from(owner, alias, &exports_by_local);
                (!types.is_empty()).then(|| (owner.to_owned(), types))
            })
            .collect()
    }

    fn types_named_from(
        &self,
        owner: &str,
        alias: Option<&str>,
        exports_by_local: &BTreeMap<&str, Vec<&ExportSymbol>>,
    ) -> BTreeSet<String> {
        let mut pending: Vec<&str> = alias.into_iter().collect();
        if alias.is_none() || owner == DEFAULT_EXPORT {
            pending.push(owner);
        }
        if self.is_component && owner == DEFAULT_EXPORT {
            pending.push(COMPONENT);
        }
        let mut visited: BTreeSet<&str> = pending.iter().copied().collect();
        let mut types = BTreeSet::new();
        while let Some(local) = pending.pop() {
            for name in self.names_in(local) {
                match exports_by_local.get(name) {
                    Some(exported) => types.extend(type_names_except(exported, owner)),
                    None if visited.insert(name) => pending.push(name),
                    None => {}
                }
            }
        }
        types
    }

    fn names_in(&self, owner: &str) -> impl Iterator<Item = &str> {
        self.by_owner
            .get(owner)
            .into_iter()
            .flat_map(|names| names.keys().map(String::as_str))
    }

    pub(crate) fn record(&mut self, owner: &str, name: &str, declared_at: Option<u32>) {
        let first = self
            .by_owner
            .entry(owner.to_owned())
            .or_default()
            .entry(name.to_owned())
            .or_insert(declared_at);
        *first = first.iter().copied().chain(declared_at).min();
    }
}

fn type_names_except<'a>(
    exported: &'a [&ExportSymbol],
    owner: &'a str,
) -> impl Iterator<Item = String> + 'a {
    exported
        .iter()
        .filter(move |export| export.kind == ExportKind::Type && export.name != owner)
        .map(|export| export.name.clone())
}
