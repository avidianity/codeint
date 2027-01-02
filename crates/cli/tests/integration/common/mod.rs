use std::io::Write;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::OnceLock;

use serde_json::{Value, json};
use tempfile::TempDir;

static FOLDER_IMPORT_WASM: OnceLock<PathBuf> = OnceLock::new();
static NO_IMPORTS_WASM: OnceLock<PathBuf> = OnceLock::new();

struct SharedCodeintBinary {
    _folder: TempDir,
    path: PathBuf,
}

static SHARED_CODEINT_BINARY: OnceLock<Option<SharedCodeintBinary>> = OnceLock::new();

fn shared_temp_codeint_binary() -> Option<&'static Path> {
    SHARED_CODEINT_BINARY
        .get_or_init(|| {
            let folder = TempDir::new().ok()?;
            let file_name = Path::new(env!("CARGO_BIN_EXE_codeint")).file_name()?;
            let path = folder.path().join(file_name);
            std::fs::copy(env!("CARGO_BIN_EXE_codeint"), &path).ok()?;
            Some(SharedCodeintBinary {
                _folder: folder,
                path,
            })
        })
        .as_ref()
        .map(|shared| shared.path.as_path())
}

pub(crate) fn place_codeint_executable(destination: &Path) {
    if !try_hard_link_codeint(destination) {
        std::fs::copy(codeint_binary(), destination).expect("copy codeint binary");
    }
}

fn try_hard_link_codeint(destination: &Path) -> bool {
    let _ = std::fs::remove_file(destination);
    if std::fs::hard_link(env!("CARGO_BIN_EXE_codeint"), destination).is_ok() {
        return true;
    }
    shared_temp_codeint_binary()
        .is_some_and(|shared| std::fs::hard_link(shared, destination).is_ok())
}

#[cfg(unix)]
fn write_codeint_launcher(destination: &Path, cache: &Path) {
    use std::os::unix::fs::PermissionsExt;

    let quote = |path: &Path| path.display().to_string().replace('\'', "'\\''");
    let mut settings = Command::new(codeint_binary());
    git::isolate_git_environment(&mut settings, &fixture_home());
    let mut exports = String::new();
    for (name, value) in settings.get_envs() {
        let name = name.to_str().expect("Git variable names are ASCII");
        match value {
            Some(value) => {
                exports.push_str(&format!("export {name}='{}'\n", quote(Path::new(value))))
            }
            None => exports.push_str(&format!("unset {name}\n")),
        }
    }
    let script = format!(
        "#!/bin/sh\n{exports}if [ -z \"${{CODEINT_CACHE_DIR:-}}\" ]; then CODEINT_CACHE_DIR='{cache}'; fi\nexport CODEINT_CACHE_DIR\nunset CODEINT_NO_PLUGIN_COMPILE_CACHE\nexec '{binary}' \"$@\"\n",
        cache = quote(cache),
        binary = quote(codeint_binary()),
    );
    std::fs::write(destination, script).expect("write codeint launcher");
    std::fs::set_permissions(destination, std::fs::Permissions::from_mode(0o755))
        .expect("make codeint launcher executable");
}

#[cfg(unix)]
pub(crate) fn isolated_codeint_launcher() -> (TempDir, PathBuf) {
    isolated_codeint_launcher_with_cache(&test_cache_folder())
}

#[cfg(unix)]
pub(crate) fn isolated_codeint_launcher_with_cache(cache: &Path) -> (TempDir, PathBuf) {
    let folder = TempDir::new().expect("launcher folder");
    let launcher = folder.path().join("codeint");
    write_codeint_launcher(&launcher, cache);
    (folder, launcher)
}

pub(crate) fn stage_codeint_for_packaging(destination: &Path) {
    #[cfg(unix)]
    {
        write_codeint_launcher(destination, &test_cache_folder());
    }
    #[cfg(not(unix))]
    {
        place_codeint_executable(destination);
    }
}

pub(crate) fn folder_import_plugin_wasm() -> &'static Path {
    FOLDER_IMPORT_WASM.get_or_init(|| {
        crate::wasm_fixtures::wasm_fixture_path("folder_import_language_plugin.wasm")
    })
}

pub(crate) fn no_imports_language_plugin_wasm() -> &'static Path {
    NO_IMPORTS_WASM
        .get_or_init(|| crate::wasm_fixtures::wasm_fixture_path("no_imports_language_plugin.wasm"))
}

pub(crate) fn eroded_ts(name: &str, branches: usize) -> String {
    let arms: String = (1..=branches)
        .map(|i| format!("  if (x === {i}) return {i};\n"))
        .collect();
    format!("export function {name}(x: number): number {{\n{arms}  return 0;\n}}\n")
}

mod git;

pub(crate) use git::{
    REPOSITORY_ENVIRONMENT, commit_all, fixture_git, init_git_repo,
    init_git_repo_with_working_tree, init_main, run_git, write_repo_file,
};

pub(crate) fn write_repo_files(root: &Path, files: &[(&str, &str)]) {
    let mut created = std::collections::HashSet::new();
    for (relative, content) in files {
        let full = root.join(relative);
        let parent = full.parent().expect("parent folder");
        if created.insert(parent.to_path_buf()) {
            std::fs::create_dir_all(parent).expect("create parent");
        }
        std::fs::write(&full, content).expect("write file");
    }
}

pub(crate) fn uncommitted_git_repo(files: &[(&str, &str)]) -> TempDir {
    let dir = tempfile::tempdir().expect("create fixture directory");
    init_main(dir.path());
    write_repo_files(dir.path(), files);
    dir
}

fn codeint_binary() -> &'static Path {
    Path::new(env!("CARGO_BIN_EXE_codeint"))
}

fn fixture_home() -> PathBuf {
    Path::new(env!("CARGO_TARGET_TMPDIR")).join("fixture-home")
}

pub(crate) fn test_cache_folder() -> PathBuf {
    Path::new(env!("CARGO_TARGET_TMPDIR")).join("codeint-cache")
}

pub(crate) fn isolate_codeint_cache(command: &mut Command) -> &mut Command {
    git::isolate_git_environment(command, &fixture_home());
    command
        .env("CODEINT_CACHE_DIR", test_cache_folder())
        .env_remove("CODEINT_NO_PLUGIN_COMPILE_CACHE")
}

pub(crate) fn codeint_command() -> Command {
    let mut command = Command::new(codeint_binary());
    isolate_codeint_cache(&mut command);
    command
}

pub(crate) fn send_mcp_requests(dir: &Path, requests: &[Value]) -> Vec<Value> {
    let mut child = crate::common::codeint_command()
        .arg("mcp")
        .current_dir(dir)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .unwrap();
    {
        let mut stdin = child.stdin.take().unwrap();
        for req in requests {
            writeln!(stdin, "{req}").unwrap();
        }
    }
    let output = child.wait_with_output().unwrap();
    assert!(
        output.status.success(),
        "codeint mcp failed: {}",
        String::from_utf8_lossy(&output.stderr)
    );
    String::from_utf8(output.stdout)
        .unwrap()
        .lines()
        .filter(|l| !l.trim().is_empty())
        .map(|l| serde_json::from_str(l).unwrap())
        .collect()
}

pub(crate) fn mcp_payload(response: &Value) -> Value {
    assert_eq!(response["result"]["isError"], false);
    let text = response["result"]["content"][0]["text"].as_str().unwrap();
    toon_format::decode_default(text)
        .unwrap_or_else(|err| panic!("expected valid TOON MCP payload: {err}\n{text}"))
}

pub(crate) fn mcp_tool_call(id: u64, name: &str, arguments: Value) -> Value {
    json!({
        "jsonrpc": "2.0",
        "id": id,
        "method": "tools/call",
        "params": { "name": name, "arguments": arguments }
    })
}

pub(crate) fn run_codeint_output(dir: &Path, args: &[&str]) -> std::process::Output {
    run_codeint_output_with_cache(dir, args, None)
}

pub(crate) fn run_codeint_output_with_cache(
    dir: &Path,
    args: &[&str],
    cache: Option<&Path>,
) -> std::process::Output {
    let mut command = codeint_command();
    command.args(args).current_dir(dir);
    if let Some(cache) = cache {
        command.env("CODEINT_CACHE_DIR", cache);
    }
    command.output().expect("run codeint")
}

pub(crate) fn run_codeint_text(dir: &Path, args: &[&str], expected_code: i32) -> (String, String) {
    let output = run_codeint_output(dir, args);
    let stdout = String::from_utf8(output.stdout).expect("utf8 stdout");
    let stderr = String::from_utf8(output.stderr).expect("utf8 stderr");
    assert_eq!(
        output.status.code(),
        Some(expected_code),
        "codeint {args:?} exited {:?}\nstdout: {stdout}\nstderr: {stderr}",
        output.status.code()
    );
    (stdout, stderr)
}

pub(crate) fn run_check_json(dir: &Path) -> Value {
    let (stdout, _) = run_codeint_text(dir, &["check", "--format", "json"], 0);
    serde_json::from_str(&stdout).expect("valid json")
}

pub(crate) fn run_codeint_stdout(dir: &Path, args: &[&str], expected_code: i32) -> String {
    run_codeint_text(dir, args, expected_code).0
}

pub(crate) fn run_codeint_json(dir: &Path, args: &[&str], expected_code: i32) -> Value {
    let mut full = args.to_vec();
    full.extend(["--format", "json"]);
    serde_json::from_str(&run_codeint_stdout(dir, &full, expected_code)).expect("valid JSON output")
}

pub(crate) fn init_git_repo_with(base: &[(&str, &str)], extra: &[(&str, &str)]) -> TempDir {
    let mut files = base.to_vec();
    files.extend_from_slice(extra);
    init_git_repo(&files)
}

pub(crate) fn check_json_with_config(dir: &Path, config_json: &str) -> Value {
    std::fs::write(dir.join("codeint.json"), config_json).expect("write codeint.json");
    run_check_json(dir)
}

pub(crate) fn assert_import_metrics_absent(report: &Value) {
    assert!(
        report["import_metrics_note"]
            .as_str()
            .unwrap_or_default()
            .contains("no imports"),
        "report: {report}"
    );
    assert!(report.get("dependencies").is_none(), "report: {report}");
    let production = &report["source_sets"]["production"];
    for absent in ["import_cycles", "orphan_files", "boundaries"] {
        assert!(
            production.get(absent).is_none(),
            "{absent} present: {report}"
        );
    }
}

pub(crate) fn finding_names(findings: &Value) -> Vec<&str> {
    findings
        .as_array()
        .expect("findings array")
        .iter()
        .filter_map(|finding| finding["name"].as_str())
        .collect()
}

pub(crate) fn finding_lines(findings: &Value) -> Vec<u64> {
    findings
        .as_array()
        .expect("findings array")
        .iter()
        .map(|finding| finding["line"].as_u64().expect("finding line"))
        .collect()
}

pub(crate) fn findings_line_rules(findings: &Value, target_path: &str) -> Vec<(u64, String)> {
    let mut hits = Vec::new();
    for item in findings.as_array().expect("findings array") {
        if item["path"].as_str() == Some(target_path) {
            hits.push((
                item["line"].as_u64().expect("line"),
                item["rule"].as_str().expect("rule").to_owned(),
            ));
        }
    }
    hits
}

pub(crate) fn assert_finding_field_present(findings: &Value, field: &str, expected: &str) {
    let items = findings.as_array().expect("findings array");
    assert!(
        items.iter().any(|item| item[field] == expected),
        "missing {field}={expected} in {items:?}"
    );
}

pub(crate) fn assert_source_set_file_counts(report: &Value, expected: &[(&str, u64)]) {
    for &(source_set, count) in expected {
        assert_eq!(
            report["source_sets"][source_set]["files"], count,
            "unexpected {source_set} file count in {report}"
        );
    }
}

pub(crate) fn assert_cognitive_and_erosion(
    production: &Value,
    target_path: &str,
    cognitive_names: &[&str],
    eroded_name: &str,
) {
    let cognitive = production["cognitive_complexity"]["findings"]
        .as_array()
        .expect("cognitive_complexity findings");
    for &fn_name in cognitive_names {
        assert!(
            cognitive
                .iter()
                .any(|item| item["path"] == target_path && item["name"] == fn_name),
            "missing {fn_name} in cognitive findings for {target_path}: {cognitive:?}"
        );
    }
    assert!(
        finding_names(&production["erosion"]["findings"]).contains(&eroded_name),
        "expected {eroded_name} in erosion findings"
    );
}

pub(crate) fn assert_package_scope_file_count(dir: &Path, package: &str, expected_files: u64) {
    let scoped = run_codeint_json(dir, &["check", "--package", package], 0);
    assert_eq!(
        scoped["source_sets"]["production"]["files"], expected_files,
        "scoped package {package}: {scoped}"
    );
}

pub(crate) fn assert_disabled_hazard_rules(
    dir: &Path,
    disabled: &[&str],
    target_path: &str,
    expected_present: &[&str],
) {
    let report = check_json_with_config(
        dir,
        &json!({ "hazards": { "disabled_rules": disabled } }).to_string(),
    );
    let remaining: std::collections::BTreeSet<String> = findings_line_rules(
        &report["source_sets"]["production"]["hazards"]["findings"],
        target_path,
    )
    .into_iter()
    .map(|(_, rule)| rule)
    .collect();
    for &rule in disabled {
        assert!(
            !remaining.contains(rule),
            "disabled rule {rule} still present in {remaining:?}"
        );
    }
    for &rule in expected_present {
        assert!(
            remaining.contains(rule),
            "expected rule {rule} missing from {remaining:?}"
        );
    }
}

pub(crate) fn assert_language_filter_file_count(
    dir: &Path,
    plugin: &str,
    include: &[&str],
    exclude: &[&str],
    expected_files: u64,
) {
    let config = json!({
        "languages": [{
            "plugin": plugin,
            "include": include,
            "exclude": exclude
        }]
    });
    let report = check_json_with_config(dir, &config.to_string());
    assert_eq!(
        report["source_sets"]["production"]["files"], expected_files,
        "filtered report: {report}"
    );
}

pub(crate) fn assert_line_rules_present(
    findings: &Value,
    target_path: &str,
    expected: &[(u64, &str)],
) {
    let hits = findings_line_rules(findings, target_path);
    for &(line, rule) in expected {
        assert!(
            hits.iter()
                .any(|(hit_line, hit_rule)| *hit_line == line && hit_rule == rule),
            "missing ({line}, {rule}) for {target_path} in {hits:?}"
        );
    }
}

pub(crate) fn assert_formats_hide_secret(dir: &Path, secret: &str) {
    for format in ["json", "toon", "markdown", "sarif"] {
        let rendered = run_codeint_stdout(dir, &["check", "--format", format], 0);
        assert!(!rendered.contains(secret), "{format} report leaked secret");
    }
}

pub(crate) fn assert_package_file_counts(report: &Value, expected: &[(&str, u64)]) {
    let packages = report["source_sets"]["production"]["packages"]
        .as_array()
        .expect("packages array");
    for &(pkg_path, count) in expected {
        assert!(
            packages
                .iter()
                .any(|entry| entry["path"] == pkg_path && entry["files"] == count),
            "missing package {pkg_path} ({count}) in {packages:?}"
        );
    }
}

pub(crate) fn assert_schema_language(
    dir: &Path,
    name: &str,
    extensions: &[&str],
    sample_hazard: &str,
    expected_hazard_count: Option<usize>,
) {
    let schema = run_codeint_json(dir, &["schema"], 0);
    let entry = schema["languages"]
        .as_array()
        .expect("schema languages")
        .iter()
        .find(|entry| entry["name"] == name)
        .unwrap_or_else(|| panic!("missing {name} in schema"));
    assert_eq!(entry["extensions"], json!(extensions));
    let rules = entry["hazard_rules"]
        .as_array()
        .expect("language hazard_rules");
    if let Some(count) = expected_hazard_count {
        assert_eq!(rules.len(), count);
    }
    assert!(
        rules
            .iter()
            .any(|rule| rule.as_str() == Some(sample_hazard)),
        "missing {sample_hazard} in {name} hazard_rules: {rules:?}"
    );
}

pub(crate) fn assert_init_and_resolved_config(dir: &Path, plugin_name: &str) {
    run_codeint_stdout(dir, &["init"], 0);
    let config_path = dir.join("codeint.jsonc");
    let config_text = std::fs::read_to_string(&config_path).expect("read starter config");
    assert!(
        config_text.contains(&format!("\"plugin\": \"{plugin_name}\"")),
        "expected {plugin_name} in codeint.jsonc: {config_text}"
    );
    assert!(
        run_codeint_stdout(dir, &["config", "--resolved"], 0).contains(plugin_name),
        "expected {plugin_name} in resolved configuration"
    );
    run_check_json(dir);
    std::fs::remove_file(&config_path).expect("remove starter config");
}

pub(crate) fn assert_explain_language_rule(
    dir: &Path,
    topic: &str,
    expected_kind: &str,
    language: &str,
) {
    let payload = run_codeint_json(dir, &["explain", topic], 0);
    assert_eq!(payload["kind"], expected_kind, "explain {topic}: {payload}");
    let langs = payload["languages"].as_array().expect("languages array");
    assert!(
        langs.iter().any(|lang| lang == language),
        "expected {language} in explain {topic}: {payload}"
    );
}

pub(crate) fn assert_diff_adds_hazard(
    dir: &Path,
    file_path: &str,
    content: &str,
    expected_rule: &str,
) {
    write_repo_files(dir, &[(file_path, content)]);
    let diff = run_codeint_json(dir, &["diff", "HEAD"], 1);
    let added = diff["source_sets"]["production"]["hazards"]["new"]
        .as_array()
        .expect("diff new hazards");
    assert!(
        added
            .iter()
            .any(|item| item["path"] == file_path && item["rule"] == expected_rule),
        "expected new hazard ({file_path}, {expected_rule}) in diff: {diff}"
    );
}

pub(crate) fn assert_unlisted_binary_reported(report: &Value, binary: &str, script_path: &str) {
    let unlisted = report["dependencies"]["unlisted_binaries"]["findings"]
        .as_array()
        .expect("unlisted_binaries findings");
    assert!(
        unlisted.iter().any(|finding| {
            finding["binary"] == binary
                && finding["scripts"]
                    .as_array()
                    .is_some_and(|scripts| scripts.iter().any(|script| script == script_path))
        }),
        "expected {binary} unlisted binary from {script_path}: {unlisted:?}"
    );
}

pub(crate) fn assert_doctor_counts_language_files(dir: &Path, needle: &str) {
    let summary = doctor_languages_summary(dir);
    assert!(summary.contains(needle), "doctor languages: {summary}");
}

fn doctor_languages_summary(dir: &Path) -> String {
    let doctor: Value =
        serde_json::from_str(&run_codeint_stdout(dir, &["doctor", "--format", "json"], 0))
            .expect("valid doctor json");
    assert_eq!(doctor["summary"]["errors"], 0, "doctor: {doctor}");
    doctor["checks"]
        .as_array()
        .expect("doctor checks")
        .iter()
        .find(|check| check["id"] == "languages")
        .expect("languages check")["summary"]
        .as_str()
        .unwrap_or_default()
        .to_owned()
}

#[cfg(unix)]
pub(crate) fn host_target() -> &'static str {
    match (std::env::consts::OS, std::env::consts::ARCH) {
        ("macos", "aarch64") => "aarch64-apple-darwin",
        ("macos", "x86_64") => "x86_64-apple-darwin",
        ("linux", "x86_64") => "x86_64-unknown-linux-musl",
        ("linux", "aarch64") => "aarch64-unknown-linux-musl",
        (os, arch) => panic!("unsupported test host {os}/{arch}"),
    }
}

#[cfg(unix)]
pub(crate) fn sha256_of(path: &Path) -> String {
    let output = Command::new("sh")
        .args([
            "-c",
            r#"if command -v sha256sum >/dev/null 2>&1; then sha256sum "$1"; else shasum -a 256 "$1"; fi | awk '{ print tolower($1) }'"#,
            "_",
        ])
        .arg(path)
        .output()
        .expect("compute sha256");
    assert!(
        output.status.success(),
        "sha256 command failed: {}",
        String::from_utf8_lossy(&output.stderr)
    );
    String::from_utf8_lossy(&output.stdout).trim().to_owned()
}

pub(crate) fn git_head_sha(root: &Path) -> String {
    let output = fixture_git(root)
        .args(["rev-parse", "HEAD"])
        .output()
        .expect("git rev-parse HEAD");
    assert!(output.status.success(), "git rev-parse HEAD failed");
    String::from_utf8(output.stdout)
        .expect("utf8 sha")
        .trim()
        .to_owned()
}

#[derive(Debug, Clone)]
pub(crate) struct RecordedHttpRequest {
    pub(crate) method: String,
    pub(crate) path: String,
    pub(crate) authorization: Option<String>,
    pub(crate) body: Value,
}

pub(crate) struct MockGitHubServer {
    addr: std::net::SocketAddr,
    stop: std::sync::Arc<std::sync::atomic::AtomicBool>,
    recorded: std::sync::Arc<std::sync::Mutex<Vec<RecordedHttpRequest>>>,
    handle: Option<std::thread::JoinHandle<()>>,
}

impl MockGitHubServer {
    pub(crate) fn spawn(responses: Vec<(u16, Value)>) -> MockGitHubServer {
        use std::net::TcpListener;
        use std::sync::atomic::AtomicBool;
        use std::sync::{Arc, Mutex};
        use std::thread;

        let listener = TcpListener::bind("127.0.0.1:0").expect("bind loopback");
        let addr = listener.local_addr().expect("local addr");
        let stop = Arc::new(AtomicBool::new(false));
        let stop_clone = Arc::clone(&stop);
        let recorded = Arc::new(Mutex::new(Vec::new()));
        let recorded_clone = Arc::clone(&recorded);
        let handle = thread::spawn(move || {
            serve_mock_responses(listener, responses, &stop_clone, &recorded_clone);
        });
        MockGitHubServer {
            addr,
            stop,
            recorded,
            handle: Some(handle),
        }
    }

    pub(crate) fn url(&self) -> String {
        format!("http://{}", self.addr)
    }

    pub(crate) fn finish(mut self) -> Vec<RecordedHttpRequest> {
        self.shutdown();
        self.recorded.lock().expect("lock recorded").clone()
    }

    fn shutdown(&mut self) {
        self.stop.store(true, std::sync::atomic::Ordering::SeqCst);
        let _ = std::net::TcpStream::connect(self.addr);
        if let Some(handle) = self.handle.take() {
            let _ = handle.join();
        }
    }
}

pub(crate) fn run_comment_script(
    server: &MockGitHubServer,
    report: &Path,
    diff_exit_code: &str,
) -> std::process::Output {
    let script = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../scripts/action-comment.mjs");
    Command::new("node")
        .arg(script)
        .env("GITHUB_TOKEN", "comment-test")
        .env("GITHUB_REPOSITORY", "acme/demo")
        .env("GITHUB_API_URL", server.url())
        .env("PR_NUMBER", "763")
        .env("REPORT_FILE", report)
        .env("DIFF_EXIT_CODE", diff_exit_code)
        .output()
        .expect("run the sticky comment step")
}

fn serve_mock_responses(
    listener: std::net::TcpListener,
    responses: Vec<(u16, Value)>,
    stop: &std::sync::atomic::AtomicBool,
    recorded: &std::sync::Mutex<Vec<RecordedHttpRequest>>,
) {
    for (status, body) in responses {
        let Ok((mut stream, _)) = listener.accept() else {
            break;
        };
        if stop.load(std::sync::atomic::Ordering::SeqCst) {
            break;
        }
        let req = read_mock_http_request(&mut stream);
        recorded.lock().expect("lock recorded").push(req);
        write_mock_http_response(&mut stream, status, &body);
    }
}

fn read_mock_http_request(stream: &mut std::net::TcpStream) -> RecordedHttpRequest {
    use std::io::{BufRead, BufReader, Read};

    let mut reader = BufReader::new(stream);
    let mut request_line = String::new();
    reader.read_line(&mut request_line).expect("request line");
    let mut parts = request_line.split_whitespace();
    let method = parts.next().unwrap_or_default().to_owned();
    let path = parts.next().unwrap_or_default().to_owned();
    let (content_length, authorization) = read_mock_http_headers(&mut reader);
    let mut body_bytes = vec![0u8; content_length];
    reader.read_exact(&mut body_bytes).expect("body bytes");
    let body = serde_json::from_slice(&body_bytes).unwrap_or(Value::Null);
    RecordedHttpRequest {
        method,
        path,
        authorization,
        body,
    }
}

fn read_mock_http_headers(
    reader: &mut std::io::BufReader<&mut std::net::TcpStream>,
) -> (usize, Option<String>) {
    use std::io::BufRead;

    let mut content_length = 0usize;
    let mut authorization = None;
    loop {
        let mut line = String::new();
        reader.read_line(&mut line).expect("header line");
        let trimmed = line.trim();
        if trimmed.is_empty() {
            return (content_length, authorization);
        }
        if let Some((name, value)) = trimmed.split_once(':') {
            let lower = name.trim().to_ascii_lowercase();
            let val = value.trim().to_owned();
            if lower == "content-length" {
                content_length = val.parse().unwrap_or(0);
            } else if lower == "authorization" {
                authorization = Some(val);
            }
        }
    }
}

fn write_mock_http_response(stream: &mut std::net::TcpStream, status: u16, body: &Value) {
    let payload = serde_json::to_string(body).expect("serialize mock body");
    let reason = match status {
        200 => "OK",
        201 => "Created",
        403 => "Forbidden",
        500 => "Internal Server Error",
        _ => "Status",
    };
    let response = format!(
        "HTTP/1.1 {status} {reason}\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{payload}",
        payload.len()
    );
    let _ = stream.write_all(response.as_bytes());
}

impl Drop for MockGitHubServer {
    fn drop(&mut self) {
        self.shutdown();
    }
}

pub(crate) fn reference_range_notes_until_recalibration() -> [(&'static str, String); 4] {
    [
        ("erosion", 4, 5),
        ("cognitive_complexity", 4, 5),
        ("duplication", 4, 5),
        ("verbosity", 5, 6),
    ]
    .map(|(metric, calibrated, current)| {
        (
            metric,
            format!(
                "not shown, because the Reference range targets Metric version {calibrated}, which does not match Metric version {current}"
            ),
        )
    })
}

pub(crate) fn reference_range_note(metric: &str) -> String {
    reference_range_notes_until_recalibration()
        .into_iter()
        .find_map(|(pending, note)| (pending == metric).then_some(note))
        .unwrap_or_else(|| panic!("{metric} waits for no recalibration"))
}
