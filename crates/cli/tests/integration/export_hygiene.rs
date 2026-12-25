use std::path::Path;

use serde_json::{Value, json};
use tempfile::TempDir;

use crate::common::{commit_all, init_git_repo, run_codeint_text};

const DEMO_PACKAGE_JSON: &str = r#"{"name": "demo", "version": "1.0.0", "main": "src/index.ts"}"#;

fn ts_project(extra_files: &[(&str, &str)]) -> TempDir {
    let mut files = vec![("package.json", DEMO_PACKAGE_JSON)];
    files.extend_from_slice(extra_files);
    init_git_repo(&files)
}

fn hygiene_findings(dir: &Path, expected_exit: i32) -> Vec<Value> {
    let (stdout, _) = run_codeint_text(dir, &["check", "--format", "json", "--all"], expected_exit);
    let parsed: Value = serde_json::from_str(&stdout).expect("valid JSON output");
    parsed["source_sets"]["production"]["export_hygiene"]["findings"]
        .as_array()
        .expect("export_hygiene findings")
        .clone()
}

fn finding_summaries(findings: &[Value]) -> Vec<String> {
    findings
        .iter()
        .map(|row| {
            format!(
                "{}:{}:{}",
                row["path"].as_str().unwrap_or_default(),
                row["name"].as_str().unwrap_or_default(),
                row["kind"].as_str().unwrap_or_default()
            )
        })
        .collect()
}

fn write_hygiene_config(dir: &Path, raw: &str) {
    std::fs::write(dir.join("codeint.json"), raw).expect("write config");
}

#[test]
fn reports_duplicate_exports_excluding_default_and_reexports_and_respects_switch() {
    let repo = ts_project(&[
        (
            "src/index.ts",
            "export { formatDate } from \"./a\";\nexport { otherFn } from \"./b\";\n",
        ),
        (
            "src/a.ts",
            "export function formatDate(): string { return \"a\"; }\nexport default function aDefault() { return 1; }\n",
        ),
        (
            "src/b.ts",
            "export function formatDate(): string { return \"b\"; }\nexport function otherFn(): number { return 2; }\nexport default function bDefault() { return 2; }\n",
        ),
    ]);

    let findings = hygiene_findings(repo.path(), 0);
    assert_eq!(
        finding_summaries(&findings),
        vec![
            "src/a.ts:formatDate:duplicate_exports",
            "src/b.ts:formatDate:duplicate_exports",
        ]
    );
    assert_eq!(findings[0]["related_paths"], json!(["src/b.ts"]));
    assert_eq!(findings[1]["related_paths"], json!(["src/a.ts"]));

    write_hygiene_config(
        repo.path(),
        r#"{"export_hygiene":{"duplicate_exports":false}}"#,
    );
    assert!(hygiene_findings(repo.path(), 0).is_empty());
}

#[test]
fn reports_duplicate_export_aliases_and_respects_switch() {
    let repo = ts_project(&[
        (
            "src/index.ts",
            "export { alpha, beta, one, two, reA, reB } from \"./mod\";\n",
        ),
        ("src/other.ts", "export function shared() { return 1; }\n"),
        (
            "src/mod.ts",
            concat!(
                "export function alpha() { return 1; }\n",
                "export { alpha as beta };\n",
                "const local = 2;\n",
                "export { local as one, local as two };\n",
                "export { shared as reA, shared as reB } from \"./other\";\n",
            ),
        ),
    ]);

    assert_eq!(
        finding_summaries(&hygiene_findings(repo.path(), 0)),
        vec![
            "src/mod.ts:alpha:duplicate_export_aliases",
            "src/mod.ts:local:duplicate_export_aliases",
            "src/mod.ts:shared:duplicate_export_aliases",
        ]
    );

    write_hygiene_config(
        repo.path(),
        r#"{"export_hygiene":{"duplicate_export_aliases":false}}"#,
    );
    assert!(hygiene_findings(repo.path(), 0).is_empty());
}

#[test]
fn reports_private_type_leaks_when_enabled_and_ignores_shadowed_or_exported_types() {
    let repo = ts_project(&[(
        "src/index.ts",
        concat!(
            "type SecretConfig = { token: string };\n",
            "interface HiddenState { count: number }\n",
            "type PublicLater = { ok: boolean };\n",
            "type T = number;\n",
            "export function build(cfg: SecretConfig): HiddenState { return { count: cfg.token.length }; }\n",
            "export function identity<T>(value: T): T { return value; }\n",
            "export function safe(p: PublicLater): boolean { return p.ok; }\n",
            "export type { PublicLater };\n",
            "export class Service {\n",
            "  private hidden: HiddenState = { count: 0 };\n",
            "  public load(): SecretConfig { return { token: String(this.hidden.count) }; }\n",
            "}\n",
        ),
    )]);

    assert!(hygiene_findings(repo.path(), 0).is_empty());

    write_hygiene_config(
        repo.path(),
        r#"{"export_hygiene":{"private_type_leaks":true}}"#,
    );
    let leaks: Vec<String> = hygiene_findings(repo.path(), 0)
        .iter()
        .map(|row| {
            format!(
                "{}->{}",
                row["name"].as_str().unwrap_or_default(),
                row["leaked_type"].as_str().unwrap_or_default()
            )
        })
        .collect();
    assert_eq!(
        leaks,
        vec![
            "Service->SecretConfig",
            "build->HiddenState",
            "build->SecretConfig",
        ]
    );
}

#[test]
fn reports_test_only_exports_using_test_source_set_when_enabled() {
    let repo = ts_project(&[
        (
            "src/index.ts",
            "import { prodFn } from \"./utils\";\nexport function run() { return prodFn(); }\n",
        ),
        (
            "src/utils.ts",
            concat!(
                "export function prodFn() { return 1; }\n",
                "export function testOnlyFn() { return 2; }\n",
                "export function deadEverywhere() { return 3; }\n",
            ),
        ),
        (
            "src/barrel.ts",
            "export { barrelTestOnly } from \"./deep\";\n",
        ),
        (
            "src/deep.ts",
            "export function barrelTestOnly() { return 4; }\n",
        ),
        (
            "src/utils.test.ts",
            concat!(
                "import { run } from \"./index\";\n",
                "import { prodFn, testOnlyFn } from \"./utils\";\n",
                "import { barrelTestOnly } from \"./barrel\";\n",
                "export const tested = [run(), prodFn(), testOnlyFn(), barrelTestOnly()];\n",
            ),
        ),
    ]);

    assert!(hygiene_findings(repo.path(), 0).is_empty());

    write_hygiene_config(
        repo.path(),
        r#"{"export_hygiene":{"test_only_exports":true}}"#,
    );
    let findings = hygiene_findings(repo.path(), 0);
    assert_eq!(
        finding_summaries(&findings),
        vec![
            "src/deep.ts:barrelTestOnly:test_only_exports",
            "src/utils.ts:testOnlyFn:test_only_exports",
        ]
    );
    assert_eq!(findings[0]["test_importers"], json!(["src/utils.test.ts"]));
    assert_eq!(findings[1]["test_importers"], json!(["src/utils.test.ts"]));
}

#[test]
fn export_hygiene_works_with_budgets_baseline_diff_sarif_codeclimate_and_markdown() {
    let repo = ts_project(&[
        (
            "codeint.json",
            r#"{"budgets":{"production":{"export_hygiene":0}}}"#,
        ),
        ("src/index.ts", "export { alpha } from \"./a\";\n"),
        ("src/a.ts", "export function alpha() { return 1; }\n"),
    ]);

    assert!(hygiene_findings(repo.path(), 0).is_empty());

    std::fs::write(
        repo.path().join("src/b.ts"),
        "export function alpha() { return 2; }\n",
    )
    .expect("write src/b.ts");
    commit_all(repo.path(), "introduce duplicate export");

    assert_eq!(hygiene_findings(repo.path(), 1).len(), 2);

    let (sarif_out, _) = run_codeint_text(repo.path(), &["check", "--format", "sarif"], 1);
    assert!(sarif_out.contains("\"ruleId\": \"export_hygiene\""));

    let (cc_out, _) = run_codeint_text(repo.path(), &["check", "--format", "codeclimate"], 1);
    assert!(cc_out.contains("\"check_name\": \"codeint/export_hygiene\""));

    let (md_out, _) = run_codeint_text(repo.path(), &["check", "--format", "markdown"], 1);
    assert!(md_out.contains("Export hygiene"));

    let (diff_out, _) = run_codeint_text(repo.path(), &["diff", "HEAD~1", "--format", "json"], 1);
    let diff: Value = serde_json::from_str(&diff_out).expect("valid diff JSON");
    assert_eq!(
        diff["source_sets"]["production"]["export_hygiene"]["new"]
            .as_array()
            .expect("new findings")
            .len(),
        2
    );

    run_codeint_text(repo.path(), &["baseline", "update"], 0);
    run_codeint_text(repo.path(), &["check", "--format", "json"], 0);
}

fn framework_repo(package_json: &str, sources: &[(&str, &str)]) -> TempDir {
    let mut files = vec![("package.json", package_json)];
    files.extend_from_slice(sources);
    init_git_repo(&files)
}

const NEXT_PACKAGE_JSON: &str = r#"{"name":"shop","private":true,"dependencies":{"next":"16.0.0","react":"19.0.0","react-dom":"19.0.0"}}"#;

const NEXT_ROUTE_FILES: [(&str, &str); 15] = [
    ("next.config.mjs", "export default {};\n"),
    (
        "app/layout.tsx",
        "export const metadata = { title: 'Shop' };\nexport const viewport = {};\nexport default function Layout() { return null; }\n",
    ),
    (
        "app/a/page.tsx",
        "export const metadata = { title: 'A' };\nexport const viewport = {};\nexport const dynamic = 'auto';\nexport default function Page() { return null; }\n",
    ),
    (
        "app/b/page.tsx",
        "export const metadata = { title: 'B' };\nexport const dynamic = 'error';\nexport default function Page() { return null; }\n",
    ),
    (
        "app/c/page.tsx",
        "export async function generateMetadata() { return { title: 'C' }; }\nexport default function Page() { return null; }\n",
    ),
    (
        "app/d/page.tsx",
        "export async function generateMetadata() { return { title: 'D' }; }\nexport default function Page() { return null; }\n",
    ),
    (
        "app/not-found.tsx",
        "export const metadata = { title: 'Missing' };\nexport default function NotFound() { return null; }\n",
    ),
    (
        "app/api/orders/route.ts",
        "export const dynamic = 'force-dynamic';\nexport function GET() { return Response.json([]); }\nexport function POST() { return Response.json({}); }\n",
    ),
    (
        "app/api/carts/route.ts",
        "export function GET() { return Response.json([1]); }\nexport function POST() { return Response.json({ id: 1 }); }\n",
    ),
    (
        "proxy.ts",
        "export function proxy() { return null; }\nexport const config = { matcher: '/a' };\n",
    ),
    (
        "pages/api/upload.ts",
        "export const config = { api: { bodyParser: false } };\nexport default function handler() {}\n",
    ),
    (
        "pages/api/webhook.ts",
        "export const config = { api: { bodyParser: true } };\nexport default function handler() {}\n",
    ),
    (
        "pages/x.tsx",
        "export async function getStaticProps() { return { props: { x: 1 } }; }\nexport default function X() { return null; }\n",
    ),
    (
        "pages/y.tsx",
        "export async function getStaticProps() { return { props: { y: 1 } }; }\nexport default function Y() { return null; }\n",
    ),
    ("app/a/helper.ts", "export const label = 'a';\n"),
];

#[test]
fn duplicate_exports_skips_names_next_reads_from_route_files() {
    let repo = framework_repo(NEXT_PACKAGE_JSON, &NEXT_ROUTE_FILES);
    assert_eq!(
        finding_summaries(&hygiene_findings(repo.path(), 0)),
        Vec::<String>::new()
    );

    write_hygiene_config(
        repo.path(),
        r#"{"framework_profiles":false,"entry_points":["app/**","pages/**","proxy.ts"]}"#,
    );
    let without_profile = finding_summaries(&hygiene_findings(repo.path(), 0));
    for expected in [
        "app/a/page.tsx:metadata:duplicate_exports",
        "app/not-found.tsx:metadata:duplicate_exports",
        "app/c/page.tsx:generateMetadata:duplicate_exports",
        "app/b/page.tsx:dynamic:duplicate_exports",
        "app/api/orders/route.ts:POST:duplicate_exports",
        "proxy.ts:config:duplicate_exports",
        "pages/api/upload.ts:config:duplicate_exports",
        "pages/x.tsx:getStaticProps:duplicate_exports",
    ] {
        assert!(
            without_profile.iter().any(|row| row == expected),
            "{expected} missing from {without_profile:?}"
        );
    }
}

#[test]
fn duplicate_exports_reports_framework_names_in_modules_next_does_not_read_them_from() {
    let repo = framework_repo(
        NEXT_PACKAGE_JSON,
        &[
            (
                "app/a/page.tsx",
                "export const metadata = { title: 'A' };\nexport const GET = 1;\nexport default function Page() { return null; }\n",
            ),
            (
                "app/api/orders/route.ts",
                "export const metadata = { title: 'route' };\nexport function GET() { return Response.json([]); }\n",
            ),
            ("lib/one.ts", "export const POST = 1;\n"),
            ("lib/two.ts", "export const POST = 2;\n"),
            ("lib/page.ts", "export const metadata = { title: 'lib' };\n"),
        ],
    );
    let findings = hygiene_findings(repo.path(), 0);
    assert_eq!(
        finding_summaries(&findings),
        vec![
            "app/a/page.tsx:GET:duplicate_exports",
            "app/api/orders/route.ts:metadata:duplicate_exports",
            "lib/one.ts:POST:duplicate_exports",
            "lib/page.ts:metadata:duplicate_exports",
            "lib/two.ts:POST:duplicate_exports",
        ]
    );
    assert_eq!(
        findings[3]["related_paths"],
        json!(["app/a/page.tsx", "app/api/orders/route.ts"])
    );
}

#[test]
fn duplicate_exports_reads_next_file_kinds_relative_to_each_workspace_package() {
    let repo = init_git_repo(&[
        (
            "package.json",
            r#"{"name":"root","private":true,"workspaces":["apps/*"]}"#,
        ),
        ("apps/web/package.json", NEXT_PACKAGE_JSON),
        (
            "apps/web/src/app/a/page.tsx",
            "export const metadata = { title: 'A' };\nexport default function Page() { return null; }\n",
        ),
        (
            "apps/web/src/app/b/page.tsx",
            "export const metadata = { title: 'B' };\nexport default function Page() { return null; }\n",
        ),
        (
            "apps/tool/package.json",
            r#"{"name":"tool","main":"app/a/page.ts"}"#,
        ),
        (
            "apps/tool/app/a/page.ts",
            "export const metadata = { title: 'A' };\n",
        ),
        (
            "apps/tool/app/b/page.ts",
            "export const metadata = { title: 'B' };\n",
        ),
    ]);
    assert_eq!(
        finding_summaries(&hygiene_findings(repo.path(), 0)),
        vec![
            "apps/tool/app/a/page.ts:metadata:duplicate_exports",
            "apps/tool/app/b/page.ts:metadata:duplicate_exports",
        ]
    );
}

const NEXT_PAGE: &str = "export default function Page() { return null; }\n";

#[test]
fn duplicate_exports_reports_src_routes_that_next_ignores_for_a_root_router_directory() {
    let model_a = "export const config = { theme: 'a' };\n";
    let model_b = "export const config = { theme: 'b' };\n";
    let sources = [
        ("src/pages/cart/model/settings.ts", model_a),
        ("src/pages/home/model/settings.ts", model_b),
        ("src/proxy.ts", model_a),
    ];
    let reported = [
        "src/pages/cart/model/settings.ts:config:duplicate_exports",
        "src/pages/home/model/settings.ts:config:duplicate_exports",
        "src/proxy.ts:config:duplicate_exports",
    ];
    for root_file in [
        ("app/page.tsx", NEXT_PAGE),
        ("pages/index.tsx", NEXT_PAGE),
        ("app/globals.css", "body { margin: 0; }\n"),
    ] {
        let mut files = vec![root_file];
        files.extend(sources);
        let repo = framework_repo(NEXT_PACKAGE_JSON, &files);
        assert_eq!(
            finding_summaries(&hygiene_findings(repo.path(), 0)),
            reported,
            "{}",
            root_file.0
        );
    }
    let src_only = framework_repo(NEXT_PACKAGE_JSON, &sources);
    assert_eq!(
        finding_summaries(&hygiene_findings(src_only.path(), 0)),
        Vec::<String>::new()
    );
}

#[test]
fn duplicate_exports_reports_names_in_private_app_folders() {
    let first =
        "export const metadata = { title: 'A' };\nexport default function A() { return null; }\n";
    let second =
        "export const metadata = { title: 'B' };\nexport default function B() { return null; }\n";
    let repo = framework_repo(
        NEXT_PACKAGE_JSON,
        &[
            ("app/page.tsx", first),
            ("app/_lib/page.tsx", second),
            ("app/shop/_x/deep/layout.tsx", second),
            ("app/%5Fpublic/page.tsx", second),
        ],
    );
    assert_eq!(
        finding_summaries(&hygiene_findings(repo.path(), 0)),
        [
            "app/_lib/page.tsx:metadata:duplicate_exports",
            "app/shop/_x/deep/layout.tsx:metadata:duplicate_exports",
        ]
    );
}

#[test]
fn duplicate_exports_skips_names_sveltekit_and_astro_read_from_route_files() {
    let kit = framework_repo(
        r#"{"name":"kit","private":true,"devDependencies":{"@sveltejs/kit":"2.0.0","svelte":"5.0.0"}}"#,
        &[
            ("svelte.config.js", "export default {};\n"),
            (
                "src/routes/a/+page.svelte",
                "<script>\nexport let data;\n</script>\n<p>{data}</p>\n",
            ),
            (
                "src/routes/b/+page.svelte",
                "<script>\nexport let data;\n</script>\n<h1>{data}</h1>\n",
            ),
            (
                "src/routes/a/+page.ts",
                "export const prerender = true;\nexport function load() { return { a: 1 }; }\n",
            ),
            (
                "src/routes/b/+page.ts",
                "export const prerender = false;\nexport function load() { return { b: 1 }; }\n",
            ),
            (
                "src/routes/api/a/+server.ts",
                "export function GET() { return new Response('a'); }\n",
            ),
            (
                "src/routes/api/b/+server.ts",
                "export function GET() { return new Response('b'); }\n",
            ),
            ("src/lib/one.ts", "export const load = 1;\n"),
        ],
    );
    assert_eq!(
        finding_summaries(&hygiene_findings(kit.path(), 0)),
        vec!["src/lib/one.ts:load:duplicate_exports"]
    );

    let astro = framework_repo(
        r#"{"name":"site","private":true,"dependencies":{"astro":"5.0.0"}}"#,
        &[
            ("astro.config.mjs", "export default {};\n"),
            (
                "src/pages/a.astro",
                "---\nexport const prerender = false;\n---\n<p>a</p>\n",
            ),
            (
                "src/pages/b.astro",
                "---\nexport const prerender = false;\n---\n<p>b</p>\n",
            ),
            (
                "src/pages/a.json.ts",
                "export const GET = () => new Response('a');\n",
            ),
            (
                "src/pages/b.json.ts",
                "export const GET = () => new Response('b');\n",
            ),
        ],
    );
    assert!(hygiene_findings(astro.path(), 0).is_empty());
}
