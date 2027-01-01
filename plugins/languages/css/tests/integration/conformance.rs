use codeint_lang_css::{Css, lower_embedded_styles};
use codeint_model::language::{ImportRequest, Resolution};
use codeint_model::{LanguagePlugin, LowerError, Manifest, RepoPath, SourceSet};

#[test]
fn css_scss_and_less_extensions_and_basic_lowering() {
    assert_eq!(Css.extensions(), vec!["css", "scss", "less"]);
    assert!(Css.has_imports());
    assert!(!Css.has_hazard_rules());
    assert!(Css.hazard_rules().is_empty());
    assert_eq!(
        Css.flagged_line_rules(),
        vec!["empty-ruleset", "important-override"]
    );

    let css_path = RepoPath::new("src/styles/card.css").unwrap();
    let css_src = "@import \"./tokens.css\";\n.card > .header:hover {\n  color: #111111;\n  padding: 12px;\n}\n";
    let model = Css.lower(&css_path, css_src, None).unwrap();
    assert_eq!(model.source_set, SourceSet::Production);
    assert_eq!(model.source_lines, 5);
    assert_eq!(model.functions.len(), 1);
    assert_eq!(
        model.functions[0].name.as_deref(),
        Some(".card > .header:hover")
    );
    assert!(model.functions[0].decision_points >= 2);
    assert!(model.functions[0].cognitive_complexity >= 2);
    assert!(!model.tokens.is_empty());
    assert_eq!(
        model.runtime_import_specifiers().collect::<Vec<_>>(),
        vec!["./tokens.css"]
    );

    let crlf_model = Css
        .lower(&css_path, &css_src.replace('\n', "\r\n"), None)
        .unwrap();
    assert_eq!(crlf_model, model);
}

#[test]
fn scss_use_forward_nesting_and_line_comments() {
    let scss_path = RepoPath::new("src/styles/app.scss").unwrap();
    let scss_src = "// header note\n@use \"tokens\" as *;\n@forward \"./mixins\";\n\n.layout {\n  display: grid;\n  &:hover {\n    color: red !important;\n  }\n  .empty {}\n}\n";
    let model = Css.lower(&scss_path, scss_src, None).unwrap();
    assert_eq!(model.source_set, SourceSet::Production);
    assert_eq!(
        model.runtime_import_specifiers().collect::<Vec<_>>(),
        vec!["tokens", "./mixins"]
    );
    assert_eq!(model.functions.len(), 1);
    assert!(model.functions[0].decision_points >= 2);
    assert!(model.functions[0].cognitive_complexity >= 3);
    assert!(
        model
            .flagged_lines
            .iter()
            .any(|flag| flag.rule == "important-override" && flag.line == 8)
    );
    assert!(
        model
            .flagged_lines
            .iter()
            .any(|flag| flag.rule == "empty-ruleset" && flag.line == 10)
    );
}

#[test]
fn less_import_options_and_variables() {
    let less_path = RepoPath::new("src/theme.less").unwrap();
    let less_src = "@import (reference) \"./vars.less\";\n@primary: #336699;\n.button {\n  color: @primary;\n  background: url(https://example.com/bg.png);\n}\n";
    let model = Css.lower(&less_path, less_src, None).unwrap();
    assert_eq!(
        model.runtime_import_specifiers().collect::<Vec<_>>(),
        vec!["./vars.less"]
    );
    assert_eq!(model.functions.len(), 1);
    assert_eq!(model.functions[0].name.as_deref(), Some(".button"));
}

#[test]
fn complex_selector_scores_higher_than_simple_selector() {
    let path = RepoPath::new("src/selectors.css").unwrap();
    let src = ".simple {\n  color: black;\n}\n#nav ul > li.active + li[data-open=\"true\"]:hover:not(.disabled),\n#nav ul > li.focused {\n  color: blue;\n}\n";
    let model = Css.lower(&path, src, None).unwrap();
    assert_eq!(model.functions.len(), 2);
    assert_eq!(model.functions[0].decision_points, 0);
    assert!(model.functions[1].decision_points >= 10);
    assert!(model.functions[1].cognitive_complexity >= 10);
}

fn assert_sfc_style_block(
    raw_path: &str,
    src: &str,
    expected_line: u32,
    expected_end_line: u32,
) -> codeint_model::FileModel {
    let path = RepoPath::new(raw_path).unwrap();
    let model = lower_embedded_styles(&path, src)
        .unwrap()
        .expect("sfc file with style block lowers");
    assert!(model.program_start);
    assert_eq!(model.functions.len(), 1);
    assert_eq!(model.functions[0].line, expected_line);
    assert_eq!(model.functions[0].end_line, expected_end_line);
    model
}

#[test]
fn sfc_vue_and_svelte_style_blocks_preserve_line_numbers_and_program_start() {
    let vue_src = "<template>\n  <div class=\"card\">Hello</div>\n</template>\n<script setup lang=\"ts\">\nexport const count = 1;\n</script>\n<style scoped lang=\"scss\">\n@use \"../styles/tokens\";\n.card > .title {\n  color: #222 !important;\n}\n</style>\n";
    let model = assert_sfc_style_block("src/components/Card.vue", vue_src, 9, 11);
    assert_eq!(
        model.runtime_import_specifiers().collect::<Vec<_>>(),
        vec!["../styles/tokens"]
    );
    assert!(
        model
            .flagged_lines
            .iter()
            .any(|flag| flag.rule == "important-override" && flag.line == 10)
    );

    let svelte_src = "<script>\n  let x = 1;\n</script>\n<div>{x}</div>\n<style>\n  .widget {\n    padding: 8px;\n  }\n</style>\n";
    assert_sfc_style_block("src/Widget.svelte", svelte_src, 6, 8);

    let vue_path = RepoPath::new("src/components/Card.vue").unwrap();
    let no_style_vue =
        "<template><div>Plain</div></template>\n<script>export default {};</script>\n";
    assert!(
        lower_embedded_styles(&vue_path, no_style_vue)
            .unwrap()
            .is_none()
    );
}

#[test]
fn resolves_partials_extensions_builtins_externals_and_entry_points() {
    let repo_paths: Vec<RepoPath> = [
        "package.json",
        "packages/app/package.json",
        "packages/app/src/main.scss",
        "packages/app/src/_tokens.scss",
        "packages/app/src/components/index.scss",
        "packages/app/src/unused.scss",
    ]
    .into_iter()
    .map(|p| RepoPath::new(p).unwrap())
    .collect();

    let manifests = Css.manifest_paths(&repo_paths).unwrap();
    assert_eq!(manifests, vec!["package.json", "packages/app/package.json"]);

    let analysis = Css
        .analyze_manifests(vec![
            Manifest {
                path: "package.json".to_owned(),
                text: "{}".to_owned(),
            },
            Manifest {
                path: "packages/app/package.json".to_owned(),
                text: r#"{"name":"app","style":"src/main.scss"}"#.to_owned(),
            },
        ])
        .unwrap();
    assert!(analysis.workspace_packages.is_empty());
    assert!(analysis.invalid_manifests.is_empty());

    let resolutions = Css
        .resolve_imports(
            &repo_paths,
            Vec::new(),
            vec![
                ImportRequest::new("packages/app/src/main.scss", "./tokens"),
                ImportRequest::new("packages/app/src/main.scss", "./components"),
                ImportRequest::new("packages/app/src/main.scss", "sass:math"),
                ImportRequest::new("packages/app/src/main.scss", "normalize.css"),
                ImportRequest::new("packages/app/src/main.scss", "./missing.scss"),
            ],
            &[],
        )
        .unwrap();
    assert_eq!(
        resolutions[0],
        Resolution::Resolved(vec!["packages/app/src/_tokens.scss".to_owned()])
    );
    assert_eq!(
        resolutions[1],
        Resolution::Resolved(vec!["packages/app/src/components/index.scss".to_owned()])
    );
    assert_eq!(resolutions[2], Resolution::Builtin);
    assert_eq!(
        resolutions[3],
        Resolution::External("normalize.css".to_owned())
    );
    assert!(matches!(resolutions[4], Resolution::Unresolved(_)));

    let entries = Css.entry_points(&repo_paths, Vec::new()).unwrap();
    assert!(entries.contains(&RepoPath::new("packages/app/src/main.scss").unwrap()));
    assert!(entries.contains(&RepoPath::new("packages/app/src/components/index.scss").unwrap()));
    assert!(!entries.contains(&RepoPath::new("packages/app/src/_tokens.scss").unwrap()));
    assert!(!entries.contains(&RepoPath::new("packages/app/src/unused.scss").unwrap()));
}

#[test]
fn edge_cases_empty_unsupported_unparsable_and_source_sets() {
    let empty = Css
        .lower(&RepoPath::new("src/empty.css").unwrap(), "", None)
        .unwrap();
    assert_eq!(empty.source_lines, 0);
    assert!(empty.functions.is_empty());
    assert!(empty.tokens.is_empty());

    let unsupported = Css.lower(&RepoPath::new("src/readme.txt").unwrap(), "hello", None);
    assert!(matches!(
        unsupported,
        Err(LowerError::UnsupportedFile { .. })
    ));

    let unparsable = Css.lower(
        &RepoPath::new("src/bad.css").unwrap(),
        ".a { color: red;",
        None,
    );
    assert!(matches!(unparsable, Err(LowerError::Unparsable { .. })));

    let generated = Css
        .lower(
            &RepoPath::new("dist/bundle.min.css").unwrap(),
            ".a{color:red}",
            None,
        )
        .unwrap();
    assert_eq!(generated.source_set, SourceSet::Generated);

    let test_css = Css
        .lower(
            &RepoPath::new("tests/fixtures.css").unwrap(),
            ".a { color: red; }\n",
            None,
        )
        .unwrap();
    assert_eq!(test_css.source_set, SourceSet::Test);
}

#[test]
fn sfc_with_multibyte_utf8_near_angle_brackets_does_not_panic() {
    let vue = concat!(
        "<template><p>12345\u{2014}end</p><p>12345\u{00b7}mid</p><p>12345\u{2192}next</p></template>\n",
        "<script>const x = '<12345\u{2014}y';</script>\n",
        "<style lang=\"scss\">\n",
        ".card { color: red; }\n",
        "</style>\n",
    );
    let model = lower_embedded_styles(&RepoPath::new("src/App.vue").unwrap(), vue)
        .expect("lowering Vue SFC with multi-byte UTF-8 must not panic")
        .expect("style block extracted");
    assert!(model.source_lines >= 1);
}

#[test]
fn tilde_slash_and_malformed_css_imports_never_emit_empty_external_package() {
    let repo_paths = vec![
        RepoPath::new("src/assets/app.scss").unwrap(),
        RepoPath::new("src/assets/local.scss").unwrap(),
    ];
    let requests = vec![
        ImportRequest::new("src/assets/app.scss", "~/bulma/css/bulma.css"),
        ImportRequest::new("src/assets/app.scss", "~"),
        ImportRequest::new("src/assets/app.scss", "~/"),
        ImportRequest::new("src/assets/app.scss", "~@scope/pkg/style.css"),
        ImportRequest::new("src/assets/app.scss", "~@scope/"),
        ImportRequest::new("src/assets/app.scss", "~/src/assets/local.scss"),
    ];
    let resolved = Css
        .resolve_imports(&repo_paths, Vec::new(), requests, &[])
        .expect("resolve_imports succeeds");
    assert_eq!(resolved[0], Resolution::External("bulma".to_owned()));
    assert!(matches!(resolved[1], Resolution::Unresolved(_)));
    assert!(matches!(resolved[2], Resolution::Unresolved(_)));
    assert_eq!(resolved[3], Resolution::External("@scope/pkg".to_owned()));
    assert!(matches!(resolved[4], Resolution::Unresolved(_)));
    assert_eq!(
        resolved[5],
        Resolution::Resolved(vec!["src/assets/local.scss".to_owned()])
    );
    for resolution in &resolved {
        if let Resolution::External(pkg) = resolution {
            assert!(!pkg.is_empty(), "external package name must never be empty");
        }
    }
}

#[test]
fn long_multibyte_utf8_selector_and_at_rule_headers_truncate_on_char_boundary() {
    let selector = format!(".{}\u{00e9}tail", "a".repeat(118));
    let css = format!("{selector} {{\n  color: red;\n}}\n");
    let css_model = Css
        .lower(&RepoPath::new("src/unicode.css").unwrap(), &css, None)
        .expect("long UTF-8 CSS selector must lower without panicking");
    assert_eq!(css_model.functions.len(), 1);
    let css_name = css_model.functions[0]
        .name
        .as_deref()
        .expect("selector name");
    assert_eq!(css_name, format!(".{}", "a".repeat(118)));
    assert!(css_name.len() <= 120);

    let mixin_header = format!("@mixin {}\u{4e2d}end", "b".repeat(112));
    let scss = format!("{mixin_header} {{\n  color: blue;\n}}\n");
    let scss_model = Css
        .lower(&RepoPath::new("src/unicode.scss").unwrap(), &scss, None)
        .expect("long UTF-8 SCSS @mixin header must lower without panicking");
    assert_eq!(scss_model.functions.len(), 1);
    let scss_name = scss_model.functions[0].name.as_deref().expect("mixin name");
    assert_eq!(scss_name, format!("@mixin {}", "b".repeat(112)));
    assert!(scss_name.len() <= 120);
}

#[test]
fn css_backslash_escaped_selectors_lower_cleanly_without_inflating_complexity() {
    let path = RepoPath::new("src/tailwind.css").unwrap();
    let src = concat!(
        ".\\[\\'--x\\:1\\'\\] {\n  color: red;\n}\n",
        ".content-\\[\\{\\}\\] {\n  content: \"ok\";\n}\n",
        ".hover\\:bg-red-500:hover {\n  color: blue;\n}\n",
        ".\\31 23-col {\n  width: 100%;\n}\n",
    );
    let model = Css.lower(&path, src, None).expect("escaped CSS lowers");
    assert_eq!(model.functions.len(), 4);
    assert_eq!(model.functions[0].decision_points, 0);
    assert_eq!(model.functions[1].decision_points, 0);
    assert_eq!(model.functions[2].decision_points, 1);
    assert_eq!(model.functions[3].decision_points, 0);
}

#[test]
fn less_at_brace_interpolation_in_selectors_properties_and_at_rules() {
    let path = RepoPath::new("src/components.less").unwrap();
    let src = concat!(
        "@prefix: btn;\n",
        "@prop: background;\n",
        "@bp: ~\"(min-width: 768px)\";\n",
        ".@{prefix}-primary {\n",
        "  @{prop}-color: #336699;\n",
        "  .@{prefix}-label {\n",
        "    color: white;\n",
        "  }\n",
        "}\n",
        "@media @{bp} {\n",
        "  @{prefix} {\n",
        "    padding: 4px;\n",
        "  }\n",
        "}\n",
    );
    let model = Css
        .lower(&path, src, None)
        .expect("Less interpolation lowers");
    assert_eq!(model.functions.len(), 2);
    assert_eq!(
        model.functions[0].name.as_deref(),
        Some(".@{prefix}-primary")
    );
    assert_eq!(model.functions[0].line, 4);
    assert_eq!(model.functions[0].end_line, 9);
    assert_eq!(model.functions[1].name.as_deref(), Some("@{prefix}"));
    assert_eq!(model.functions[1].line, 11);
    assert_eq!(model.functions[1].end_line, 13);
}
