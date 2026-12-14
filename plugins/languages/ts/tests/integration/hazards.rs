use std::collections::BTreeSet;

use codeint_lang_ts::{TS_HAZARD_RULES, TypeScriptAndJavaScript, hazard_line_rules};
use codeint_model::{HazardLine, LanguagePlugin, RepoPath};

const EXPECTED_RULES: [&str; 6] = [
    "ssrf-request-url",
    "raw-sql-interpolation",
    "path-traversal-sink",
    "open-redirect",
    "dangerous-html",
    "sensitive-data-in-log",
];

fn hazards_for(path: &str, source: &str) -> Vec<HazardLine> {
    let repo_path = RepoPath::new(path).expect("valid repo path");
    TypeScriptAndJavaScript
        .lower(&repo_path, source, None)
        .unwrap_or_else(|err| panic!("failed to lower {path}: {err}"))
        .hazard_lines
}

fn rule_lines(path: &str, source: &str, rule: &str) -> Vec<u32> {
    hazards_for(path, source)
        .into_iter()
        .filter(|hazard| hazard.rule == rule)
        .map(|hazard| hazard.line)
        .collect()
}

fn check_rule(path: &str, rule: &str, hits: &[(&str, &[u32])], misses: &[&str]) {
    let hit_mismatches: Vec<String> = hits
        .iter()
        .filter_map(|&(source, expected)| {
            let actual = rule_lines(path, source, rule);
            (actual != expected)
                .then(|| format!("expected {expected:?}, got {actual:?} for:\n{source}"))
        })
        .collect();
    let miss_mismatches: Vec<String> = misses
        .iter()
        .filter_map(|&source| {
            let actual = rule_lines(path, source, rule);
            (!actual.is_empty()).then(|| format!("unexpected {actual:?} for:\n{source}"))
        })
        .collect();
    assert!(
        hit_mismatches.is_empty() && miss_mismatches.is_empty(),
        "rule {rule} failures on {path}:\n{}\n{}",
        hit_mismatches.join("\n"),
        miss_mismatches.join("\n"),
    );
}

#[test]
fn plugin_advertises_all_six_unique_hazard_rules() {
    assert!(TypeScriptAndJavaScript.has_hazard_rules());
    let listed = TypeScriptAndJavaScript.hazard_rules();
    let exported: Vec<String> = hazard_line_rules().map(str::to_owned).collect();
    assert_eq!(listed, exported);
    assert_eq!(TS_HAZARD_RULES.len(), EXPECTED_RULES.len());
    let unique: BTreeSet<&str> = TS_HAZARD_RULES.iter().copied().collect();
    assert_eq!(unique.len(), EXPECTED_RULES.len());
    for expected in EXPECTED_RULES {
        assert!(unique.contains(expected), "missing rule {expected}");
    }
}

#[test]
fn ssrf_request_url_hits_and_guards() {
    check_rule(
        "src/handler.ts",
        "ssrf-request-url",
        &[
            (
                "export async function handle(req: any) {\n  return fetch(req.query.url);\n}\n",
                &[2],
            ),
            (
                "export async function handle(req: any) {\n  const target = req.body.endpoint;\n  return fetch(target);\n}\n",
                &[3],
            ),
            (
                "export async function handle(req: any) {\n  const { host } = req.query;\n  return fetch(`https://${host}/api/data`);\n}\n",
                &[3],
            ),
            (
                "export async function handle(req: any) {\n  return axios.get(req.query.url);\n}\n",
                &[2],
            ),
            (
                "export async function handle(req: any) {\n  return axios({ url: req.body.callbackUrl, method: 'POST' });\n}\n",
                &[2],
            ),
            (
                "export function handle(req: any) {\n  return http.request(req.query.target);\n}\n",
                &[2],
            ),
            (
                "export function handle(req: any) {\n  return https.get({ host: req.query.host, path: '/health' });\n}\n",
                &[2],
            ),
            (
                "export async function handle(c: any) {\n  const url = c.req.query('url');\n  return fetch(url);\n}\n",
                &[3],
            ),
        ],
        &[
            "export async function handle() {\n  return fetch('https://api.example.com/users');\n}\n",
            "export async function handle(config: { url: string }) {\n  return fetch(config.url);\n}\n",
            "export async function handle(req: any) {\n  const id = encodeURIComponent(req.params.id);\n  return fetch(`https://api.example.com/users/${id}`);\n}\n",
            "export async function handle(req: any) {\n  return axios.get(`https://api.example.com/items?id=${req.query.id}`);\n}\n",
            "export function handle() {\n  return http.request({ host: 'internal.service', path: '/status' });\n}\n",
        ],
    );
}

#[test]
fn raw_sql_interpolation_hits_and_guards() {
    check_rule(
        "src/repo.ts",
        "raw-sql-interpolation",
        &[
            (
                "export function find(sql: any, col: string) {\n  return sql.raw(`ORDER BY ${col}`);\n}\n",
                &[2],
            ),
            (
                "export function find(db: any, id: string) {\n  return db.query(`SELECT * FROM users WHERE id = ${id}`);\n}\n",
                &[2],
            ),
            (
                "export function find(db: any, name: string) {\n  return db.query('SELECT * FROM users WHERE name = ' + name);\n}\n",
                &[2],
            ),
            (
                "export function find(prisma: any, table: string) {\n  return prisma.$queryRawUnsafe(`SELECT * FROM ${table}`);\n}\n",
                &[2],
            ),
            (
                "export function remove(prisma: any, id: string) {\n  return prisma.$executeRawUnsafe('DELETE FROM users WHERE id = ' + id);\n}\n",
                &[2],
            ),
            (
                "export function find(db: any, id: string) {\n  const stmt = `SELECT id FROM users WHERE id = ${id}`;\n  return db.execute(stmt);\n}\n",
                &[3],
            ),
        ],
        &[
            "export function find(db: any, id: string) {\n  return db.query('SELECT * FROM users WHERE id = $1', [id]);\n}\n",
            "export function find(sql: any, id: string) {\n  return sql`SELECT * FROM users WHERE id = ${id}`;\n}\n",
            "export function find(prisma: any, id: string) {\n  return prisma.$queryRaw`SELECT * FROM users WHERE id = ${id}`;\n}\n",
            "export function lookup(cache: Map<string, string>, id: string) {\n  return cache.get(`user:${id}`);\n}\n",
            "export function match(re: RegExp, input: string) {\n  return re.exec(`prefix_${input}`);\n}\n",
            "export function staticRaw(sql: any) {\n  return sql.raw('SELECT 1');\n}\n",
        ],
    );
}

#[test]
fn path_traversal_sink_hits_and_guards() {
    check_rule(
        "src/files.ts",
        "path-traversal-sink",
        &[
            (
                "import fs from 'node:fs';\nexport function read(req: any) {\n  return fs.readFileSync(req.query.file, 'utf8');\n}\n",
                &[3],
            ),
            (
                "import fs from 'node:fs/promises';\nimport path from 'node:path';\nexport function read(req: any) {\n  const full = path.join('/srv/uploads', req.params.name);\n  return fs.readFile(full, 'utf8');\n}\n",
                &[4, 5],
            ),
            (
                "import { readFile } from 'node:fs/promises';\nexport function read(req: any) {\n  return readFile(req.body.path);\n}\n",
                &[3],
            ),
            (
                "import { join } from 'node:path';\nexport function target(req: any) {\n  return join('/var/data', req.query.rel);\n}\n",
                &[3],
            ),
        ],
        &[
            "import fs from 'node:fs';\nimport path from 'node:path';\nexport function readConfig() {\n  return fs.readFileSync(path.join(__dirname, 'config.json'), 'utf8');\n}\n",
            "import fs from 'node:fs/promises';\nimport path from 'node:path';\nexport function readSafe(req: any) {\n  const base = '/srv/uploads';\n  const full = path.resolve(base, req.params.name);\n  if (!full.startsWith(base)) {\n    throw new Error('forbidden');\n  }\n  return fs.readFile(full, 'utf8');\n}\n",
            "import fs from 'node:fs/promises';\nimport path from 'node:path';\nexport function readBasename(req: any) {\n  const safe = path.basename(req.params.name);\n  return fs.readFile(path.join('/srv/uploads', safe), 'utf8');\n}\n",
            "export function joinLabels(items: string[]) {\n  return items.join(',');\n}\n",
        ],
    );
}

#[test]
fn open_redirect_hits_and_guards() {
    check_rule(
        "src/auth.ts",
        "open-redirect",
        &[
            (
                "export function login(req: any, res: any) {\n  res.redirect(req.query.next);\n}\n",
                &[2],
            ),
            (
                "export function login(req: any, res: any) {\n  res.redirect(302, req.query.returnTo);\n}\n",
                &[2],
            ),
            (
                "export function login(req: any, res: any) {\n  const dest = req.body.redirectUrl;\n  res.setHeader('Location', dest);\n}\n",
                &[3],
            ),
            (
                "export function route(request: any) {\n  const next = request.nextUrl.searchParams.get('next');\n  return NextResponse.redirect(next);\n}\n",
                &[3],
            ),
            (
                "export function nav(req: any) {\n  window.location.href = req.query.to;\n}\n",
                &[2],
            ),
        ],
        &[
            "export function login(_req: any, res: any) {\n  res.redirect('/dashboard');\n}\n",
            "export function login(_req: any, res: any, fallback: string) {\n  res.redirect(fallback);\n}\n",
            "export function profile(req: any, res: any) {\n  res.redirect(`/users/${req.params.id}`);\n}\n",
            "export function login(req: any, res: any) {\n  const next = req.query.next;\n  if (!next.startsWith('/') || next.startsWith('//')) {\n    return res.redirect('/home');\n  }\n  return res.redirect(next);\n}\n",
        ],
    );
}

#[test]
fn dangerous_html_hits_and_guards_across_ts_tsx_vue_and_svelte() {
    check_rule(
        "src/view.ts",
        "dangerous-html",
        &[
            (
                "export function render(el: HTMLElement, html: string) {\n  el.innerHTML = html;\n}\n",
                &[2],
            ),
            (
                "export function append(el: HTMLElement, chunk: string) {\n  el.innerHTML += chunk;\n}\n",
                &[2],
            ),
            (
                "export function replace(el: HTMLElement, body: string) {\n  el.outerHTML = `<div>${body}</div>`;\n}\n",
                &[2],
            ),
        ],
        &[
            "export function clear(el: HTMLElement) {\n  el.innerHTML = '';\n}\n",
            "export function label(el: HTMLElement) {\n  el.innerHTML = '<span>ready</span>';\n}\n",
            "export function safe(el: HTMLElement, html: string) {\n  el.innerHTML = DOMPurify.sanitize(html);\n}\n",
        ],
    );

    check_rule(
        "src/Card.tsx",
        "dangerous-html",
        &[
            (
                "export function Card({ html }: { html: string }) {\n  return <div dangerouslySetInnerHTML={{ __html: html }} />;\n}\n",
                &[2],
            ),
            (
                "export function Card({ payload }: { payload: { __html: string } }) {\n  return <div dangerouslySetInnerHTML={payload} />;\n}\n",
                &[2],
            ),
        ],
        &[
            "export function Card() {\n  return <div dangerouslySetInnerHTML={{ __html: '<b>ok</b>' }} />;\n}\n",
            "export function Card({ html }: { html: string }) {\n  return <div dangerouslySetInnerHTML={{ __html: DOMPurify.sanitize(html) }} />;\n}\n",
        ],
    );

    check_rule(
        "src/Card.vue",
        "dangerous-html",
        &[(
            "<template>\n  <div v-html=\"userBio\"></div>\n</template>\n<script setup lang=\"ts\">\nconst userBio = 'x';\n</script>\n",
            &[2],
        )],
        &[
            "<template>\n  <div v-html=\"'<b>static</b>'\"></div>\n  <div v-html=\"DOMPurify.sanitize(userBio)\"></div>\n  <!-- <div v-html=\"commented\"></div> -->\n</template>\n<script setup lang=\"ts\">\nconst userBio = 'x';\n</script>\n",
        ],
    );

    check_rule(
        "src/Card.svelte",
        "dangerous-html",
        &[(
            "<script lang=\"ts\">\n  export let bio: string;\n</script>\n<div>\n  {@html bio}\n</div>\n",
            &[5],
        )],
        &[
            "<script lang=\"ts\">\n  export let bio: string;\n</script>\n<div>\n  {@html '<b>static</b>'}\n  {@html sanitizeHtml(bio)}\n  <!-- {@html commented} -->\n</div>\n",
        ],
    );
}

#[test]
fn sensitive_data_in_log_hits_guards_and_non_leakage() {
    let sentinel = "s3cr3t_t0k3n_never_leak_98765";
    let with_secret = format!(
        "export function auth(password: string) {{\n  const token = '{sentinel}';\n  logger.info({{ password, token }});\n}}\n"
    );

    check_rule(
        "src/logger.ts",
        "sensitive-data-in-log",
        &[
            (
                "export function login(user: { password: string }) {\n  console.log(user.password);\n}\n",
                &[2],
            ),
            (
                "export function check(req: any) {\n  logger.debug('auth', req.headers.authorization);\n}\n",
                &[2],
            ),
            (
                "export function verify(accessToken: string) {\n  logger.info(`using ${accessToken}`);\n}\n",
                &[2],
            ),
            (
                "export function notify(user: { email: string }) {\n  log.warn({ email: user.email });\n}\n",
                &[2],
            ),
            (&with_secret, &[3]),
        ],
        &[
            "export function login() {\n  logger.warn('Invalid password provided');\n}\n",
            "export function reset(userId: string) {\n  logger.info(`Password reset email sent for ${userId}`);\n}\n",
            "export function status(emailVerified: boolean, tokenCount: number) {\n  logger.info({ emailVerified, tokenCount });\n}\n",
            "export function redacted() {\n  logger.info({ password: '[REDACTED]', token: null });\n}\n",
        ],
    );

    let findings = hazards_for("src/logger.ts", &with_secret);
    assert!(!findings.is_empty());
    let rendered = format!("{findings:?}");
    assert!(!rendered.contains(sentinel));
    assert!(!rendered.contains("password"));
}
