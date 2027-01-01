use codeint_lang_ts::TypeScriptAndJavaScript;
use codeint_model::language::{FileModel, ImportRequest, Resolution};
use codeint_model::{LanguagePlugin, LowerError, RepoPath, SourceSet};

fn lower_file(path: &str, src: &str) -> FileModel {
    TypeScriptAndJavaScript
        .lower(&RepoPath::new(path).unwrap(), src, None)
        .unwrap()
}

fn assert_resolved(files: &[&str], cases: &[(&str, &str, &str)]) {
    let repo_files: Vec<RepoPath> = files.iter().map(|p| RepoPath::new(*p).unwrap()).collect();
    let reqs: Vec<ImportRequest> = cases
        .iter()
        .map(|(importer, specifier, _)| ImportRequest::new(*importer, *specifier))
        .collect();
    let resolved = TypeScriptAndJavaScript
        .resolve_imports(&repo_files, vec![], reqs, &[])
        .expect("resolve imports");
    for (actual, (_, _, expected)) in resolved.into_iter().zip(cases) {
        assert_eq!(actual, Resolution::Resolved(vec![(*expected).into()]));
    }
}

fn assert_unparsable_at_line(path: &str, src: &str, line: &str) {
    let result = TypeScriptAndJavaScript.lower(&RepoPath::new(path).unwrap(), src, None);
    assert!(
        matches!(result, Err(LowerError::Unparsable { message }) if message.contains(line)),
        "expected Unparsable mentioning {line} for {path}"
    );
}

#[test]
fn vue_2_options_api_extracts_script_and_preserves_line_numbers() {
    let src = "<template>\n  <div>{{ count }}</div>\n</template>\n\n<script>\nimport { helper } from './helper';\nexport default {\n  data() {\n    return { count: 0 };\n  },\n  methods: {\n    check(x) {\n      if (x > 0) {\n        return true;\n      } else {\n        return false;\n      }\n    }\n  }\n};\n</script>\n\n<style scoped>\n.box { color: red; }\n</style>\n";
    let model = lower_file("src/Counter.vue", src);
    assert_eq!(model.source_set, SourceSet::Production);
    assert_eq!(
        model.runtime_import_specifiers().collect::<Vec<_>>(),
        ["./helper"]
    );
    assert_eq!(model.functions.len(), 2);
    assert_eq!(model.functions[0].line, 8);
    assert_eq!(model.functions[0].name.as_deref(), Some("data"));
    assert_eq!(model.functions[0].cognitive_complexity, 0);
    assert_eq!(model.functions[1].line, 12);
    assert_eq!(model.functions[1].name.as_deref(), Some("check"));
    assert_eq!(model.functions[1].cognitive_complexity, 2);
    assert!(
        model
            .flagged_lines
            .iter()
            .any(|f| f.rule == "if-else-returns-boolean" && f.line == 13)
    );
}

#[test]
fn vue_3_dual_script_setup_ts_merges_both_blocks() {
    let src = "<script lang=\"ts\">\nimport { shared } from './shared';\nexport const version: number = shared();\n</script>\n\n<script setup lang=\"ts\">\nimport Child from './Child.vue';\nconst props = defineProps<{ count: number }>();\nfunction doubled(n: number): number {\n  return n > 0 ? n * 2 : 0;\n}\n</script>\n\n<template><Child :n=\"doubled(props.count)\" /></template>\n";
    let model = lower_file("src/App.vue", src);
    assert_eq!(
        model.runtime_import_specifiers().collect::<Vec<_>>(),
        ["./shared", "./Child.vue"]
    );
    assert_eq!(model.functions.len(), 1);
    assert_eq!(model.functions[0].line, 9);
    assert_eq!(model.functions[0].name.as_deref(), Some("doubled"));
    assert_eq!(model.functions[0].decision_points, 1);
    assert_eq!(model.functions[0].cognitive_complexity, 1);
}

#[test]
fn svelte_module_and_instance_scripts_and_cross_file_resolution() {
    let src = "<script context=\"module\" lang=\"ts\">\nexport const prerender = true;\n</script>\n<script lang=\"ts\">\nimport Panel from './Panel.svelte';\nlet count = 0;\n$: doubled = count > 0 ? count * 2 : 0;\nfunction inc() {\n  count += 1;\n}\n</script>\n<Panel {doubled} on:click={inc} />\n";
    let model = lower_file("src/Page.svelte", src);
    assert_eq!(
        model.runtime_import_specifiers().collect::<Vec<_>>(),
        ["./Panel.svelte"]
    );
    assert_eq!(model.functions.len(), 1);
    assert_eq!(model.functions[0].line, 8);

    assert_resolved(
        &[
            "src/App.vue",
            "src/Child.vue",
            "src/Page.svelte",
            "src/Panel.svelte",
            "src/helper.ts",
        ],
        &[
            ("src/App.vue", "./Child.vue", "src/Child.vue"),
            ("src/App.vue", "./helper", "src/helper.ts"),
            ("src/Page.svelte", "./Panel.svelte", "src/Panel.svelte"),
        ],
    );
}

#[test]
fn sfc_without_script_is_empty_and_unclosed_script_is_unparsable() {
    let empty = lower_file(
        "src/Icon.vue",
        "<template><svg /></template>\n<style>.i {}</style>\n",
    );
    assert_eq!(empty.source_lines, 0);
    assert!(empty.functions.is_empty());

    assert_unparsable_at_line(
        "src/Broken.vue",
        "<template><div /></template>\n<script>\nconst x = 1;\n",
        "line 2",
    );

    let unicode = lower_file(
        "src/Unicode.vue",
        "<template><中文>你好</中文></template>\n<script>\nexport const ok = 1;\n</script>\n",
    );
    assert_eq!(unicode.source_lines, 1);
}

#[test]
fn astro_frontmatter_and_script_extract_functions_imports_and_preserve_line_numbers() {
    let src = "---\nimport Layout from '../layouts/Layout.astro';\nimport { format } from '../lib/util';\nfunction check(flag: boolean): boolean {\n  if (flag) {\n    return true;\n  } else {\n    return false;\n  }\n}\n---\n<Layout title={format('hi')}>\n  <p>{check(true)}</p>\n</Layout>\n<style>\n  p { color: blue; }\n</style>\n<script>\nimport { init } from '../lib/client';\nfunction mount(label: string): string {\n  return init(label);\n}\nmount('ready');\n</script>\n";
    let model = lower_file("src/pages/index.astro", src);
    assert_eq!(model.source_set, SourceSet::Production);
    assert_eq!(
        model.runtime_import_specifiers().collect::<Vec<_>>(),
        ["../layouts/Layout.astro", "../lib/util", "../lib/client"]
    );
    let summary: Vec<_> = model
        .functions
        .iter()
        .map(|f| (f.line, f.name.as_deref(), f.cognitive_complexity))
        .collect();
    assert_eq!(summary, [(4, Some("check"), 2), (20, Some("mount"), 0)]);
    assert!(
        model
            .flagged_lines
            .iter()
            .any(|f| f.rule == "if-else-returns-boolean" && f.line == 5)
    );

    assert_resolved(
        &[
            "src/pages/index.astro",
            "src/layouts/Layout.astro",
            "src/lib/util.ts",
            "src/lib/client.ts",
        ],
        &[
            (
                "src/pages/index.astro",
                "../layouts/Layout.astro",
                "src/layouts/Layout.astro",
            ),
            ("src/pages/index.astro", "../lib/util", "src/lib/util.ts"),
            (
                "src/pages/index.astro",
                "../lib/client",
                "src/lib/client.ts",
            ),
        ],
    );
}

#[test]
fn astro_empty_frontmatter_json_ld_and_unclosed_frontmatter_behave_safely() {
    let no_frontmatter = lower_file(
        "src/components/Plain.astro",
        "<div>Hello</div>\n<script type=\"application/ld+json\">{\"@context\":\"https://schema.org\"}</script>\n",
    );
    assert_eq!(no_frontmatter.source_lines, 0);
    assert!(no_frontmatter.functions.is_empty());

    let empty_frontmatter = lower_file("src/components/Empty.astro", "---\n---\n<p>Static</p>\n");
    assert_eq!(empty_frontmatter.source_lines, 0);

    assert_unparsable_at_line(
        "src/components/Broken.astro",
        "---\nconst x = 1;\n",
        "line 1",
    );
}

#[test]
fn malformed_sfc_script_attributes_with_non_ascii_never_panic() {
    let vue = concat!(
        "<script =\"x\"\u{00e9} lang=\"ts\">\n",
        "export const answer: number = 42;\n",
        "</script>\n",
        "<template><div =\"y\"\u{4e2d} /></template>\n",
    );
    let vue_model = lower_file("src/Malformed.vue", vue);
    assert_eq!(vue_model.source_lines, 1);

    let svelte = concat!(
        "<script ='x'\u{4e2d} / \u{00e9} lang=\"ts\">\n",
        "export const count: number = 1;\n",
        "</script>\n",
    );
    let svelte_model = lower_file("src/Malformed.svelte", svelte);
    assert_eq!(svelte_model.source_lines, 1);

    let astro = concat!(
        "<script =\"x\"\u{00e9} lang=\"ts\">\n",
        "export const ready: boolean = true;\n",
        "</script>\n",
    );
    let astro_model = lower_file("src/Malformed.astro", astro);
    assert_eq!(astro_model.source_lines, 1);
}
