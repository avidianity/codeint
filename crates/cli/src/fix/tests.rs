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
