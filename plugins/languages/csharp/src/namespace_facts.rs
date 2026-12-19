use std::collections::{BTreeMap, BTreeSet};

const RELATIVE_USING_PREFIX: &str = "using ";
const DECLARED_TYPE_PREFIX: &str = "type ";

#[derive(Debug, Default, PartialEq, Eq)]
pub(crate) struct RelativeUsings(BTreeMap<String, BTreeSet<String>>);

impl RelativeUsings {
    pub(crate) fn insert(&mut self, specifier: &str, enclosing_namespace: &str) {
        self.0
            .entry(specifier.to_owned())
            .or_default()
            .insert(enclosing_namespace.to_owned());
    }
}

#[derive(Debug, Default, PartialEq, Eq)]
pub(crate) struct NamespaceFacts {
    pub(crate) declared_namespaces: BTreeSet<String>,
    pub(crate) top_level: Vec<TopLevelType>,
    pub(crate) declared_types: BTreeSet<String>,
    pub(crate) relative_usings: RelativeUsings,
}

impl NamespaceFacts {
    pub(crate) fn encode(&self) -> Vec<u8> {
        let declared = self.declared_namespaces.iter().cloned();
        let types = self
            .declared_types
            .iter()
            .map(|name| format!("{DECLARED_TYPE_PREFIX}{name}"));
        let relative = self
            .relative_usings
            .0
            .iter()
            .flat_map(|(specifier, enclosing)| {
                enclosing
                    .iter()
                    .map(move |namespace| format!("{RELATIVE_USING_PREFIX}{namespace} {specifier}"))
            });
        let declarations = self.top_level.iter().map(|item| {
            format!(
                "decl {} {} {} {} {}",
                item.line, item.namespace_line, item.partial, item.name, item.namespace
            )
        });
        declared
            .chain(types)
            .chain(declarations)
            .chain(relative)
            .collect::<Vec<_>>()
            .join("\n")
            .into_bytes()
    }

    pub(crate) fn decode(text: &str) -> Self {
        let mut facts = Self::default();
        for line in text.lines() {
            if let Some(value) = line.strip_prefix("decl ") {
                if let Some(item) = TopLevelType::decode(value) {
                    facts.top_level.push(item);
                }
                continue;
            }
            if let Some(name) = line.strip_prefix(DECLARED_TYPE_PREFIX) {
                facts.declared_types.insert(name.to_owned());
                continue;
            }
            match line
                .strip_prefix(RELATIVE_USING_PREFIX)
                .and_then(|rest| rest.split_once(' '))
            {
                Some((namespace, specifier)) => facts.relative_usings.insert(specifier, namespace),
                None => {
                    facts.declared_namespaces.insert(line.to_owned());
                }
            }
        }
        facts
    }

    pub(crate) fn relative_candidate_chains(&self, specifier: &str) -> Vec<Vec<String>> {
        self.relative_usings
            .0
            .get(specifier)
            .into_iter()
            .flatten()
            .map(|namespace| {
                let mut chain = Vec::new();
                let mut prefix = Some(namespace.as_str());
                while let Some(current) = prefix {
                    chain.push(format!("{current}.{specifier}"));
                    prefix = current.rsplit_once('.').map(|(outer, _)| outer);
                }
                chain
            })
            .collect()
    }
}

#[derive(Debug, PartialEq, Eq)]
pub(crate) struct TopLevelType {
    pub(crate) name: String,
    pub(crate) line: u32,
    pub(crate) namespace: String,
    pub(crate) namespace_line: u32,
    pub(crate) partial: bool,
}

impl TopLevelType {
    fn decode(value: &str) -> Option<Self> {
        let mut fields = value.splitn(5, ' ');
        Some(Self {
            line: fields.next()?.parse().ok()?,
            namespace_line: fields.next()?.parse().ok()?,
            partial: fields.next()?.parse().ok()?,
            name: fields.next()?.to_owned(),
            namespace: fields.next()?.to_owned(),
        })
    }
}
