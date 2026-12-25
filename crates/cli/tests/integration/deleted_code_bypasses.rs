use crate::deleted_code_tests::{Scenario, outcome};

const KEPT: &str = "export const first = (value: number) => value + 1;\n";
const KEPT_CASE: &str = "it('first', () => {\n  expect(first(1)).toBe(2);\n});\n";
const PARSE_BODY: &str = "{\n  const amount = Number(text.replace('$', ''));\n  if (Number.isNaN(amount)) throw new Error('bad price');\n  return amount;\n}";

struct Bypass<'a> {
    name: &'a str,
    base: &'a [(&'a str, &'a str)],
    head: &'a [(&'a str, &'a str)],
    removed: &'a [&'a str],
}

fn assert_stays_a_finding(bypasses: &[Bypass<'_>]) {
    for bypass in bypasses {
        let outcome = outcome(
            &Scenario {
                base: bypass.base,
                head: bypass.head,
                removed: bypass.removed,
            },
            1,
        );
        assert!(
            outcome
                .findings
                .iter()
                .any(|finding| finding.starts_with("src/m.test.ts: Removed 1 ")),
            "{}: {:?}",
            bypass.name,
            outcome.findings
        );
        assert!(outcome.excused.is_null(), "{}", bypass.name);
    }
}

struct ModuleChange<'a> {
    name: &'a str,
    base_module: String,
    head_module: String,
    imports: &'a str,
    setup: &'a str,
    case: &'a str,
}

fn assert_module_change_stays_a_finding(changes: &[ModuleChange<'_>]) {
    let kept_test = format!("import {{ first }} from './kept';\n\n{KEPT_CASE}");
    for change in changes {
        let base_test = format!(
            "{}\nimport {{ first }} from './kept';\n{}\n{KEPT_CASE}\n{}",
            change.imports, change.setup, change.case
        );
        assert_stays_a_finding(&[Bypass {
            name: change.name,
            base: &[
                ("src/kept.ts", KEPT),
                (
                    "src/cart.ts",
                    "export class Cart {\n  items = ['a'];\n  size() {\n    return this.items.length;\n  }\n}\n",
                ),
                ("src/m.ts", &change.base_module),
                ("src/m.test.ts", &base_test),
            ],
            head: &[
                ("src/m.ts", &change.head_module),
                ("src/m.test.ts", &kept_test),
            ],
            removed: &[],
        }]);
    }
}

const PRICE_CASE: &str = "it('price', () => {\n  expect(price('$5')).toBe(5);\n});\n";

#[test]
fn keeps_the_finding_when_the_same_body_stays_in_the_file_under_another_name() {
    let total = "export const total = (texts: string[]) => texts.map(";
    let renamed = |name, base_module, head_module| ModuleChange {
        name,
        base_module,
        head_module,
        imports: "import { price } from './m';",
        setup: "",
        case: PRICE_CASE,
    };
    assert_module_change_stays_a_finding(&[
        renamed(
            "made private under a new name",
            format!("export const price = (text: string) => {PARSE_BODY};\n{total}price);\n"),
            format!("const toAmount = (text: string) => {PARSE_BODY};\n{total}toAmount);\n"),
        ),
        renamed(
            "moved into a method of a class in the file",
            format!(
                "export function price(text: string) {PARSE_BODY}\nexport class Money {{\n  one() {{\n    return 1;\n  }}\n}}\n"
            ),
            format!(
                "export class Money {{\n  one() {{\n    return 1;\n  }}\n  parse(text: string) {PARSE_BODY}\n}}\n"
            ),
        ),
        renamed(
            "same body already in the file under another name",
            format!(
                "export const price = (text: string) => {PARSE_BODY};\nexport const cost = (text: string) => {PARSE_BODY};\n"
            ),
            format!("export const cost = (text: string) => {PARSE_BODY};\n"),
        ),
    ]);
}

#[test]
fn keeps_the_finding_when_the_deleted_export_delegated_to_code_that_stays() {
    let parse = format!("export const parsePrice = (text: string) => {PARSE_BODY};\n");
    let wrapper = |name, declaration: &str| ModuleChange {
        name,
        base_module: format!("import {{ Cart }} from './cart';\n{parse}{declaration}\n"),
        head_module: parse.clone(),
        imports: "import { price } from './m';",
        setup: "",
        case: PRICE_CASE,
    };
    assert_module_change_stays_a_finding(&[
        wrapper(
            "arrow wrapper",
            "export const price = (text: string) => parsePrice(text);",
        ),
        wrapper("bind", "export const price = parsePrice.bind(null);"),
        wrapper("sequence", "export const price = (0, parsePrice);"),
        wrapper("nullish", "export const price = parsePrice ?? null;"),
        wrapper(
            "nested member",
            "const lib = { text: { parsePrice } };\nexport const price = lib.text.parsePrice;",
        ),
        wrapper(
            "factory of a kept class",
            "export const price = (text: string) => new Cart().size() + text.length;",
        ),
        wrapper(
            "subclass of a kept class",
            "class Basket extends Cart {}\nexport const price = (text: string) => new Basket().size() + text.length;",
        ),
    ]);
}

#[test]
fn keeps_the_finding_when_the_case_reached_kept_code_without_a_named_import() {
    let reached = |name, imports, setup, case| ModuleChange {
        name,
        base_module: "export const CHECKOUT = '/old-checkout';\n".to_owned(),
        head_module: "export {};\n".to_owned(),
        imports,
        setup,
        case,
    };
    let checkout = "import { CHECKOUT } from './m';";
    let plain = "it('checkout', () => {\n  expect(CHECKOUT).toBe('/pay');\n});\n";
    assert_module_change_stays_a_finding(&[
        reached(
            "browser page from the test runner",
            "import { CHECKOUT } from './m';\nimport { test } from '@playwright/test';",
            "",
            "test('checkout', async ({ page }) => {\n  await page.goto(CHECKOUT);\n  expect(page.url()).toContain(CHECKOUT);\n});\n",
        ),
        reached(
            "network",
            checkout,
            "",
            "it('checkout', async () => {\n  const response = await fetch(CHECKOUT);\n  expect(response.status).toBe(200);\n});\n",
        ),
        reached(
            "side-effect import",
            "import './cart';\nimport { CHECKOUT } from './m';",
            "",
            plain,
        ),
        reached(
            "file-level setup",
            "import { Cart } from './cart';\nimport { CHECKOUT } from './m';",
            "const cart = new Cart();\n",
            plain,
        ),
        reached(
            "code built from text",
            checkout,
            "",
            "it('checkout', () => {\n  const run = (() => 1).constructor('return app()');\n  expect(run(CHECKOUT)).toBe('ok');\n});\n",
        ),
        reached(
            "code built from text through a destructured constructor",
            checkout,
            "",
            "it('checkout', () => {\n  const { constructor: Build } = () => 1;\n  expect(Build('return app()')()).toBe('ok');\n});\n",
        ),
        reached(
            "child process",
            "import { execSync } from 'node:child_process';\nimport { CHECKOUT } from './m';",
            "",
            "it('checkout', () => {\n  expect(String(execSync(`node cli.js ${CHECKOUT}`))).toBe('ok');\n});\n",
        ),
    ]);
}

#[test]
fn keeps_the_finding_when_a_type_shares_the_name_of_a_kept_value() {
    let parse = format!("export const parsePrice = (text: string) => {PARSE_BODY};\n");
    let status = "= {\n  Open: 'open',\n  Closed: 'closed',\n} as const;\n";
    assert_module_change_stays_a_finding(&[
        ModuleChange {
            name: "alias beside a type",
            base_module: format!(
                "{parse}export const price = parsePrice;\nexport type price = (text: string) => number;\n"
            ),
            head_module: parse.clone(),
            imports: "import { price } from './m';",
            setup: "",
            case: PRICE_CASE,
        },
        ModuleChange {
            name: "object beside a type",
            base_module: format!(
                "export const Status {status}export type Status = (typeof Status)[keyof typeof Status];\n"
            ),
            head_module: format!(
                "export const State {status}export type State = (typeof State)[keyof typeof State];\n"
            ),
            imports: "import { Status } from './m';",
            setup: "",
            case: "it('status', () => {\n  expect(Status.Open).toBe('open');\n});\n",
        },
    ]);
}

#[test]
fn keeps_the_finding_when_a_declaration_in_the_case_calls_kept_code() {
    let test = |assertion: &str| {
        format!(
            "import {{ legacyFormat, processItem }} from './m';\n\nit('formats', () => {{\n  const spy = vi.fn();\n  const result = processItem(spy);\n  expect(result).toBe(1);\n{assertion}}});\n"
        )
    };
    let process = "export const processItem = (done: (text: string) => void) => {\n  done('<a>');\n  return 1;\n};\n";
    assert_stays_a_finding(&[Bypass {
        name: "kept call in a declaration",
        base: &[
            (
                "src/m.ts",
                &format!("{process}export const legacyFormat = (text: string) => `<${{text}}>`;\n"),
            ),
            (
                "src/m.test.ts",
                &test("  expect(spy).toHaveBeenCalledWith(legacyFormat('a'));\n"),
            ),
        ],
        head: &[("src/m.ts", process), ("src/m.test.ts", &test(""))],
        removed: &[],
    }]);
}

#[test]
fn keeps_the_finding_when_export_tracing_cannot_finish() {
    let one_case = |import: &str, call: &str| {
        format!("{import}\n\nit('second', () => {{\n  expect({call}).toBe(5);\n}});\n")
    };
    let common = one_case("import legacy from './legacy.cjs';", "legacy('$5')");
    let joined = one_case("import { join } from './paths';", "join('a', 'b')");
    let barrel = one_case("import { second } from './index';", "second('$5')");
    let own = format!("export const second = (text: string) => {PARSE_BODY};\n");
    assert_stays_a_finding(&[
        Bypass {
            name: "CommonJS file moved to an ES module",
            base: &[
                (
                    "src/legacy.cjs",
                    &format!("module.exports = function (text) {PARSE_BODY};\n"),
                ),
                ("src/m.test.ts", &common),
            ],
            head: &[(
                "src/utils.ts",
                &format!("export function toAmount(text: string) {PARSE_BODY}\n"),
            )],
            removed: &["src/legacy.cjs", "src/m.test.ts"],
        },
        Bypass {
            name: "renamed export of a package",
            base: &[
                ("src/paths.ts", "export { join } from 'node:path';\n"),
                ("src/m.test.ts", &joined),
            ],
            head: &[(
                "src/paths.ts",
                "export { join as joinPaths } from 'node:path';\n",
            )],
            removed: &["src/m.test.ts"],
        },
        Bypass {
            name: "star export still provides the name",
            base: &[
                ("src/a.ts", &own),
                (
                    "src/b.ts",
                    "export const second = (text: string) => text.length * 2 + 1;\n",
                ),
                (
                    "src/index.ts",
                    "export * from './a';\nexport { second } from './b';\n",
                ),
                ("src/m.test.ts", &barrel),
            ],
            head: &[("src/index.ts", "export * from './a';\n")],
            removed: &["src/b.ts", "src/m.test.ts"],
        },
    ]);
}

#[test]
fn keeps_the_finding_when_a_repository_module_looks_like_a_node_module() {
    assert_module_change_stays_a_finding(&[ModuleChange {
        name: "module path that starts like a Node module",
        base_module: "export const LABEL = 'old-label';\n".to_owned(),
        head_module: "export {};\n".to_owned(),
        imports: "import { today } from 'util/date';\nimport { LABEL } from './m';",
        setup: "",
        case: "it('label', () => {\n  expect(today(LABEL)).toBe('2020');\n});\n",
    }]);
}

#[test]
fn keeps_the_finding_when_a_changed_script_cannot_be_parsed() {
    let price = format!("export const price = (text: string) => {PARSE_BODY};\n");
    let test = format!("import {{ price }} from './price';\n\n{PRICE_CASE}");
    assert_stays_a_finding(&[Bypass {
        name: "moved export beside a syntax error",
        base: &[
            ("src/price.ts", &price),
            ("src/broken.js", "export const fine = 1;\n"),
            ("src/m.test.ts", &test),
        ],
        head: &[
            ("src/money.ts", &price.replace("price =", "amount =")),
            ("src/broken.js", "export const = ;\n"),
        ],
        removed: &["src/price.ts", "src/m.test.ts"],
    }]);
}
