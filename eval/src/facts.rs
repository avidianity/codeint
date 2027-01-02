use std::collections::{BTreeMap, BTreeSet};

use codeint_plugin_host::built_in_language_plugin;
use serde::{Deserialize, Serialize};

pub(crate) type FactItems = BTreeMap<String, u64>;

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Fact {
    Functions,
    DecisionPoints,
    Imports,
}

impl Fact {
    pub const ALL: [Fact; 3] = [Fact::Functions, Fact::DecisionPoints, Fact::Imports];

    pub fn title(self) -> &'static str {
        match self {
            Fact::Functions => "functions",
            Fact::DecisionPoints => "decision points",
            Fact::Imports => "static imports",
        }
    }

    pub(crate) fn reported_by(language: &str) -> Vec<Fact> {
        let has_imports =
            built_in_language_plugin(language).is_some_and(|named| named.plugin.has_imports());
        Fact::ALL
            .into_iter()
            .filter(|fact| *fact != Fact::Imports || has_imports)
            .collect()
    }
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct FactSet {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub functions: Option<Vec<[u32; 3]>>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub imports: Option<Vec<String>>,
}

impl FactSet {
    pub(crate) fn items(&self, fact: Fact) -> Option<FactItems> {
        match fact {
            Fact::Functions => self.functions.as_deref().map(function_items),
            Fact::DecisionPoints => self.functions.as_deref().map(decision_point_items),
            Fact::Imports => self.imports.as_deref().map(import_items),
        }
    }
}

fn function_items(functions: &[[u32; 3]]) -> FactItems {
    let mut items = FactItems::new();
    for [line, end_line, _] in functions {
        *items.entry(format!("{line}-{end_line}")).or_default() += 1;
    }
    items
}

fn decision_point_items(functions: &[[u32; 3]]) -> FactItems {
    let mut spans: BTreeMap<(u32, u32), Vec<u32>> = BTreeMap::new();
    for [line, end_line, decisions] in functions {
        spans
            .entry((*line, *end_line))
            .or_default()
            .push(*decisions);
    }
    let mut items = FactItems::new();
    for ((line, end_line), mut decisions) in spans {
        decisions.sort_unstable_by(|left, right| right.cmp(left));
        for (index, count) in decisions.into_iter().enumerate() {
            let key = match index {
                0 => format!("{line}-{end_line}"),
                _ => format!("{line}-{end_line} (function {})", index + 1),
            };
            if count > 0 {
                items.insert(key, u64::from(count));
            }
        }
    }
    items
}

fn import_items(imports: &[String]) -> FactItems {
    imports.iter().map(|import| (import.clone(), 1)).collect()
}

pub(crate) fn first_difference(expected: &FactItems, actual: &FactItems) -> Option<String> {
    let keys: BTreeSet<&String> = expected.keys().chain(actual.keys()).collect();
    keys.into_iter().find_map(|key| {
        let wanted = expected.get(key).copied().unwrap_or_default();
        let found = actual.get(key).copied().unwrap_or_default();
        (wanted != found).then(|| format!("reads {found} of {key}, not {wanted}"))
    })
}

#[cfg(test)]
mod tests;
