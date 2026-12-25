use std::collections::HashSet;

use oxc_allocator::Allocator;
use oxc_parser::Parser;
use oxc_span::SourceType;

use super::collect_private_type_leaks;
use crate::signature_collector::collect_signatures;

fn leaks_in(source: &str, exported: &[&str]) -> Vec<(String, String)> {
    let allocator = Allocator::default();
    let parsed = Parser::new(&allocator, source, SourceType::ts()).parse();
    assert!(parsed.diagnostics.is_empty());
    let exported_names: HashSet<String> = exported.iter().map(|name| (*name).to_owned()).collect();
    let signatures = collect_signatures(&parsed.program);
    collect_private_type_leaks(&parsed.program, &signatures, &|_| 1, &exported_names)
        .into_iter()
        .map(|leak| (leak.export_name, leak.leaked_type))
        .collect()
}

#[test]
fn mapped_type_parameter_shadows_private_type_name() {
    let source = r#"
type Key = string;
export type Project = { [Key in "a" | "b"]: Key };
"#;
    assert!(leaks_in(source, &["Project"]).is_empty());
}

#[test]
fn mapped_type_still_reports_unshadowed_private_type_leak() {
    let source = r#"
type Key = string;
export type Leak = { [K in "a"]: Key };
"#;
    assert_eq!(
        leaks_in(source, &["Leak"]),
        vec![("Leak".to_owned(), "Key".to_owned())]
    );
}

#[test]
fn mapped_type_constraint_is_checked_outside_binder_scope() {
    let source = r#"
type Key = "a" | "b";
export type LeakConstraint = { [Key in Key]: Key };
"#;
    assert_eq!(
        leaks_in(source, &["LeakConstraint"]),
        vec![("LeakConstraint".to_owned(), "Key".to_owned())]
    );
}
