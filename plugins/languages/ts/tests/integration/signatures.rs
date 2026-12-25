use codeint_lang_ts::TypeScriptAndJavaScript;
use codeint_model::{ProjectPolicy, RepoPath};

fn signature_links(source: &str) -> usize {
    let path = RepoPath::new("src/api.ts").unwrap();
    let exports = TypeScriptAndJavaScript
        .extract_exports(&path, source)
        .unwrap()
        .unwrap();
    exports
        .signatures
        .names
        .values()
        .map(|names| names.len())
        .sum()
}

fn destructured_api(names: usize) -> String {
    let rows: String = (0..names)
        .map(|index| format!("export interface R{index} {{ id: number }}\n"))
        .collect();
    let bindings: Vec<String> = (0..names).map(|index| format!("use{index}")).collect();
    let endpoints: String = (0..names)
        .map(|index| format!("e{index}: b.query<R{index}, string>({{}}),\n"))
        .collect();
    format!(
        "import {{ b, createApi }} from 'toolkit';\n{rows}export const {{ {} }} = createApi({{ e: {{\n{endpoints}}} }});\n",
        bindings.join(", ")
    )
}

#[test]
fn signature_links_grow_linearly_with_the_names_of_one_destructured_export() {
    let [small, medium, large] =
        [100, 200, 400].map(|names| signature_links(&destructured_api(names)));
    assert!(small >= 200);
    assert_eq!(large - medium, 2 * (medium - small));
}
