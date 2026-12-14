use std::path::Path;

use serde_json::Value;

use crate::common::{init_git_repo, run_codeint_text};

const DEMO_PACKAGE_JSON: &str = r#"{"name": "demo", "version": "1.0.0", "main": "src/index.ts"}"#;

fn run_json_report(dir: &Path, args: &[&str], expected_exit: i32) -> Value {
    let (stdout, _) = run_codeint_text(dir, args, expected_exit);
    serde_json::from_str(&stdout).expect("valid JSON output")
}

fn assert_member_findings(dir: &Path, expected: &[(&str, &str, &str, &str)]) {
    let report = run_json_report(dir, &["check", "--format", "json", "--all"], 0);
    let findings = report["source_sets"]["production"]["unused_members"]["findings"]
        .as_array()
        .expect("unused_members findings array");
    let actual: Vec<(&str, &str, &str, &str)> = findings
        .iter()
        .map(|row| {
            (
                row["path"].as_str().unwrap_or_default(),
                row["owner"].as_str().unwrap_or_default(),
                row["member"].as_str().unwrap_or_default(),
                row["kind"].as_str().unwrap_or_default(),
            )
        })
        .collect();
    assert_eq!(actual, expected);
}

fn check_demo_repo(extra_files: &[(&str, &str)], expected: &[(&str, &str, &str, &str)]) {
    let mut files = vec![("package.json", DEMO_PACKAGE_JSON)];
    files.extend_from_slice(extra_files);
    let repo = init_git_repo(&files);
    assert_member_findings(repo.path(), expected);
}

#[test]
fn reports_unused_enum_and_class_members_in_reachable_files() {
    check_demo_repo(
        &[
            (
                "src/index.ts",
                concat!(
                    "import { Status } from \"./status\";\n",
                    "import { UserService } from \"./service\";\n",
                    "export function run(s: Status) {\n",
                    "  const svc = new UserService();\n",
                    "  return [s === Status.Active, svc.fetch(), svc.count, svc.label];\n",
                    "}\n",
                ),
            ),
            (
                "src/status.ts",
                "export enum Status { Active = \"active\", Legacy = \"legacy\" }\n",
            ),
            (
                "src/service.ts",
                concat!(
                    "export class UserService {\n",
                    "  count = 1;\n",
                    "  unusedProp = 2;\n",
                    "  private secret = 3;\n",
                    "  get label() { return \"ok\"; }\n",
                    "  get unusedGetter() { return \"no\"; }\n",
                    "  set unusedSetter(_v: string) {}\n",
                    "  fetch() { return this.helper(); }\n",
                    "  private helper() { return this.count; }\n",
                    "  unusedMethod() { return 0; }\n",
                    "}\n",
                ),
            ),
        ],
        &[
            ("src/service.ts", "UserService", "secret", "class_property"),
            (
                "src/service.ts",
                "UserService",
                "unusedGetter",
                "class_getter",
            ),
            (
                "src/service.ts",
                "UserService",
                "unusedMethod",
                "class_method",
            ),
            (
                "src/service.ts",
                "UserService",
                "unusedProp",
                "class_property",
            ),
            (
                "src/service.ts",
                "UserService",
                "unusedSetter",
                "class_setter",
            ),
            ("src/status.ts", "Status", "Legacy", "enum_member"),
        ],
    );
}

#[test]
fn skips_decorated_members_and_framework_lifecycle_hooks() {
    let repo = init_git_repo(&[
        (
            "package.json",
            r#"{"name": "demo", "version": "1.0.0", "main": "src/index.ts", "dependencies": {"react": "^18.0.0", "react-dom": "^18.0.0"}}"#,
        ),
        (
            "src/index.ts",
            "import { Widget } from \"./widget\";\nexport const w = new Widget();\n",
        ),
        (
            "src/widget.ts",
            concat!(
                "function Bind(_t: unknown, _k: string) {}\n",
                "export class Widget {\n",
                "  @Bind\n",
                "  decoratedHandler() {}\n",
                "  componentDidMount() {}\n",
                "  render() { return null; }\n",
                "  unusedHelper() {}\n",
                "}\n",
            ),
        ),
    ]);
    assert_member_findings(
        repo.path(),
        &[("src/widget.ts", "Widget", "unusedHelper", "class_method")],
    );
}

#[test]
fn skips_angular_vue_and_nestjs_lifecycle_hooks_when_profile_active() {
    check_demo_repo(
        &[
            (
                "codeint.json",
                r#"{"framework_profiles": ["angular", "vue3", "nestjs"]}"#,
            ),
            (
                "src/index.ts",
                "import { AppComponent, AppService } from \"./app\";\nexport const all = [new AppComponent(), new AppService()];\n",
            ),
            (
                "src/app.ts",
                concat!(
                    "export class AppComponent {\n",
                    "  ngOnInit() {}\n",
                    "  ngOnDestroy() {}\n",
                    "  mounted() {}\n",
                    "  deadMethod() {}\n",
                    "}\n",
                    "export class AppService {\n",
                    "  onModuleInit() {}\n",
                    "  deadServiceMethod() {}\n",
                    "}\n",
                ),
            ),
        ],
        &[
            ("src/app.ts", "AppComponent", "deadMethod", "class_method"),
            (
                "src/app.ts",
                "AppService",
                "deadServiceMethod",
                "class_method",
            ),
        ],
    );
}

#[test]
fn reports_decorated_members_when_ignore_decorators_is_false_and_respects_ignore_and_jsdoc() {
    check_demo_repo(
        &[
            (
                "codeint.json",
                r#"{"unused_members": {"ignore_decorators": false, "ignore": ["src/svc.ts:Svc.ignoredMethod"]}}"#,
            ),
            (
                "src/index.ts",
                "import { Svc } from \"./svc\";\nexport const s = new Svc();\n",
            ),
            (
                "src/svc.ts",
                concat!(
                    "function Route(_t: unknown, _k: string) {}\n",
                    "export class Svc {\n",
                    "  @Route\n",
                    "  decorated() {}\n",
                    "  /** @public */\n",
                    "  publicApi() {}\n",
                    "  ignoredMethod() {}\n",
                    "}\n",
                ),
            ),
        ],
        &[("src/svc.ts", "Svc", "decorated", "class_method")],
    );
}

#[test]
fn follows_barrel_re_exports_for_enum_members_and_emits_sarif_and_markdown() {
    let repo = init_git_repo(&[
        ("package.json", DEMO_PACKAGE_JSON),
        (
            "src/index.ts",
            "import { Color } from \"./barrel\";\nexport const c = Color.Red;\n",
        ),
        ("src/barrel.ts", "export { Color } from \"./colors\";\n"),
        (
            "src/colors.ts",
            "export enum Color { Red = \"red\", Blue = \"blue\" }\n",
        ),
    ]);
    assert_member_findings(
        repo.path(),
        &[("src/colors.ts", "Color", "Blue", "enum_member")],
    );

    let sarif_json = run_json_report(repo.path(), &["check", "--format", "sarif", "--all"], 0);
    let has_rule = sarif_json["runs"][0]["results"]
        .as_array()
        .is_some_and(|list| list.iter().any(|r| r["ruleId"] == "unused_members"));
    assert!(has_rule, "expected unused_members rule in SARIF output");

    let (markdown, _) =
        run_codeint_text(repo.path(), &["check", "--format", "markdown", "--all"], 0);
    assert!(markdown.contains("Unused members"));
}

#[test]
fn respects_used_class_members_config_with_extends_and_implements_scoping() {
    check_demo_repo(
        &[
            (
                "codeint.json",
                r#"{
  "unused_members": {
    "used_class_members": [
      "globalHook",
      { "extends": "BaseHandler", "members": ["handle"] },
      { "implements": "Serializable", "members": ["toWire"] }
    ]
  }
}"#,
            ),
            (
                "src/index.ts",
                concat!(
                    "import { OrderHandler, PlainModel } from \"./handlers\";\n",
                    "export const items = [new OrderHandler(), new PlainModel()];\n",
                ),
            ),
            (
                "src/handlers.ts",
                concat!(
                    "class BaseHandler {}\n",
                    "interface Serializable { toWire(): string }\n",
                    "export class OrderHandler extends BaseHandler implements Serializable {\n",
                    "  globalHook() {}\n",
                    "  handle() {}\n",
                    "  toWire() { return \"\"; }\n",
                    "  extraUnused() {}\n",
                    "}\n",
                    "export class PlainModel {\n",
                    "  globalHook() {}\n",
                    "  handle() {}\n",
                    "  toWire() { return \"\"; }\n",
                    "}\n",
                ),
            ),
        ],
        &[
            (
                "src/handlers.ts",
                "OrderHandler",
                "extraUnused",
                "class_method",
            ),
            ("src/handlers.ts", "PlainModel", "handle", "class_method"),
            ("src/handlers.ts", "PlainModel", "toWire", "class_method"),
        ],
    );
}

#[test]
fn treats_escaping_enum_values_as_reading_all_members() {
    check_demo_repo(
        &[
            (
                "src/index.ts",
                concat!(
                    "import { DynamicEnum, PartialEnum } from \"./enums\";\n",
                    "export const all = Object.values(DynamicEnum);\n",
                    "export const one = PartialEnum.Used;\n",
                ),
            ),
            (
                "src/enums.ts",
                concat!(
                    "export enum DynamicEnum { A = 1, B = 2 }\n",
                    "export enum PartialEnum { Used = 1, Unused = 2 }\n",
                ),
            ),
        ],
        &[("src/enums.ts", "PartialEnum", "Unused", "enum_member")],
    );
}

#[test]
fn unused_members_works_with_budgets_baseline_and_diff() {
    let repo = init_git_repo(&[
        ("package.json", DEMO_PACKAGE_JSON),
        (
            "codeint.json",
            r#"{"budgets": {"production": {"unused_members": 0}}}"#,
        ),
        (
            "src/index.ts",
            "import { Role } from \"./roles\";\nexport const r = Role.Admin;\n",
        ),
        (
            "src/roles.ts",
            "export enum Role { Admin = \"admin\", Guest = \"guest\" }\n",
        ),
    ]);

    let report = run_json_report(repo.path(), &["check", "--format", "json", "--all"], 1);
    assert_eq!(
        report["source_sets"]["production"]["unused_members"]["unused_members"],
        1
    );

    for (fmt, needle) in [
        ("text", "Role.Guest"),
        ("codeclimate", "unused_members"),
        ("toon", "unused_members"),
    ] {
        let (out, _) = run_codeint_text(repo.path(), &["check", "--format", fmt], 1);
        assert!(out.contains(needle), "format {fmt} missing {needle}");
    }

    run_codeint_text(repo.path(), &["baseline", "update"], 0);
    run_codeint_text(repo.path(), &["check", "--format", "json"], 0);

    std::fs::write(
        repo.path().join("src/roles.ts"),
        "export enum Role { Admin = \"admin\", Guest = \"guest\", Legacy = \"legacy\" }\n",
    )
    .expect("update roles.ts");
    let diff_json = run_json_report(repo.path(), &["diff", "HEAD", "--format", "json"], 1);
    let added = diff_json["source_sets"]["production"]["unused_members"]["new"]
        .as_array()
        .expect("new unused_members array");
    assert_eq!(added.len(), 1);
    assert_eq!(added[0]["member"], "Legacy");
}
