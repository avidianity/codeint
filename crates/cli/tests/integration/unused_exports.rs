use std::path::Path;

use serde_json::Value;

use crate::common::{init_git_repo, run_codeint_text};

fn check_unused_exports(dir: &Path) -> Vec<(String, String, String)> {
    let (stdout, _) = run_codeint_text(dir, &["check", "--format", "json", "--all"], 0);
    let report: Value = serde_json::from_str(&stdout).expect("valid JSON output");
    let section = &report["source_sets"]["production"]["unused_exports"];
    assert!(
        !section.is_null(),
        "expected unused_exports section in report"
    );
    section["findings"]
        .as_array()
        .expect("findings array")
        .iter()
        .map(|item| {
            (
                item["path"].as_str().expect("path").to_owned(),
                item["name"].as_str().expect("name").to_owned(),
                item["kind"].as_str().expect("kind").to_owned(),
            )
        })
        .collect()
}

fn owned_triples(items: &[(&str, &str, &str)]) -> Vec<(String, String, String)> {
    items
        .iter()
        .map(|(p, n, k)| ((*p).to_owned(), (*n).to_owned(), (*k).to_owned()))
        .collect()
}

#[test]
fn reports_unused_value_and_type_exports_in_reachable_files() {
    let repo = init_git_repo(&[
        (
            "package.json",
            r#"{"name": "demo", "version": "1.0.0", "main": "src/index.ts"}"#,
        ),
        (
            "src/index.ts",
            "import { usedFn } from \"./utils\";\nimport type { UsedType } from \"./utils\";\nexport const entryExport: UsedType = usedFn();\n",
        ),
        (
            "src/utils.ts",
            "export type UsedType = string;\nexport type UnusedType = number;\nexport function usedFn(): UsedType { return \"ok\"; }\nexport function unusedFn(): number { return 42; }\n",
        ),
        (
            "src/orphan.ts",
            "export function unreachableExport(): number { return 1; }\n",
        ),
    ]);

    assert_eq!(
        check_unused_exports(repo.path()),
        owned_triples(&[
            ("src/utils.ts", "UnusedType", "type"),
            ("src/utils.ts", "unusedFn", "value"),
        ])
    );
}

#[test]
fn follows_barrels_namespace_imports_and_dynamic_imports() {
    let files = [
        (
            "package.json",
            r#"{"name": "demo", "version": "1.0.0", "main": "src/index.ts"}"#,
        ),
        (
            "src/index.ts",
            concat!(
                "import { fromNamedBarrel, fromStarBarrel, nsReexport } from \"./barrel\";\n",
                "import * as partialNs from \"./ns_partial\";\n",
                "import * as escapingNs from \"./ns_escape\";\n",
                "export async function run() {\n",
                "  const dyn = await import(\"./dynamic_mod\");\n",
                "  return [fromNamedBarrel(), fromStarBarrel(), nsReexport.nsUsed(), partialNs.picked(), escapingNs, dyn];\n",
                "}\n",
            ),
        ),
        (
            "src/barrel.ts",
            "export { fromNamedBarrel } from \"./named_target\";\nexport * from \"./star_target\";\nexport * as nsReexport from \"./ns_reexport_target\";\n",
        ),
        (
            "src/named_target.ts",
            "export function fromNamedBarrel() { return 1; }\nexport function notReexported() { return 2; }\n",
        ),
        (
            "src/star_target.ts",
            "export function fromStarBarrel() { return 1; }\nexport function unusedStar() { return 2; }\n",
        ),
        (
            "src/ns_reexport_target.ts",
            "export function nsUsed() { return 1; }\n",
        ),
        (
            "src/ns_partial.ts",
            "export function picked() { return 1; }\nexport function notPicked() { return 2; }\n",
        ),
        (
            "src/ns_escape.ts",
            "export function escapedA() { return 1; }\nexport function escapedB() { return 2; }\n",
        ),
        (
            "src/dynamic_mod.ts",
            "export function loadedDynamically() { return 1; }\n",
        ),
    ];
    let repo = init_git_repo(&files);

    assert_eq!(
        check_unused_exports(repo.path()),
        owned_triples(&[
            ("src/named_target.ts", "notReexported", "value"),
            ("src/ns_partial.ts", "notPicked", "value"),
            ("src/star_target.ts", "unusedStar", "value"),
        ])
    );
}

#[test]
fn respects_jsdoc_tags_ignore_used_in_file_and_public_packages() {
    let yaml = "unused_exports:\n  keep_export_tags:\n    - \"@public\"\n    - \"@api\"\n  ignore:\n    - \"packages/app/src/helpers.ts:ignoredByConfig\"\n  ignore_exports_used_in_file: true\n  public_packages:\n    - \"packages/sdk\"\n";
    let helpers = concat!(
        "export function entryCall() { return localOnly(); }\n",
        "export function localOnly() { return 1; }\n",
        "/** @public */\nexport function keptPublic() { return 2; }\n",
        "/** @api */\nexport function keptCustomTag() { return 3; }\n",
        "export function ignoredByConfig() { return 4; }\n",
        "export function trulyUnused() { return 5; }\n",
    );
    let repo = init_git_repo(&[
        (
            "package.json",
            r#"{"name": "root", "private": true, "workspaces": ["packages/*"]}"#,
        ),
        ("codeint.yaml", yaml),
        (
            "packages/app/package.json",
            r#"{"name": "app", "version": "1.0.0", "main": "src/index.ts"}"#,
        ),
        (
            "packages/app/src/index.ts",
            "import { entryCall } from \"./helpers\";\nexport const value = entryCall();\n",
        ),
        ("packages/app/src/helpers.ts", helpers),
        (
            "packages/sdk/package.json",
            r#"{"name": "sdk", "version": "1.0.0", "main": "src/index.ts"}"#,
        ),
        (
            "packages/sdk/src/index.ts",
            "import { sdkHelper } from \"./internal\";\nexport const sdkValue = sdkHelper();\n",
        ),
        (
            "packages/sdk/src/internal.ts",
            "export function sdkHelper() { return 1; }\nexport function sdkExtraExport() { return 2; }\n",
        ),
    ]);

    assert_eq!(
        check_unused_exports(repo.path()),
        owned_triples(&[("packages/app/src/helpers.ts", "trulyUnused", "value")])
    );
}

fn demo_utils_repo(extra: &[(&str, &str)], utils_body: &str) -> tempfile::TempDir {
    let mut files = vec![
        (
            "package.json",
            r#"{"name": "demo", "version": "1.0.0", "main": "src/index.ts"}"#,
        ),
        (
            "src/index.ts",
            "import { usedFn } from \"./utils\";\nexport const out = usedFn();\n",
        ),
        ("src/utils.ts", utils_body),
    ];
    files.extend_from_slice(extra);
    init_git_repo(&files)
}

#[test]
fn trace_explains_why_an_export_is_used_or_unused() {
    let repo = demo_utils_repo(
        &[],
        "export function usedFn() { return 1; }\nexport function unusedFn() { return 2; }\n",
    );

    let (used_stdout, _) = run_codeint_text(
        repo.path(),
        &["trace", "src/utils.ts:usedFn", "--format", "json"],
        0,
    );
    let used_json: Value = serde_json::from_str(&used_stdout).expect("valid trace json");
    assert_eq!(used_json["status"], "used");
    assert_eq!(used_json["export"], "usedFn");

    let (unused_stdout, _) = run_codeint_text(
        repo.path(),
        &[
            "trace",
            "src/utils.ts",
            "--export",
            "unusedFn",
            "--format",
            "json",
        ],
        0,
    );
    let unused_json: Value = serde_json::from_str(&unused_stdout).expect("valid trace json");
    assert_eq!(unused_json["status"], "unused");
    assert_eq!(unused_json["export"], "unusedFn");
}

#[test]
fn supports_budgets_baseline_diff_regressions_and_all_output_formats() {
    let config = "budgets:\n  production:\n    unused_exports: 0\nnew_file_budgets:\n  production:\n    unused_exports: 0\n";
    let repo = demo_utils_repo(
        &[("codeint.yaml", config)],
        "export function usedFn() { return 1; }\nexport function existingUnused() { return 2; }\n",
    );

    for (fmt, needle) in [
        ("text", "existingUnused"),
        ("markdown", "Unused exports"),
        ("sarif", "unused_exports"),
        ("toon", "unused_exports"),
        ("json", "existingUnused"),
    ] {
        let (out, _) = run_codeint_text(repo.path(), &["check", "--format", fmt], 1);
        assert!(out.contains(needle), "format {fmt} missing {needle}");
    }

    let _ = run_codeint_text(repo.path(), &["baseline", "update"], 0);
    let _ = run_codeint_text(repo.path(), &["check", "--format", "json"], 0);

    std::fs::write(
        repo.path().join("src/utils.ts"),
        "export function usedFn() { return 1; }\nexport function existingUnused() { return 2; }\nexport function newlyUnused() { return 3; }\n",
    )
    .expect("update utils.ts");
    let (diff_out, _) = run_codeint_text(repo.path(), &["diff", "HEAD", "--format", "json"], 1);
    let diff_json: Value = serde_json::from_str(&diff_out).expect("valid diff json");
    let added = &diff_json["source_sets"]["production"]["unused_exports"]["new"];
    assert_eq!(added.as_array().map(Vec::len), Some(1));
    assert_eq!(added[0]["name"], "newlyUnused");
}

fn modules_of(sources: &str) -> Vec<(&str, &str)> {
    sources
        .split("=== ")
        .filter_map(|module| module.split_once('\n'))
        .collect()
}

fn check_signature_modules(modules: &[(&str, &str)]) -> Vec<String> {
    let imports: String = modules
        .iter()
        .map(|(name, _)| {
            format!("import {{ used as {name} }} from './{name}';\nconsole.log({name});\n")
        })
        .collect();
    let paths: Vec<String> = modules
        .iter()
        .map(|(name, _)| format!("src/{name}.tsx"))
        .collect();
    let files: Vec<(&str, &str)> = paths
        .iter()
        .zip(modules)
        .map(|(path, (_, source))| (path.as_str(), *source))
        .collect();
    unused_in_project(&imports, &files)
}

fn unused_in_project(main: &str, sources: &[(&str, &str)]) -> Vec<String> {
    let mut files = vec![
        (
            "package.json",
            r#"{"name": "demo", "private": true, "main": "src/main.ts"}"#,
        ),
        ("src/main.ts", main),
    ];
    files.extend_from_slice(sources);
    let repo = init_git_repo(&files);
    check_unused_exports(repo.path())
        .into_iter()
        .map(|(path, name, kind)| format!("{path}:{name} {kind}"))
        .collect()
}

#[test]
fn types_in_the_signature_of_a_used_export_are_not_unused() {
    let modules = [
        (
            "parameters",
            "export type Input = { id: string };\nexport function used(input: Input) { return input.id; }\n",
        ),
        (
            "returns",
            "export interface Output { id: string }\nexport const used = async (): Promise<Output> => ({ id: 'a' });\n",
        ),
        (
            "component_props",
            "export interface ButtonProps { label: string }\nexport function used({ label }: ButtonProps) { return <b>{label}</b>; }\n",
        ),
        (
            "wrapped_component_props",
            "import { memo } from 'react';\nexport interface CardProps { label: string }\nfunction Card(props: CardProps) { return <b>{props.label}</b>; }\nexport const used = memo(Card);\n",
        ),
        (
            "annotated_component_props",
            "import type { FC } from 'react';\nexport interface ChipProps { label: string }\nexport const used: FC<ChipProps> = (props) => <b>{props.label}</b>;\n",
        ),
        (
            "class_members",
            "export type Options = { id: string };\nexport type State = string;\nexport type Result = string;\nexport class used { constructor(options: Options) { void options; }\n  state: State = 'a';\n  protected load(): Result { return this.state; }\n}\n",
        ),
        (
            "type_arguments",
            "import { createContext } from 'react';\nexport interface Session { id: string }\nexport const used = createContext<Session | null>(null);\n",
        ),
        (
            "extends_clauses",
            "export interface Base { id: string }\nexport interface Shape { id: string }\nexport interface Child extends Base { name: string }\nexport class used implements Shape { id = 'a'; child(): Child | null { return null; } }\n",
        ),
        (
            "alias_bodies",
            "export type Left = { id: string };\nexport type Right = { name: string };\nexport type Both = Left & Partial<Right>;\nexport const used: Both = { id: 'a' };\n",
        ),
        (
            "chains_through_private_types",
            "export interface Leaf { id: string }\ninterface Branch { leaf: Leaf }\nexport interface Tree { branch: Branch }\nexport function used(tree: Tree) { return tree.branch.leaf.id; }\n",
        ),
        (
            "cycles",
            "export interface Parent { children: Child[] }\nexport interface Child { parent: Parent }\nexport function used(parent: Parent) { return parent.children.length; }\n",
        ),
        (
            "renamed_exports",
            "interface Local { id: string }\nfunction local(value: Local) { return value.id; }\nexport { local as used };\nexport type { Local as Public };\n",
        ),
        (
            "namespaced_types",
            "export type Inner = string;\nnamespace Api { export interface Body { inner: Inner } }\nexport function used(body: Api.Body) { return body.inner; }\n",
        ),
    ];
    assert_eq!(check_signature_modules(&modules), Vec::<String>::new());
}

#[test]
fn types_outside_the_signature_of_a_used_export_stay_unused() {
    let modules = [
        (
            "body_only",
            "export interface Scratch { id: string }\nexport function used() { const scratch: Scratch = { id: 'a' }; return scratch.id; }\n",
        ),
        (
            "arrow_body_only",
            "export interface Scratch { id: string }\nexport const used = () => ({ id: 'a' }) as Scratch;\n",
        ),
        (
            "private_members_only",
            "export type Secret = string;\nexport type Hidden = string;\nexport class used { private secret: Secret = 'a';\n  #hidden: Hidden = 'b';\n  read() { return this.secret + this.#hidden; }\n}\n",
        ),
        (
            "shadowed_by_a_type_parameter",
            "export type Item = string;\nexport function used<Item>(item: Item) { return item; }\n",
        ),
        (
            "unused_cycle",
            "export interface Ping { pong: Pong }\nexport interface Pong { ping: Ping }\nexport const used = 1;\n",
        ),
        (
            "unused_owner",
            "export interface Draft { id: string }\nexport function save(draft: Draft) { return draft.id; }\nexport const used = 1;\n",
        ),
        (
            "unused_value_in_between",
            "export interface Reply { id: string }\nexport class Client { reply(): Reply { return { id: 'a' }; } }\nexport function used(client: Client) { return client.reply().id; }\n",
        ),
    ];
    assert_eq!(
        check_signature_modules(&modules),
        [
            "src/arrow_body_only.tsx:Scratch type",
            "src/body_only.tsx:Scratch type",
            "src/private_members_only.tsx:Hidden type",
            "src/private_members_only.tsx:Secret type",
            "src/shadowed_by_a_type_parameter.tsx:Item type",
            "src/unused_cycle.tsx:Ping type",
            "src/unused_cycle.tsx:Pong type",
            "src/unused_owner.tsx:Draft type",
            "src/unused_owner.tsx:save value",
            "src/unused_value_in_between.tsx:Client value",
            "src/unused_value_in_between.tsx:Reply type",
        ]
    );
}

#[test]
fn inferred_export_shapes_name_only_the_types_they_contain() {
    let sources = r#"=== local_call_parameter
export interface LoadOptions { file: string }
function load(options: LoadOptions): number { return options.file.length; }
export const used = load({ file: 'a' });
=== callback_parameter
export interface Row { id: number }
export const used = [{ id: 1 }].map((row: Row) => row.id);
=== named_callback_parameter
export interface Row { id: number }
function toId(row: Row): number { return row.id; }
export const used = [{ id: 1 }].map(toId);
=== member_of_an_assertion
export interface Raw { id: number }
export const used = (JSON.parse('{}') as Raw).id;
=== member_of_a_local_call
export interface Raw { id: number }
function load(): Raw { return { id: 1 }; }
export const used = load().id;
=== immediately_invoked_parameter
export interface Seed { id: number }
export const used = ((seed: Seed) => seed.id)({ id: 1 });
=== annotated_parameter_default
export interface Raw { id: number }
export function used(id: number = (JSON.parse('{}') as Raw).id) { return id; }
=== annotated_value
export interface Raw { id: number }
export const used: (id: number) => number = (id = (JSON.parse('{}') as Raw).id) => id;
=== satisfies
export interface Rule { id: number }
export const used = { id: 1 } satisfies Rule;
"#;
    assert_eq!(
        check_signature_modules(&modules_of(sources)),
        [
            "src/annotated_parameter_default.tsx:Raw type",
            "src/annotated_value.tsx:Raw type",
            "src/callback_parameter.tsx:Row type",
            "src/immediately_invoked_parameter.tsx:Seed type",
            "src/local_call_parameter.tsx:LoadOptions type",
            "src/member_of_a_local_call.tsx:Raw type",
            "src/member_of_an_assertion.tsx:Raw type",
            "src/named_callback_parameter.tsx:Row type",
            "src/satisfies.tsx:Rule type",
        ]
    );
}

#[test]
fn inferred_export_shapes_keep_the_types_they_contain() {
    let sources = r#"=== local_call_result
export interface Loaded { id: number }
export function load(): Loaded { return { id: 1 }; }
export const used = load();
=== callback_result
export interface Row { id: number }
export const used = [1].map((id): Row => ({ id }));
=== assertion
export interface Raw { id: number }
export const used = JSON.parse('{}') as Raw;
=== parameter_default
export interface Raw { id: number }
export function used(raw = JSON.parse('{}') as Raw) { return raw.id; }
=== object_members
export interface Save { id: number }
export interface State { id: number }
const state: State = { id: 1 };
export const used = { state, save(input: Save) { return input.id; } };
=== inline_component
import { memo } from 'react';
export interface CardProps { label: string }
export const used = memo((props: CardProps) => <b>{props.label}</b>);
=== curried_wrapper
import * as redux from 'redux';
export interface CardProps { label: string }
function Card(props: CardProps) { return <b>{props.label}</b>; }
export const used = redux.connect()(Card);
=== module_member_wrapper
import * as React from 'react';
export type PanelProps = { title: string };
class Panel extends React.Component<PanelProps> {}
export const used = React.memo(Panel);
=== new_local_class
export interface State { id: number }
class Store { state: State = { id: 1 }; }
export const used = new Store();
=== awaited_local_call
export interface Loaded { id: number }
async function load(): Promise<Loaded> { return { id: 1 }; }
export const used = await load();
=== library_builder
import { init } from 'rpc';
export interface Context { id: number }
const rpc = init.context<Context>().create();
export const used = rpc.procedure;
"#;
    assert_eq!(
        check_signature_modules(&modules_of(sources)),
        ["src/local_call_result.tsx:load value"]
    );
}

#[test]
fn a_type_and_a_value_with_one_name_are_judged_separately_in_either_order() {
    let value = "export const Role = { admin: 'a' } as const;\n";
    let role_type = "export type Role = { grant: Grant };\n";
    let rest = "export interface Grant { id: string }\nexport function used(role: Role) { return role.grant.id; }\n";
    let value_first = format!("{value}{role_type}{rest}");
    let type_first = format!("{role_type}{value}{rest}");
    let listed = format!(
        "const Role = {{ admin: 'a' }} as const;\ntype Role = {{ grant: Grant }};\nexport {{ Role }};\n{rest}"
    );
    let value_used = "export interface Grant { id: string }\nexport type used = { grant: Grant };\nexport const used = 1;\n";
    let neither_used = format!(
        "{role_type}{value}export interface Grant {{ id: string }}\nexport const used = 1;\n"
    );
    assert_eq!(
        check_signature_modules(&[
            ("listed", &listed),
            ("neither_used", &neither_used),
            ("type_first", &type_first),
            ("value_first", &value_first),
            ("value_used", value_used),
        ]),
        [
            "src/listed.tsx:Role value",
            "src/neither_used.tsx:Grant type",
            "src/neither_used.tsx:Role type",
            "src/type_first.tsx:Role value",
            "src/value_first.tsx:Role value",
        ]
    );
}

#[test]
fn reads_from_built_ins_do_not_keep_the_types_inside_them() {
    let types = "export interface Entry { a: 1 }\nconst cache = new Map<string, Entry>();\nfunction tick(entry?: Entry) { return entry; }\nconst rows = ['a'].map((id): Entry => ({ a: 1 }));\nconst { stringify } = JSON;\nconst toNumber = Number;\n";
    let reads = [
        ("property", "cache.size"),
        ("method", "cache.has('x')"),
        ("inline_property", "new Map<string, Entry>().size"),
        ("number", "Number(process.env.X as unknown as Entry)"),
        ("string", "String({ a: 1 } as Entry)"),
        ("json", "JSON.stringify({ a: 1 } as Entry)"),
        ("callback", "setTimeout(tick, 1)"),
        ("array_length", "rows.length"),
        ("destructured_built_in", "stringify({ a: 1 } as Entry)"),
        ("aliased_built_in", "toNumber({ a: 1 } as unknown as Entry)"),
    ];
    let mut sources: Vec<(&str, String)> = reads
        .iter()
        .map(|(name, read)| (*name, format!("{types}export const used = {read};\n")))
        .collect();
    sources.push((
        "destructured",
        format!("{types}export const {{ size: used }} = cache;\n"),
    ));
    let modules: Vec<(&str, &str)> = sources
        .iter()
        .map(|(name, source)| (*name, source.as_str()))
        .collect();
    let mut expected: Vec<String> = modules
        .iter()
        .map(|(name, _)| format!("src/{name}.tsx:Entry type"))
        .collect();
    expected.sort();
    assert_eq!(check_signature_modules(&modules), expected);
}

#[test]
fn reads_from_library_builders_keep_the_types_inside_them() {
    let sources = r#"=== builder_chain
import { router } from 'toolkit';
export type Viewer = { id: number };
const route = router<Viewer>().route;
const page = route.get('id');
export const used = page.handler;
=== destructured_builder
import { createApi, builder } from 'toolkit';
export interface Row { id: number }
export const { used } = createApi({ rows: builder.query<Row, string>({}) });
=== dynamic_import
export interface BadgeProps { label: string }
function Badge(props: BadgeProps) { return <u>{props.label}</u>; }
const { wrap } = await import('toolkit');
export const used = wrap(Badge);
=== import_equals
import kit = require('toolkit');
export interface PanelProps { title: string }
class Panel { props: PanelProps = { title: 'a' }; }
const wrapPanel = kit.wrapper();
export const used = wrapPanel(Panel);
=== awaited_client
import { client } from 'toolkit';
export interface Loaded { id: number }
export const used = (await client.get<Loaded>('/')).data;
=== local_factory
import { compose } from 'toolkit';
export interface TileProps { label: string }
function Tile(props: TileProps) { return <i>{props.label}</i>; }
const enhance = compose('a');
export const used = enhance(Tile);
=== destructured_local_call
export interface Session { id: number }
interface Setup<T> { used: T }
function setup<T>(): Setup<T> { return JSON.parse('{}'); }
export const { used } = setup<Session>();
=== container
export interface Entry { a: 1 }
const cache = new Map<string, Entry>();
export const used = { cache };
"#;
    assert_eq!(
        check_signature_modules(&modules_of(sources)),
        Vec::<String>::new()
    );
}

#[test]
fn the_implementation_signature_of_an_overload_keeps_no_types() {
    let sources = r#"=== function_overload
export interface Seen { id: string }
export interface Hidden { id: string }
export function used(a: string): Seen;
export function used(a: number): void;
export function used(a: string | number | Hidden): unknown { return a; }
=== listed_function
export interface Hidden { id: string }
function used(a: string): void;
function used(a: string | Hidden): void { void a; }
export { used };
=== method
export interface Seen { id: string }
export interface Hidden { id: string }
export class used {
  static create(a: Seen): void;
  static create(a: Seen | Hidden): void { void a; }
  read(a: string): void;
  read(a: string | Hidden): void { void a; }
  [Symbol.iterator](): void;
  [Symbol.iterator](a?: Hidden): void { void a; }
}
=== constructor_overload
export interface Hidden { id: string }
export interface Shown { id: string }
export class used {
  constructor(a: string);
  constructor(a: string | Hidden, readonly shown?: Shown) { void a; }
}
=== neighbors
export interface Shown { id: string }
export abstract class used {
  abstract open(): void;
  close(a: Shown): void { void a; }
  static read(): void;
  static read(a?: string): void { void a; }
  read(a: Shown): void { void a; }
}
=== namespace_overload
export interface Hidden { id: string }
export namespace used {
  export function read(a: string): void;
  export function read(a: string | Hidden): void { void a; }
}
"#;
    assert_eq!(
        check_signature_modules(&modules_of(sources)),
        [
            "src/constructor_overload.tsx:Hidden type",
            "src/function_overload.tsx:Hidden type",
            "src/listed_function.tsx:Hidden type",
            "src/method.tsx:Hidden type",
            "src/namespace_overload.tsx:Hidden type",
        ]
    );
}

#[test]
fn inner_type_names_do_not_keep_an_outer_export_of_the_same_name() {
    let sources = r#"=== infer
export type Item = string;
type Unwrap<T> = T extends Array<infer Item> ? Item : never;
export function used(value: Unwrap<string[]>) { return value; }
=== infer_other_branch
export type Item = string;
export const used = (value: Promise<string> extends Promise<infer Item> ? Item : Item) => value;
=== namespace
export type Item = string;
namespace Api { export type Item = number; export interface Body { item: Item } }
export class used { constructor(readonly body: Api.Body) {} }
"#;
    assert_eq!(
        check_signature_modules(&modules_of(sources)),
        ["src/infer.tsx:Item type", "src/namespace.tsx:Item type"]
    );
}

#[test]
fn props_types_of_used_single_file_components_are_not_unused() {
    let unused = unused_in_project(
        "import Card from './Card.vue';\nimport Chip from './Chip.svelte';\nimport Tile from './Tile.svelte';\nimport Row from './Row.astro';\nconsole.log(Card, Chip, Tile, Row);\n",
        &[
            (
                "src/Card.vue",
                "<script lang=\"ts\">\nexport interface CardProps { title: string }\nexport interface CardStray { id: string }\n</script>\n<script setup lang=\"ts\">\nwithDefaults(defineProps<CardProps>(), { title: 'a' });\n</script>\n<template><p>{{ title }}</p></template>\n",
            ),
            (
                "src/Chip.svelte",
                "<script module lang=\"ts\">\nexport interface ChipProps { label: string }\nexport interface ChipStray { id: string }\n</script>\n<script lang=\"ts\">\nlet { label }: ChipProps = $props();\n</script>\n<p>{label}</p>\n",
            ),
            (
                "src/Tile.svelte",
                "<script context=\"module\" lang=\"ts\">\nexport interface TileItem { label: string }\nexport interface TileStray { id: string }\n</script>\n<script lang=\"ts\">\nexport let item: TileItem;\n</script>\n<p>{item.label}</p>\n",
            ),
            (
                "src/Row.astro",
                "---\nexport interface Props { label: string }\nexport interface RowStray { id: string }\nconst { label } = Astro.props;\n---\n<p>{label}</p>\n",
            ),
        ],
    );
    let types: Vec<&String> = unused
        .iter()
        .filter(|finding| finding.ends_with(" type"))
        .collect();
    assert_eq!(
        types,
        [
            "src/Card.vue:CardStray type",
            "src/Chip.svelte:ChipStray type",
            "src/Row.astro:RowStray type",
            "src/Tile.svelte:TileStray type",
        ]
    );
}

#[test]
fn types_imported_only_for_a_used_signature_follow_type_imports() {
    let unused = unused_in_project(
        "import { load } from './load';\nconsole.log(load());\n",
        &[
            (
                "src/load.ts",
                "import type { Page } from './page';\nexport function load(): Page | null { return null; }\n",
            ),
            (
                "src/page.ts",
                "export interface Page { block: Block }\nexport interface Block { id: string }\nexport interface Stray { id: string }\n",
            ),
        ],
    );
    assert_eq!(unused, ["src/page.ts:Stray type"]);
}

#[test]
fn trace_explains_an_unused_value_whose_type_a_signature_keeps() {
    let repo = demo_utils_repo(
        &[],
        "export type Role = { id: string };\nexport const Role = { admin: 'a' } as const;\nexport function usedFn(role: Role) { return role.id; }\n",
    );
    let args = ["trace", "src/utils.ts:Role", "--format", "json"];
    let (stdout, _) = run_codeint_text(repo.path(), &args, 0);
    let json: Value = serde_json::from_str(&stdout).expect("valid trace json");
    assert_eq!(json["status"], "unused");
    assert_eq!(
        json["reasons"],
        serde_json::json!([
            "no reachable Production file imports this export",
            "only its type is named in the signature of export \"usedFn\"",
        ])
    );
}

#[test]
fn trace_names_the_export_whose_signature_keeps_a_type() {
    let repo = demo_utils_repo(
        &[],
        "export interface Leaf { id: string }\nexport interface Tree { leaf: Leaf }\nexport interface Stray { id: string }\nexport function usedFn(): Tree { return { leaf: { id: 'a' } }; }\n",
    );
    let trace = |name: &str| {
        let target = format!("src/utils.ts:{name}");
        let (stdout, _) = run_codeint_text(repo.path(), &["trace", &target, "--format", "json"], 0);
        let json: Value = serde_json::from_str(&stdout).expect("valid trace json");
        (json["status"].clone(), json["reasons"][0].clone())
    };
    let kept_by = |keeper: &str| {
        (
            Value::from("kept"),
            Value::from(format!("named in the signature of export \"{keeper}\"")),
        )
    };
    assert_eq!(trace("Tree"), kept_by("usedFn"));
    assert_eq!(trace("Leaf"), kept_by("Tree"));
    assert_eq!(trace("Stray").0, "unused");
}
