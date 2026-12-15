use codeint_model::language::ImportKind;
use oxc_allocator::Allocator;
use oxc_parser::Parser;
use oxc_span::SourceType;

use super::split_imports;

#[test]
fn collects_ts_import_type_as_type_only_edges() {
    let source = concat!(
        r#"export type Remote = import("external-types").User;"#,
        "\n",
        r#"export type Local = import("./types").User;"#,
        "\n",
        r#"export type Nested = import("outer").Wrap<import("./inner").Item>;"#,
        "\n",
    );
    let allocator = Allocator::default();
    let parsed = Parser::new(&allocator, source, SourceType::ts()).parse();
    assert!(parsed.diagnostics.is_empty());

    let split = split_imports(&parsed.program);
    assert!(split.runtime.is_empty());
    let specifiers: Vec<(&str, ImportKind)> = split
        .type_only
        .iter()
        .map(|edge| (edge.specifier.as_str(), edge.kind))
        .collect();
    assert_eq!(
        specifiers,
        vec![
            ("external-types", ImportKind::Import),
            ("./types", ImportKind::Import),
            ("outer", ImportKind::Import),
            ("./inner", ImportKind::Import),
        ]
    );
}
