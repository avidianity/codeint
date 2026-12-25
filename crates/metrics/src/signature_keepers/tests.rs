use std::collections::HashSet;

use codeint_model::{ExportSignatures, SignatureNode, SignaturePart};

use super::{exported_names_by_node, named_nodes, signature_keepers};

fn aliases_and_users_of_one_type(count: usize) -> ExportSignatures {
    let shared = SignatureNode::new(SignaturePart::Type, "Shared");
    let mut signatures = ExportSignatures::default();
    for index in 0..count {
        let user = SignatureNode::new(SignaturePart::Value, &format!("use{index}"));
        signatures
            .names
            .insert(user.clone(), [shared.clone()].into());
        signatures.exports.insert(user.name.clone(), [user].into());
        signatures
            .exports
            .insert(format!("Alias{index}"), [shared.clone()].into());
    }
    signatures
}

#[test]
fn the_aliases_of_one_type_are_read_once_however_many_exports_name_it() {
    for count in [10, 200] {
        let signatures = aliases_and_users_of_one_type(count);
        let users: Vec<String> = (0..count).map(|index| format!("use{index}")).collect();
        let kept: HashSet<&str> = users.iter().map(String::as_str).collect();
        let exported_names = exported_names_by_node(&signatures);
        let alias_reads: usize = named_nodes(&signatures, &exported_names, &kept)
            .iter()
            .map(|(node, _)| exported_names[node].len())
            .sum();
        assert_eq!(alias_reads, count);
        assert_eq!(signature_keepers(&signatures, &kept).len(), count);
    }
}

#[test]
fn a_used_alias_does_not_stop_a_signature_from_keeping_the_other_aliases() {
    let signatures = aliases_and_users_of_one_type(2);
    let kept = HashSet::from(["use0", "Alias0"]);
    let keepers = signature_keepers(&signatures, &kept);
    assert_eq!(
        keepers.into_iter().collect::<Vec<_>>(),
        [("Alias1", "use0")]
    );
}
