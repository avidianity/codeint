use codeint_model::{FileExports, ImportedNames, RepoPath};

use super::extract_exports;

#[test]
fn records_ts_import_type_symbol_imports_and_export_aliases() {
    let path = RepoPath::new("src/mod.ts").expect("valid path");
    let source = concat!(
        r#"export type Remote = import("external-types").User;"#,
        "\n",
        r#"export type Local = import("./types").User;"#,
        "\n",
        "enum State { Open, Closed }\n",
        "export { State as Status };\n",
        "class Foo { bar() {} }\n",
        "export { Foo as PublicFoo };\n",
    );
    let fe = extract_exports(&path, source)
        .expect("extract")
        .expect("file exports");

    assert!(fe.symbol_imports.iter().any(|imp| {
        imp.specifier == "external-types"
            && imp.is_type_only
            && imp.names == ImportedNames::Named(vec!["User".to_owned()])
    }));
    assert!(fe.symbol_imports.iter().any(|imp| {
        imp.specifier == "./types"
            && imp.is_type_only
            && imp.names == ImportedNames::Named(vec!["User".to_owned()])
    }));
    assert_eq!(
        fe.export_aliases.get("Status").map(String::as_str),
        Some("State")
    );
    assert_eq!(
        fe.export_aliases.get("PublicFoo").map(String::as_str),
        Some("Foo")
    );
    assert!(fe.enums.iter().any(|e| e.name == "State" && e.exported));
    assert!(fe.classes.iter().any(|c| c.name == "Foo" && c.exported));
}

fn assert_ns_members(fe: &codeint_model::FileExports, specifier: &str, expected: &[&str]) {
    let ns = fe
        .symbol_imports
        .iter()
        .find(|imp| imp.specifier == specifier)
        .expect("namespace import");
    assert_eq!(
        ns.names,
        ImportedNames::Namespace {
            members: expected.iter().map(|s| (*s).to_owned()).collect(),
            escapes: false,
        }
    );
}

#[test]
fn vue_template_credits_namespace_members_and_named_imports() {
    let path = RepoPath::new("src/App.vue").expect("valid path");
    let source = concat!(
        "<script setup lang=\"ts\">\n",
        "import * as helpers from './helpers';\n",
        "import { formatTitle } from './title';\n",
        "import MyButton from './MyButton.vue';\n",
        "</script>\n",
        "<template>\n",
        "  <div class=\"helpers-box\">\n",
        "    {{ helpers.formatDate(now) }}\n",
        "    {{ helpers?.formatTime(now) }}\n",
        "    {{ helpers['formatIso'](now) }}\n",
        "    {{ formatTitle() }}\n",
        "    <my-button />\n",
        "  </div>\n",
        "</template>\n",
    );
    let fe = extract_exports(&path, source)
        .expect("extract")
        .expect("file exports");

    assert_ns_members(&fe, "./helpers", &["formatDate", "formatIso", "formatTime"]);
    assert_escaped_usage(&fe, "./title", "formatTitle");
    assert_escaped_usage(&fe, "./MyButton.vue", "default");
}

fn assert_escaped_usage(fe: &FileExports, specifier: &str, imported_name: &str) {
    assert!(fe.imported_symbol_usages.iter().any(|usage| {
        usage.specifier == specifier && usage.imported_name == imported_name && usage.escapes
    }));
}

#[test]
fn vue_template_directive_and_chained_namespace_member_credit() {
    let path = RepoPath::new("src/Panel.vue").expect("valid path");
    let source = concat!(
        "<script setup lang=\"ts\">\n",
        "import * as helpers from './helpers';\n",
        "import MyCard from './MyCard.vue';\n",
        "</script>\n",
        "<template>\n",
        "  <MyCard :title='helpers[\"formatShort\"]()' @click=\"helpers.Status.Active\" />\n",
        "</template>\n",
    );
    let fe = extract_exports(&path, source)
        .expect("extract")
        .expect("file exports");

    assert_ns_members(&fe, "./helpers", &["Status", "formatShort"]);
    assert!(fe.imported_symbol_usages.iter().any(|usage| {
        usage.specifier == "./helpers"
            && usage.imported_name == "Status"
            && usage.members == vec!["Active".to_owned()]
    }));
    assert_escaped_usage(&fe, "./MyCard.vue", "default");
}

#[test]
fn vue_mustache_ignores_closing_braces_inside_quoted_strings() {
    let path = RepoPath::new("src/Mustache.vue").expect("valid path");
    let source = concat!(
        "<script setup lang=\"ts\">\n",
        "import * as helpers from './helpers';\n",
        "import { afterDouble, afterSingle, afterBacktick } from './tokens';\n",
        "</script>\n",
        "<template>\n",
        "  <div>\n",
        "    {{ helpers.format(\"}}\", afterDouble) }}\n",
        "    {{ helpers.wrap('}}', afterSingle) }}\n",
        "    {{ helpers.tpl(`}}`, afterBacktick) }}\n",
        "  </div>\n",
        "</template>\n",
    );
    let fe = extract_exports(&path, source)
        .expect("extract")
        .expect("file exports");

    assert_ns_members(&fe, "./helpers", &["format", "tpl", "wrap"]);
    for name in ["afterDouble", "afterSingle", "afterBacktick"] {
        assert_escaped_usage(&fe, "./tokens", name);
    }
}

#[test]
fn malformed_vue_template_attributes_with_non_ascii_never_panic() {
    let path = RepoPath::new("src/MalformedAttrs.vue").expect("valid path");
    let source = concat!(
        "<script setup lang=\"ts\">\n",
        "import * as helpers from './helpers';\n",
        "</script>\n",
        "<template>\n",
        "  <div =\"x\"\u{00e9} :title=\"helpers.formatDate(now)\" />\n",
        "  <div / \u{4e2d} @click=\"helpers.formatTime(now)\" />\n",
        "</template>\n",
    );
    let fe = extract_exports(&path, source)
        .expect("extract")
        .expect("file exports");

    assert_ns_members(&fe, "./helpers", &["formatDate", "formatTime"]);
}
