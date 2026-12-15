use serde_json::Value;

use crate::common::{init_git_repo, run_codeint_text};

#[test]
fn css_measures_selector_complexity_duplication_file_size_and_flagged_lines() {
    let repeated_block = concat!(
        "  display: flex;\n",
        "  flex-direction: column;\n",
        "  align-items: center;\n",
        "  justify-content: space-between;\n",
        "  padding: 16px 24px;\n",
        "  margin: 8px 0;\n",
        "  border-radius: 8px;\n",
        "  background-color: #ffffff;\n",
        "  color: #111827;\n",
        "  box-shadow: 0 2px 6px rgba(0, 0, 0, 0.12);\n",
        "  font-size: 14px;\n",
        "  line-height: 1.5;\n",
        "  gap: 12px;\n",
        "  border: 1px solid #e5e7eb;\n",
        "  max-width: 960px;\n",
        "  min-height: 120px;\n",
        "  overflow: hidden;\n",
        "  transition: transform 150ms ease, opacity 150ms ease;\n",
        "  letter-spacing: 0.02em;\n",
    );
    let styles_a = format!(
        ".panel-a {{\n{repeated_block}}}\n\
         #app > main .sidebar > ul > li.item + li[data-state=\"open\"]:hover:not(.disabled),\n\
         #app > main .sidebar > ul > li.focused:focus-within {{\n\
           color: #2563eb !important;\n\
         }}\n\
         .empty-rule {{}}\n"
    );
    let styles_b = format!(".panel-b {{\n{repeated_block}}}\n");
    let main_scss = "@use \"./a.scss\";\n@use \"./b.scss\";\n.root { display: block; }\n";
    let repo = init_git_repo(&[
        ("codeint.json", r#"{"file_size":{"max_source_lines":10}}"#),
        ("src/main.scss", main_scss),
        ("src/a.scss", &styles_a),
        ("src/b.scss", &styles_b),
    ]);

    let (stdout, _) = run_codeint_text(repo.path(), &["check", "--format", "json", "--all"], 0);
    let report: Value = serde_json::from_str(&stdout).expect("valid json");

    let prod = &report["source_sets"]["production"];
    assert_eq!(prod["files"], 3);
    assert!(
        prod["erosion"]["findings"]
            .as_array()
            .is_some_and(|findings| !findings.is_empty()),
        "expected complex selector to trigger Erosion finding: {prod}"
    );
    assert!(
        prod["duplication"]["clone_groups"]
            .as_array()
            .is_some_and(|groups| !groups.is_empty()),
        "expected repeated declaration blocks to trigger Duplication: {prod}"
    );
    assert!(
        prod["verbosity"]["findings"]
            .as_array()
            .is_some_and(|list| {
                list.iter().any(|item| item["rule"] == "important-override")
                    && list.iter().any(|item| item["rule"] == "empty-ruleset")
            }),
        "expected CSS flagged line findings: {prod}"
    );
    assert!(
        prod["file_size"]["findings"]
            .as_array()
            .is_some_and(|findings| !findings.is_empty()),
        "expected File size finding for oversized stylesheet: {prod}"
    );
}

#[test]
fn css_tracks_import_cycles_and_orphan_files_for_import_use_and_forward() {
    let repo = init_git_repo(&[
        (
            "src/index.scss",
            "@use \"./tokens\";\n@forward \"./cycle_a\";\n.app { color: black; }\n",
        ),
        ("src/_tokens.scss", "$brand: #0055ff;\n"),
        (
            "src/cycle_a.scss",
            "@import \"./cycle_b.scss\";\n.a { padding: 4px; }\n",
        ),
        (
            "src/cycle_b.scss",
            "@use \"./cycle_a\";\n.b { margin: 4px; }\n",
        ),
        ("src/orphan.less", ".unused { color: gray; }\n"),
    ]);

    let (stdout, _) = run_codeint_text(repo.path(), &["check", "--format", "json", "--all"], 0);
    let report: Value = serde_json::from_str(&stdout).expect("valid json");
    let prod = &report["source_sets"]["production"];

    let cycles = prod["import_cycles"]["findings"]
        .as_array()
        .expect("import_cycles findings");
    assert_eq!(cycles.len(), 1, "expected one CSS import cycle: {cycles:?}");

    let orphans = prod["orphan_files"]["findings"]
        .as_array()
        .expect("orphan_files findings");
    let orphan_paths: Vec<&str> = orphans
        .iter()
        .filter_map(|item| item["path"].as_str())
        .collect();
    assert_eq!(orphan_paths, vec!["src/orphan.less"]);
}

#[test]
fn vue_and_svelte_style_blocks_are_measured_by_css_without_extension_conflict() {
    let repeated_style = concat!(
        "  display: grid;\n",
        "  grid-template-columns: repeat(3, 1fr);\n",
        "  gap: 16px;\n",
        "  padding: 20px;\n",
        "  margin: 12px auto;\n",
        "  border: 1px solid #d1d5db;\n",
        "  border-radius: 10px;\n",
        "  background: #f9fafb;\n",
        "  color: #111827;\n",
        "  box-shadow: 0 1px 3px rgba(0, 0, 0, 0.1);\n",
        "  font-size: 15px;\n",
        "  line-height: 1.4;\n",
        "  min-height: 120px;\n",
        "  max-width: 960px;\n",
        "  overflow: hidden;\n",
        "  transition: transform 150ms ease, opacity 150ms ease;\n",
        "  text-align: left;\n",
        "  letter-spacing: 0.02em;\n",
    );
    let vue_file = format!(
        "<template>\n  <section class=\"grid\">Vue</section>\n</template>\n\
         <script setup lang=\"ts\">\nexport function greet(name: string) {{ return name; }}\n</script>\n\
         <style scoped lang=\"scss\">\n@use \"./_shared\";\n.vue-grid {{\n{repeated_style}}}\n</style>\n"
    );
    let svelte_file = format!(
        "<script lang=\"ts\">\nexport function label(x: number) {{ return x + 1; }}\n</script>\n\
         <div class=\"svelte-grid\">Svelte</div>\n\
         <style>\n.svelte-grid {{\n{repeated_style}}}\n</style>\n"
    );
    let repo = init_git_repo(&[
        ("src/App.vue", &vue_file),
        ("src/Card.svelte", &svelte_file),
        ("src/_shared.scss", "$accent: #10b981;\n"),
    ]);

    let (stdout, _) = run_codeint_text(repo.path(), &["check", "--format", "json", "--all"], 0);
    let report: Value = serde_json::from_str(&stdout).expect("valid json");
    let languages = report["languages"].as_object().expect("languages object");
    assert_eq!(
        languages["typescript-javascript"]["source_sets"]["production"]["files"],
        2
    );
    assert_eq!(languages["css"]["source_sets"]["production"]["files"], 3);

    let prod = &report["source_sets"]["production"];
    assert!(
        prod["duplication"]["clone_groups"]
            .as_array()
            .is_some_and(|groups| !groups.is_empty()),
        "expected duplicate declaration blocks across .vue and .svelte <style> blocks: {prod}"
    );
    let orphans = prod["orphan_files"]["findings"]
        .as_array()
        .expect("orphan_files findings");
    assert!(
        orphans.is_empty(),
        "expected _shared.scss imported from App.vue <style> not to be orphan: {orphans:?}"
    );
}

#[test]
fn reachable_ts_stylesheet_imports_prevent_css_orphan_false_positives() {
    let repo = init_git_repo(&[
        (
            "src/index.ts",
            "import { button } from \"./button\";\n\
             import \"./theme.scss\";\n\
             import \"./inline.css?inline\";\n\
             import \"./vars.less\";\n\
             export const run = () => button();\n",
        ),
        (
            "src/button.ts",
            "import \"./button.css\";\nexport function button() { return \"ok\"; }\n",
        ),
        (
            "src/button.css",
            "@import \"./tokens.css\";\n.button { color: var(--fg); }\n",
        ),
        ("src/tokens.css", ":root { --fg: #111; }\n"),
        (
            "src/theme.scss",
            "$bg: #fff;\n.theme { background: $bg; }\n",
        ),
        ("src/inline.css", ".inline { display: inline; }\n"),
        (
            "src/vars.less",
            "@accent: #09f;\n.vars { color: @accent; }\n",
        ),
        (
            "src/orphan.ts",
            "import \"./from_orphan.css\";\nexport const dead = 1;\n",
        ),
        ("src/from_orphan.css", ".orphan-style { display: none; }\n"),
        ("src/dead.css", ".dead { opacity: 0; }\n"),
    ]);

    let (stdout, _) = run_codeint_text(repo.path(), &["check", "--format", "json", "--all"], 0);
    let report: Value = serde_json::from_str(&stdout).expect("valid json");
    let prod = &report["source_sets"]["production"];

    assert_eq!(prod["unresolved_imports"]["unresolved_imports"], 0);

    let css_orphans: Vec<&str> =
        report["languages"]["css"]["source_sets"]["production"]["orphan_files"]["findings"]
            .as_array()
            .expect("css orphan_files findings")
            .iter()
            .filter_map(|item| item["path"].as_str())
            .collect();
    assert_eq!(css_orphans, vec!["src/dead.css", "src/from_orphan.css"]);

    let ts_orphans: Vec<&str> = report["languages"]["typescript-javascript"]["source_sets"]
        ["production"]["orphan_files"]["findings"]
        .as_array()
        .expect("ts orphan_files findings")
        .iter()
        .filter_map(|item| item["path"].as_str())
        .collect();
    assert_eq!(ts_orphans, vec!["src/orphan.ts"]);
}
