use super::csproj::remove_csproj_dependency;
use super::diff::unified_diff;
use super::go_mod::remove_go_mod_dependency;
use super::json_manifest::{move_json_dependency, remove_json_dependency};
use super::toml_manifest::{
    move_cargo_dev_to_runtime, move_pyproject_dev_to_runtime, remove_cargo_dependency,
    remove_pyproject_dependency,
};
use super::yaml_manifest::{move_pubspec_dependency, remove_pubspec_dependency};

#[test]
fn unified_diff_renders_headers_and_hunks() {
    let old = "a\nb\nc\nd\n";
    let new = "a\nB\nc\nd\n";
    let rendered = unified_diff("pkg/file.txt", old, new);
    assert!(rendered.starts_with("--- a/pkg/file.txt\n+++ b/pkg/file.txt\n@@ -1,4 +1,4 @@\n"));
    assert!(rendered.contains(" a\n-b\n+B\n c\n d\n"));
}

#[test]
fn json_remove_last_entry_drops_trailing_comma_and_move_creates_missing_section() {
    let input = concat!(
        "{\n",
        "  \"name\": \"app\",\n",
        "  \"devDependencies\": {\n",
        "    \"chalk\": \"^5.0.0\",\n",
        "    \"unused\": \"^1.0.0\"\n",
        "  }\n",
        "}\n",
    );
    let after_remove =
        remove_json_dependency(input, "devDependencies", "unused", false).expect("remove unused");
    assert_eq!(
        after_remove,
        concat!(
            "{\n",
            "  \"name\": \"app\",\n",
            "  \"devDependencies\": {\n",
            "    \"chalk\": \"^5.0.0\"\n",
            "  }\n",
            "}\n",
        )
    );
    let after_move = move_json_dependency(
        &after_remove,
        "devDependencies",
        "dependencies",
        "chalk",
        false,
    )
    .expect("move chalk");
    let parsed: serde_json::Value = serde_json::from_str(&after_move).expect("valid JSON");
    assert_eq!(parsed["dependencies"]["chalk"], "^5.0.0");
    assert!(
        parsed["devDependencies"]
            .as_object()
            .expect("obj")
            .is_empty()
    );
}

#[test]
fn pubspec_remove_and_move_preserve_comments_and_multiline_entries() {
    let input = concat!(
        "name: demo\n",
        "# Runtime\n",
        "dependencies:\n",
        "  http:\n",
        "    hosted: https://pub.dev\n",
        "    version: ^1.2.0\n",
        "  unused_dep:\n",
        "    version: ^0.1.0\n",
        "# Dev\n",
        "dev_dependencies:\n",
        "  path: ^1.9.0\n",
    );
    let removed =
        remove_pubspec_dependency(input, "dependencies", "unused_dep").expect("remove unused_dep");
    assert!(removed.contains("# Runtime\n"));
    assert!(!removed.contains("unused_dep"));
    assert!(removed.contains("hosted: https://pub.dev"));

    let moved = move_pubspec_dependency(&removed, "dev_dependencies", "dependencies", "path")
        .expect("move path");
    assert!(moved.contains("# Dev\n"));
    assert_between(
        &moved,
        "dependencies:",
        "  path: ^1.9.0",
        "dev_dependencies:",
    );
}

fn assert_between(text: &str, before: &str, needle: &str, after: &str) {
    let before_pos = text.find(before).expect("before marker");
    let after_pos = text.find(after).expect("after marker");
    let needle_pos = text.find(needle).expect("needle");
    assert!(needle_pos > before_pos && needle_pos < after_pos);
}

#[test]
fn cargo_toml_handles_hyphen_normalization_and_subtables() {
    let input = concat!(
        "[package]\n",
        "name = \"demo\"\n",
        "version = \"0.1.0\"\n",
        "\n",
        "# Keep comment\n",
        "[dependencies]\n",
        "serde-json = \"1.0\"\n",
        "\n",
        "[dev-dependencies.this-error]\n",
        "version = \"2.0\"\n",
    );
    let removed =
        remove_cargo_dependency(input, "serde_json", false).expect("remove normalized crate");
    assert!(removed.contains("# Keep comment"));
    assert!(!removed.contains("serde-json"));

    let moved = move_cargo_dev_to_runtime(&removed, "this_error").expect("move subtable");
    assert!(moved.contains("[dependencies.this-error]"));
    assert!(!moved.contains("[dev-dependencies.this-error]"));
}

#[test]
fn pyproject_handles_single_line_arrays_and_poetry_tables() {
    let pep = concat!(
        "[project]\n",
        "name = \"demo\"\n",
        "dependencies = [\"requests>=2.0\", \"unused_pkg>=1.0\"]\n",
        "\n",
        "[dependency-groups]\n",
        "dev = [\"httpx>=0.27\"]\n",
    );
    let removed = remove_pyproject_dependency(pep, "unused-pkg", false).expect("remove pep");
    assert!(removed.contains("dependencies = [\"requests>=2.0\"]"));
    let moved = move_pyproject_dev_to_runtime(&removed, "httpx").expect("move pep");
    assert!(moved.contains("dependencies = [\"requests>=2.0\", \"httpx>=0.27\"]"));
    assert!(moved.contains("dev = []"));

    let poetry = concat!(
        "[tool.poetry.dependencies]\n",
        "python = \"^3.11\"\n",
        "unused_lib = \"^1.0\"\n",
        "\n",
        "[tool.poetry.group.dev.dependencies]\n",
        "httpx = \"^0.27\"\n",
    );
    let p_removed =
        remove_pyproject_dependency(poetry, "unused-lib", false).expect("remove poetry");
    assert!(!p_removed.contains("unused_lib"));
    let p_moved = move_pyproject_dev_to_runtime(&p_removed, "httpx").expect("move poetry");
    assert_between(
        &p_moved,
        "[tool.poetry.dependencies]",
        "httpx = \"^0.27\"",
        "[tool.poetry.group.dev.dependencies]",
    );
}

#[test]
fn go_mod_and_csproj_remove_entries_preserving_comments() {
    let go_mod = concat!(
        "module example.com/app\n",
        "// keep comment\n",
        "require github.com/pkg/errors v0.9.1\n",
    );
    let go_updated =
        remove_go_mod_dependency(go_mod, "github.com/pkg/errors").expect("remove go dep");
    assert!(go_updated.contains("// keep comment"));
    assert!(!go_updated.contains("github.com/pkg/errors"));

    let csproj = concat!(
        "<Project>\n",
        "  <!-- keep -->\n",
        "  <ItemGroup>\n",
        "    <PackageReference Include=\"Unused.Pkg\" Version=\"1.0.0\">\n",
        "      <PrivateAssets>all</PrivateAssets>\n",
        "    </PackageReference>\n",
        "    <PackageReference Include=\"Keep.Pkg\" Version=\"2.0.0\" />\n",
        "  </ItemGroup>\n",
        "</Project>\n",
    );
    let cs_updated = remove_csproj_dependency(csproj, "unused.pkg").expect("remove csproj dep");
    assert!(cs_updated.contains("<!-- keep -->"));
    assert!(!cs_updated.contains("Unused.Pkg"));
    assert!(!cs_updated.contains("PrivateAssets"));
    assert!(cs_updated.contains("Keep.Pkg"));
}

#[test]
fn pubspec_remove_handles_same_indent_and_indented_comments_in_nested_entry() {
    let same_indent = concat!(
        "name: demo\n",
        "dependencies:\n",
        "  http: ^1.2.0\n",
        "  unused_dep:\n",
        "  # same-indent comment before nested keys\n",
        "    hosted: https://pub.dev\n",
        "    version: ^0.1.0\n",
        "  # keep sibling comment\n",
        "  keep_dep: ^2.0.0\n",
    );
    let removed = remove_pubspec_dependency(same_indent, "dependencies", "unused_dep")
        .expect("remove nested unused_dep with same-indent comment");
    assert_eq!(
        removed,
        concat!(
            "name: demo\n",
            "dependencies:\n",
            "  http: ^1.2.0\n",
            "  # keep sibling comment\n",
            "  keep_dep: ^2.0.0\n",
        )
    );

    let indented_comment = concat!(
        "name: demo\n",
        "dependencies:\n",
        "  http: ^1.2.0\n",
        "  unused_dep:\n",
        "    # indented comment inside nested block\n",
        "    hosted: https://pub.dev\n",
        "    version: ^0.1.0\n",
        "  keep_dep: ^2.0.0\n",
    );
    let removed_indented =
        remove_pubspec_dependency(indented_comment, "dependencies", "unused_dep")
            .expect("remove nested unused_dep with indented comment");
    assert_eq!(
        removed_indented,
        concat!(
            "name: demo\n",
            "dependencies:\n",
            "  http: ^1.2.0\n",
            "  keep_dep: ^2.0.0\n",
        )
    );
}

#[test]
fn cargo_toml_ignores_fake_tables_inside_multiline_basic_and_literal_strings() {
    let basic = concat!(
        "[package]\n",
        "name = \"demo\"\n",
        "version = \"0.1.0\"\n",
        "description = \"\"\"\n",
        "[dependencies]\n",
        "unused = \"illustrative\"\n",
        "\\\"\\\"\\\"\n",
        "\"\"\"\n",
        "\n",
        "[dependencies]\n",
        "unused = \"1.0\"\n",
        "keep = \"2.0\"\n",
    );
    let orig_basic: toml::Value = toml::from_str(basic).expect("valid original basic TOML");
    let updated_basic =
        remove_cargo_dependency(basic, "unused", false).expect("remove real unused dep");
    let parsed_basic: toml::Value =
        toml::from_str(&updated_basic).expect("valid updated basic TOML");
    assert_eq!(parsed_basic["package"], orig_basic["package"]);
    assert!(parsed_basic["dependencies"].get("unused").is_none());
    assert_eq!(
        parsed_basic["dependencies"]["keep"],
        toml::Value::String("2.0".to_owned())
    );

    let literal = concat!(
        "[package]\n",
        "name = \"demo\"\n",
        "version = \"0.1.0\"\n",
        "description = '''\n",
        "[dependencies]\n",
        "unused = \"illustrative\"\n",
        "'''\n",
        "\n",
        "[dependencies]\n",
        "unused = \"1.0\"\n",
        "keep = \"2.0\"\n",
    );
    let orig_literal: toml::Value = toml::from_str(literal).expect("valid original literal TOML");
    let updated_literal =
        remove_cargo_dependency(literal, "unused", false).expect("remove real unused dep");
    let parsed_literal: toml::Value =
        toml::from_str(&updated_literal).expect("valid updated literal TOML");
    assert_eq!(parsed_literal["package"], orig_literal["package"]);
    assert!(parsed_literal["dependencies"].get("unused").is_none());
    assert_eq!(
        parsed_literal["dependencies"]["keep"],
        toml::Value::String("2.0".to_owned())
    );
}

#[test]
fn csproj_remove_handles_multibyte_utf8_without_panicking() {
    let csproj = concat!(
        "<Project Sdk=\"Microsoft.NET.Sdk\">\n",
        "  <PropertyGroup>\n",
        "    <Description>Café / 日本語 🚀</Description>\n",
        "  </PropertyGroup>\n",
        "  <!-- ノート: Café -->\n",
        "  <ItemGroup>\n",
        "    <PackageReference Include=\"Unused.Pkg\" Condition=\"Café\" Version=\"1.0.0\" />\n",
        "    <PackageReference Include=\"Keep.Pkg\" Version=\"2.0.0\" />\n",
        "  </ItemGroup>\n",
        "</Project>\n",
    );
    let updated = remove_csproj_dependency(csproj, "Unused.Pkg").expect("remove unused csproj dep");
    assert!(updated.contains("<Description>Café / 日本語 🚀</Description>"));
    assert!(updated.contains("<!-- ノート: Café -->"));
    assert!(!updated.contains("Unused.Pkg"));
    assert!(updated.contains("Keep.Pkg"));
}

#[test]
fn json_move_handles_compact_single_line_manifests() {
    let with_existing = r#"{"dependencies":{"a":"^1.0.0"},"devDependencies":{"b":"^1.0.0"}}"#;
    let moved_existing =
        move_json_dependency(with_existing, "devDependencies", "dependencies", "b", false)
            .expect("move into compact non-empty dependencies");
    let parsed_existing: serde_json::Value =
        serde_json::from_str(&moved_existing).expect("valid JSON");
    assert_eq!(parsed_existing["dependencies"]["a"], "^1.0.0");
    assert_eq!(parsed_existing["dependencies"]["b"], "^1.0.0");
    assert!(
        parsed_existing["devDependencies"]
            .as_object()
            .expect("devDependencies obj")
            .is_empty()
    );

    let with_empty = r#"{"dependencies":{},"devDependencies":{"b":"^1.0.0"}}"#;
    let moved_empty =
        move_json_dependency(with_empty, "devDependencies", "dependencies", "b", false)
            .expect("move into compact empty dependencies");
    let parsed_empty: serde_json::Value = serde_json::from_str(&moved_empty).expect("valid JSON");
    assert_eq!(parsed_empty["dependencies"]["b"], "^1.0.0");
    assert!(
        parsed_empty["devDependencies"]
            .as_object()
            .expect("devDependencies obj")
            .is_empty()
    );

    let without_section = r#"{"name":"app","devDependencies":{"b":"^1.0.0"}}"#;
    let moved_missing = move_json_dependency(
        without_section,
        "devDependencies",
        "dependencies",
        "b",
        false,
    )
    .expect("move creating dependencies in compact root");
    let parsed_missing: serde_json::Value =
        serde_json::from_str(&moved_missing).expect("valid JSON");
    assert_eq!(parsed_missing["name"], "app");
    assert_eq!(parsed_missing["dependencies"]["b"], "^1.0.0");
    assert!(
        parsed_missing["devDependencies"]
            .as_object()
            .expect("devDependencies obj")
            .is_empty()
    );
}

#[test]
fn manifest_fixers_preserve_semantics_across_formatting_variants() {
    let pretty_json = concat!(
        "{\n",
        "  \"dependencies\": {\n",
        "    \"a\": \"^1.0.0\"\n",
        "  },\n",
        "  \"devDependencies\": {\n",
        "    \"b\": \"^1.0.0\"\n",
        "  }\n",
        "}\n",
    );
    let compact_json = r#"{"dependencies":{"a":"^1.0.0"},"devDependencies":{"b":"^1.0.0"}}"#;
    let pretty_val: serde_json::Value = serde_json::from_str(
        &move_json_dependency(pretty_json, "devDependencies", "dependencies", "b", false)
            .expect("pretty move"),
    )
    .expect("valid pretty JSON");
    let compact_val: serde_json::Value = serde_json::from_str(
        &move_json_dependency(compact_json, "devDependencies", "dependencies", "b", false)
            .expect("compact move"),
    )
    .expect("valid compact JSON");
    assert_eq!(pretty_val, compact_val);

    let ascii_csproj = concat!(
        "<Project>\n",
        "  <PropertyGroup><Description>Cafe</Description></PropertyGroup>\n",
        "  <ItemGroup>\n",
        "    <PackageReference Include=\"Unused.Pkg\" Version=\"1.0.0\" />\n",
        "    <PackageReference Include=\"Keep.Pkg\" Version=\"2.0.0\" />\n",
        "  </ItemGroup>\n",
        "</Project>\n",
    );
    let unicode_csproj = ascii_csproj.replace("Cafe", "Café 日本語 🚀");
    let ascii_after = remove_csproj_dependency(ascii_csproj, "Unused.Pkg").expect("ascii remove");
    let unicode_after =
        remove_csproj_dependency(&unicode_csproj, "Unused.Pkg").expect("unicode remove");
    assert_eq!(ascii_after.replace("Cafe", "Café 日本語 🚀"), unicode_after);

    let single_line_toml = concat!(
        "[package]\n",
        "name = \"demo\"\n",
        "description = \"[dependencies]\\nunused = \\\"illustrative\\\"\"\n",
        "[dependencies]\n",
        "unused = \"1.0\"\n",
        "keep = \"2.0\"\n",
    );
    let multiline_toml = concat!(
        "[package]\n",
        "name = \"demo\"\n",
        "description = \"\"\"\n",
        "[dependencies]\n",
        "unused = \"illustrative\"\"\"\"\n",
        "[dependencies]\n",
        "unused = \"1.0\"\n",
        "keep = \"2.0\"\n",
    );
    let single_val: toml::Value = toml::from_str(
        &remove_cargo_dependency(single_line_toml, "unused", false).expect("single remove"),
    )
    .expect("valid single TOML");
    let multi_val: toml::Value = toml::from_str(
        &remove_cargo_dependency(multiline_toml, "unused", false).expect("multi remove"),
    )
    .expect("valid multi TOML");
    assert_eq!(single_val, multi_val);
}
