use std::io::{BufRead, BufReader, Write};
use std::path::Path;
use std::process::{Child, ChildStdin, ChildStdout, Stdio};

use serde_json::{Value, json};

use crate::common::{codeint_command, eroded_ts, init_git_repo};

struct LspClient {
    child: Child,
    stdin: ChildStdin,
    stdout: BufReader<ChildStdout>,
}

impl LspClient {
    fn spawn(cwd: &Path) -> LspClient {
        let mut child = codeint_command()
            .arg("lsp")
            .current_dir(cwd)
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .spawn()
            .expect("spawn codeint lsp");
        let stdin = child.stdin.take().expect("lsp stdin");
        let stdout = BufReader::new(child.stdout.take().expect("lsp stdout"));
        LspClient {
            child,
            stdin,
            stdout,
        }
    }

    fn send(&mut self, message: &Value) {
        let body = serde_json::to_string(message).expect("serialize lsp message");
        write!(self.stdin, "Content-Length: {}\r\n\r\n{}", body.len(), body)
            .expect("write lsp message");
        self.stdin.flush().expect("flush lsp stdin");
    }

    fn read_message(&mut self) -> Value {
        let mut content_length: Option<usize> = None;
        loop {
            let mut header = String::new();
            let read = self
                .stdout
                .read_line(&mut header)
                .expect("read lsp header line");
            assert!(read > 0, "unexpected EOF while reading LSP headers");
            let trimmed = header.trim_end_matches(['\r', '\n']);
            if trimmed.is_empty() {
                break;
            }
            if let Some((name, value)) = trimmed.split_once(':')
                && name.trim().eq_ignore_ascii_case("content-length")
            {
                content_length = Some(value.trim().parse().expect("valid content-length"));
            }
        }
        let len = content_length.expect("missing Content-Length header");
        let mut body = vec![0u8; len];
        std::io::Read::read_exact(&mut self.stdout, &mut body).expect("read lsp body");
        serde_json::from_slice(&body).expect("valid json lsp body")
    }

    fn read_response(&mut self, expected_id: u64) -> Value {
        loop {
            let msg = self.read_message();
            if msg.get("id").and_then(Value::as_u64) == Some(expected_id) {
                return msg;
            }
        }
    }

    fn read_diagnostics_for(&mut self, uri: &str) -> Vec<Value> {
        loop {
            let msg = self.read_message();
            if msg.get("method").and_then(Value::as_str) == Some("textDocument/publishDiagnostics")
                && msg["params"]["uri"].as_str() == Some(uri)
            {
                return msg["params"]["diagnostics"]
                    .as_array()
                    .expect("diagnostics array")
                    .clone();
            }
        }
    }

    fn initialize(&mut self, root_uri: &str) -> Value {
        self.send(&json!({
            "jsonrpc": "2.0",
            "id": 1,
            "method": "initialize",
            "params": {
                "processId": null,
                "rootUri": root_uri,
                "capabilities": {}
            }
        }));
        let init = self.read_response(1);
        self.send(&json!({"jsonrpc": "2.0", "method": "initialized", "params": {}}));
        init
    }

    fn did_open(&mut self, uri: &str, language_id: &str, text: &str) -> Vec<Value> {
        self.send(&json!({
            "jsonrpc": "2.0",
            "method": "textDocument/didOpen",
            "params": {
                "textDocument": {
                    "uri": uri,
                    "languageId": language_id,
                    "version": 1,
                    "text": text
                }
            }
        }));
        self.read_diagnostics_for(uri)
    }

    fn did_save(&mut self, uri: &str) -> Vec<Value> {
        self.send(&json!({
            "jsonrpc": "2.0",
            "method": "textDocument/didSave",
            "params": { "textDocument": { "uri": uri } }
        }));
        self.read_diagnostics_for(uri)
    }

    fn did_close(&mut self, uri: &str) -> Vec<Value> {
        self.send(&json!({
            "jsonrpc": "2.0",
            "method": "textDocument/didClose",
            "params": { "textDocument": { "uri": uri } }
        }));
        self.read_diagnostics_for(uri)
    }

    fn hover(&mut self, id: u64, uri: &str, line: u64) -> String {
        self.send(&json!({
            "jsonrpc": "2.0",
            "id": id,
            "method": "textDocument/hover",
            "params": {
                "textDocument": { "uri": uri },
                "position": { "line": line, "character": 0 }
            }
        }));
        self.read_response(id)["result"]["contents"]["value"]
            .as_str()
            .expect("hover markdown")
            .to_owned()
    }

    fn code_actions(&mut self, id: u64, uri: &str, diag: &Value) -> Vec<Value> {
        self.send(&json!({
            "jsonrpc": "2.0",
            "id": id,
            "method": "textDocument/codeAction",
            "params": {
                "textDocument": { "uri": uri },
                "range": diag["range"],
                "context": { "diagnostics": [diag] }
            }
        }));
        self.read_response(id)["result"]
            .as_array()
            .expect("code actions array")
            .clone()
    }

    fn finish(mut self) {
        self.send(&json!({"jsonrpc": "2.0", "id": 999, "method": "shutdown"}));
        let shutdown_response = self.read_response(999);
        assert!(shutdown_response["result"].is_null());
        self.send(&json!({"jsonrpc": "2.0", "method": "exit"}));
        drop(self.stdin);
        let status = self.child.wait().expect("wait codeint lsp");
        assert_eq!(status.code(), Some(0));
    }
}

fn file_uri(path: &Path) -> String {
    let canonical = std::fs::canonicalize(path).unwrap_or_else(|_| path.to_path_buf());
    let raw = canonical.to_string_lossy().replace('\\', "/");
    let prefixed = if raw.starts_with('/') {
        raw
    } else {
        format!("/{raw}")
    };
    format!("file://{prefixed}")
}

fn apply_single_line_insert(path: &Path, edit: &Value) {
    let line = edit["range"]["start"]["line"].as_u64().expect("start line") as usize;
    let new_text = edit["newText"].as_str().expect("newText");
    let source = std::fs::read_to_string(path).expect("read source");
    let mut lines: Vec<&str> = source.split_inclusive('\n').collect();
    if line <= lines.len() {
        lines.insert(line, new_text);
    } else {
        lines.push(new_text);
    }
    std::fs::write(path, lines.concat()).expect("write edited source");
}

fn find_diagnostic<'a>(diags: &'a [Value], code: &str) -> &'a Value {
    diags
        .iter()
        .find(|d| d["code"].as_str() == Some(code))
        .unwrap_or_else(|| panic!("expected diagnostic with code {code}"))
}

fn find_quickfix<'a>(actions: &'a [Value], needle: &str) -> &'a Value {
    actions
        .iter()
        .find(|a| {
            a["title"]
                .as_str()
                .is_some_and(|title| title.contains(needle))
        })
        .unwrap_or_else(|| panic!("expected quickfix matching {needle}"))
}

#[test]
fn lsp_publishes_diagnostics_hover_and_suppression_quickfixes() {
    let ts_source = format!(
        "{}\nexport function redundantElse(flag: boolean): number {{\n  if (flag) {{\n    return 1;\n  }} else {{\n    return 2;\n  }}\n}}\n",
        eroded_ts("heavyBranch", 12)
    );
    let sql_source = "SELECT * FROM users;\n";
    let repo = init_git_repo(&[
        ("src/app.ts", &ts_source),
        ("queries/users.sql", sql_source),
    ]);
    let ts_path = repo.path().join("src/app.ts");
    let sql_path = repo.path().join("queries/users.sql");
    let ts_uri = file_uri(&ts_path);
    let sql_uri = file_uri(&sql_path);
    let root_uri = file_uri(repo.path());

    let mut client = LspClient::spawn(repo.path());
    let init = client.initialize(&root_uri);
    assert_eq!(init["result"]["serverInfo"]["name"], "codeint");
    assert_eq!(init["result"]["capabilities"]["hoverProvider"], true);
    assert!(
        !init["result"]["capabilities"]["codeActionProvider"].is_null()
            && init["result"]["capabilities"]["codeActionProvider"] != json!(false)
    );

    let ts_diags = client.did_open(&ts_uri, "typescript", &ts_source);
    let erosion_diag = find_diagnostic(&ts_diags, "erosion");
    assert_eq!(erosion_diag["source"], "codeint");
    let erosion_line = erosion_diag["range"]["start"]["line"].as_u64().unwrap();

    let hover_text = client.hover(2, &ts_uri, erosion_line);
    assert!(
        hover_text.contains("Erosion"),
        "hover should explain Erosion: {hover_text}"
    );
    assert!(
        hover_text.contains("docs/reference.md#"),
        "hover should link docs/reference.md: {hover_text}"
    );

    let action_list = client.code_actions(3, &ts_uri, erosion_diag);
    let erosion_fix = find_quickfix(&action_list, "erosion");
    assert_eq!(erosion_fix["kind"], "quickfix");
    let edits = erosion_fix["edit"]["changes"][&ts_uri]
        .as_array()
        .expect("ts workspace edits");
    assert_eq!(edits.len(), 1);
    let inserted = edits[0]["newText"].as_str().unwrap();
    assert!(
        inserted.contains("// codeint-ignore-next-line erosion"),
        "expected TS line comment suppression, got: {inserted:?}"
    );

    apply_single_line_insert(&ts_path, &edits[0]);
    let after_save = client.did_save(&ts_uri);
    assert!(
        after_save
            .iter()
            .all(|d| d["code"].as_str() != Some("erosion")),
        "erosion should be suppressed after applying quickfix: {after_save:?}"
    );

    let sql_diags = client.did_open(&sql_uri, "sql", sql_source);
    let hazard_diag = find_diagnostic(&sql_diags, "select-star");

    let sql_hover_text = client.hover(4, &sql_uri, 0);
    assert!(
        sql_hover_text.contains("docs/reference.md#hazards"),
        "sql hover should link docs/reference.md#hazards: {sql_hover_text}"
    );

    let sql_actions = client.code_actions(5, &sql_uri, hazard_diag);
    let sql_fix = find_quickfix(&sql_actions, "select-star");
    let sql_insert = sql_fix["edit"]["changes"][&sql_uri][0]["newText"]
        .as_str()
        .unwrap();
    assert!(
        sql_insert.contains("-- codeint-ignore-next-line select-star"),
        "expected SQL comment suppression, got: {sql_insert:?}"
    );

    let closed_diags = client.did_close(&ts_uri);
    assert!(closed_diags.is_empty());

    client.finish();
}

#[test]
fn lsp_code_action_respects_python_comment_syntax_and_require_reason() {
    let py_source = concat!(
        "def choose(flag):\n",
        "    if flag:\n",
        "        return 1\n",
        "    else:\n",
        "        return 2\n",
    );
    let repo = init_git_repo(&[
        (
            "codeint.json",
            r#"{"suppressions":{"require_reason":true}}"#,
        ),
        ("app.py", py_source),
    ]);
    let py_path = repo.path().join("app.py");
    let py_uri = file_uri(&py_path);

    let mut client = LspClient::spawn(repo.path());
    let _ = client.initialize(&file_uri(repo.path()));

    let diags = client.did_open(&py_uri, "python", py_source);
    let verbosity_diag = find_diagnostic(&diags, "verbosity");

    let actions = client.code_actions(2, &py_uri, verbosity_diag);
    let fix = actions.first().expect("python quickfix");
    let edit = &fix["edit"]["changes"][&py_uri][0];
    let inserted = edit["newText"].as_str().unwrap();
    assert!(
        inserted.starts_with("    # codeint-ignore-next-line ") && inserted.contains(" -- "),
        "expected indented Python hash comment with reason, got: {inserted:?}"
    );

    apply_single_line_insert(&py_path, edit);
    let after_save = client.did_save(&py_uri);
    assert_eq!(
        after_save.len(),
        diags.len() - 1,
        "expected suppressed line to disappear after applying quickfix: {after_save:?}"
    );
    assert!(
        after_save
            .iter()
            .all(|d| d["code"].as_str() != Some("stale_suppression")),
        "expected no stale suppression diagnostic with require_reason: {after_save:?}"
    );

    client.finish();
}

#[test]
fn lsp_code_action_uses_batch_rem_comment_and_suppresses_hazard_on_save() {
    let bat_source = "@echo off\nset APP_ENV=prod\necho %APP_ENV%\n";
    let repo = init_git_repo(&[("deploy.bat", bat_source)]);
    let bat_path = repo.path().join("deploy.bat");
    let bat_uri = file_uri(&bat_path);

    let mut client = LspClient::spawn(repo.path());
    let _ = client.initialize(&file_uri(repo.path()));

    let diags = client.did_open(&bat_uri, "bat", bat_source);
    let hazard_diag = find_diagnostic(&diags, "missing-setlocal");
    let hazard_line = hazard_diag["range"]["start"]["line"].as_u64().unwrap();

    let hover_text = client.hover(2, &bat_uri, hazard_line);
    assert!(
        hover_text.contains("docs/reference.md#hazards"),
        "batch hover should link docs/reference.md#hazards: {hover_text}"
    );

    let actions = client.code_actions(3, &bat_uri, hazard_diag);
    let fix = find_quickfix(&actions, "missing-setlocal");
    let edit = &fix["edit"]["changes"][&bat_uri][0];
    let inserted = edit["newText"].as_str().unwrap();
    assert_eq!(
        inserted, "REM codeint-ignore-next-line missing-setlocal\n",
        "expected Batch REM comment suppression, got: {inserted:?}"
    );

    apply_single_line_insert(&bat_path, edit);
    let after_save = client.did_save(&bat_uri);
    assert!(
        after_save
            .iter()
            .all(|d| d["code"].as_str() != Some("missing-setlocal")),
        "missing-setlocal should be suppressed after applying quickfix: {after_save:?}"
    );

    client.finish();
}

#[test]
fn lsp_publishes_powershell_diagnostics_hover_and_hash_suppression_quickfix() {
    let ps_source = concat!(
        "function Invoke-Deploy {\n",
        "    param([string]$Cmd)\n",
        "    Invoke-Expression $Cmd\n",
        "}\n",
    );
    let repo = init_git_repo(&[("scripts/deploy.ps1", ps_source)]);
    let ps_path = repo.path().join("scripts/deploy.ps1");
    let ps_uri = file_uri(&ps_path);

    let mut client = LspClient::spawn(repo.path());
    let _ = client.initialize(&file_uri(repo.path()));

    let diags = client.did_open(&ps_uri, "powershell", ps_source);
    let hazard_diag = find_diagnostic(&diags, "invoke-expression");

    let hover_text = client.hover(2, &ps_uri, 2);
    assert!(
        hover_text.contains("docs/reference.md#hazards"),
        "powershell hover should link docs/reference.md#hazards: {hover_text}"
    );

    let actions = client.code_actions(3, &ps_uri, hazard_diag);
    let fix = find_quickfix(&actions, "invoke-expression");
    let edit = &fix["edit"]["changes"][&ps_uri][0];
    let inserted = edit["newText"].as_str().unwrap();
    assert_eq!(
        inserted,
        "    # codeint-ignore-next-line invoke-expression\n"
    );

    apply_single_line_insert(&ps_path, edit);
    let after_save = client.did_save(&ps_uri);
    assert!(
        after_save
            .iter()
            .all(|d| d["code"].as_str() != Some("invoke-expression")),
        "invoke-expression should be suppressed after applying quickfix: {after_save:?}"
    );

    client.finish();
}
