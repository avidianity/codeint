use std::collections::{BTreeMap, BTreeSet};

use codeint_model::{SignatureNode, SignaturePart};

pub(crate) const DEFAULT_EXPORT: &str = "default";
pub(crate) const COMPONENT: &str = "<component>";
const ASTRO_PROPS_TYPE: &str = "Props";

type NodesByNode = BTreeMap<SignatureNode, BTreeSet<SignatureNode>>;

#[derive(Default)]
pub(crate) struct Signatures {
    names: NodesByNode,
    written: BTreeMap<(String, String), u32>,
}

impl Signatures {
    pub(crate) fn of_component(path: &str) -> Signatures {
        let mut signatures = Signatures::default();
        signatures.record(
            &SignatureNode::new(SignaturePart::Value, DEFAULT_EXPORT),
            SignatureNode::new(SignaturePart::Value, COMPONENT),
        );
        if path.ends_with(".astro") {
            signatures.record(
                &SignatureNode::new(SignaturePart::Value, COMPONENT),
                SignatureNode::new(SignaturePart::Type, ASTRO_PROPS_TYPE),
            );
        }
        signatures
    }

    pub(crate) fn merge(&mut self, other: Signatures) {
        for (owner, names) in other.names {
            self.names.entry(owner).or_default().extend(names);
        }
        self.written.extend(other.written);
    }

    pub(crate) fn record(&mut self, owner: &SignatureNode, named: SignatureNode) {
        self.names.entry(owner.clone()).or_default().insert(named);
    }

    pub(crate) fn record_written(&mut self, owner: &str, name: &str, offset: u32) {
        self.written
            .entry((owner.to_owned(), name.to_owned()))
            .and_modify(|first| *first = offset.min(*first))
            .or_insert(offset);
    }

    pub(crate) fn written_names(&self) -> impl Iterator<Item = (&str, &str, u32)> {
        self.written
            .iter()
            .map(|((owner, name), offset)| (owner.as_str(), name.as_str(), *offset))
    }

    pub(crate) fn names_between(
        self,
        exports: &BTreeMap<String, BTreeSet<SignatureNode>>,
    ) -> NodesByNode {
        let declared: BTreeSet<SignatureNode> = self
            .names
            .keys()
            .chain(exports.values().flatten())
            .cloned()
            .collect();
        self.names
            .into_iter()
            .map(|(owner, mut names)| {
                names.retain(|name| declared.contains(name));
                (owner, names)
            })
            .collect()
    }
}
