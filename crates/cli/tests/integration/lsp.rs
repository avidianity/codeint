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
    client.send(&json!({
        "jsonrpc": "2.0",
        "id": 1,
        "method": "initialize",
        "params": {
            "processId": null,
            "rootUri": root_uri,
            "capabilities": {}
        }
    }));
    let init = client.read_response(1);
    assert_eq!(init["result"]["serverInfo"]["name"], "codeint");
    assert_eq!(init["result"]["capabilities"]["hoverProvider"], true);
    assert!(
        !init["result"]["capabilities"]["codeActionProvider"].is_null()
            && init["result"]["capabilities"]["codeActionProvider"] != json!(false)
    );

    client.send(&json!({"jsonrpc": "2.0", "method": "initialized", "params": {}}));
    client.send(&json!({
        "jsonrpc": "2.0",
        "method": "textDocument/didOpen",
        "params": {
            "textDocument": {
                "uri": ts_uri,
                "languageId": "typescript",
                "version": 1,
                "text": ts_source
            }
        }
    }));

    let ts_diags = client.read_diagnostics_for(&ts_uri);
    let erosion_diag = ts_diags
        .iter()
        .find(|d| d["code"].as_str() == Some("erosion"))
        .expect("erosion diagnostic");
    assert_eq!(erosion_diag["source"], "codeint");
    let erosion_line = erosion_diag["range"]["start"]["line"].as_u64().unwrap();

    client.send(&json!({
        "jsonrpc": "2.0",
        "id": 2,
        "method": "textDocument/hover",
        "params": {
            "textDocument": { "uri": ts_uri },
            "position": { "line": erosion_line, "character": 0 }
        }
    }));
    let hover = client.read_response(2);
    let hover_text = hover["result"]["contents"]["value"]
        .as_str()
        .expect("hover markdown");
    assert!(
        hover_text.contains("Erosion"),
        "hover should explain Erosion: {hover_text}"
    );
    assert!(
        hover_text.contains("docs/reference.md#"),
        "hover should link docs/reference.md: {hover_text}"
    );

    client.send(&json!({
        "jsonrpc": "2.0",
        "id": 3,
        "method": "textDocument/codeAction",
        "params": {
            "textDocument": { "uri": ts_uri },
            "range": erosion_diag["range"],
            "context": { "diagnostics": [erosion_diag] }
        }
    }));
    let actions = client.read_response(3);
    let action_list = actions["result"].as_array().expect("code actions array");
    let erosion_fix = action_list
        .iter()
        .find(|a| {
            a["title"]
                .as_str()
                .is_some_and(|title| title.contains("erosion"))
        })
        .expect("erosion quickfix");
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
    client.send(&json!({
        "jsonrpc": "2.0",
        "method": "textDocument/didSave",
        "params": {
            "textDocument": { "uri": ts_uri }
        }
    }));
    let after_save = client.read_diagnostics_for(&ts_uri);
    assert!(
        after_save
            .iter()
            .all(|d| d["code"].as_str() != Some("erosion")),
        "erosion should be suppressed after applying quickfix: {after_save:?}"
    );

    client.send(&json!({
        "jsonrpc": "2.0",
        "method": "textDocument/didOpen",
        "params": {
            "textDocument": {
                "uri": sql_uri,
                "languageId": "sql",
                "version": 1,
                "text": sql_source
            }
        }
    }));
    let sql_diags = client.read_diagnostics_for(&sql_uri);
    let hazard_diag = sql_diags
        .iter()
        .find(|d| d["code"].as_str() == Some("select-star"))
        .expect("select-star hazard diagnostic");

    client.send(&json!({
        "jsonrpc": "2.0",
        "id": 4,
        "method": "textDocument/hover",
        "params": {
            "textDocument": { "uri": sql_uri },
            "position": { "line": 0, "character": 0 }
        }
    }));
    let sql_hover = client.read_response(4);
    let sql_hover_text = sql_hover["result"]["contents"]["value"]
        .as_str()
        .expect("sql hover markdown");
    assert!(
        sql_hover_text.contains("docs/reference.md#hazards"),
        "sql hover should link docs/reference.md#hazards: {sql_hover_text}"
    );

    client.send(&json!({
        "jsonrpc": "2.0",
        "id": 5,
        "method": "textDocument/codeAction",
        "params": {
            "textDocument": { "uri": sql_uri },
            "range": hazard_diag["range"],
            "context": { "diagnostics": [hazard_diag] }
        }
    }));
    let sql_actions = client.read_response(5);
    let sql_fix = sql_actions["result"]
        .as_array()
        .expect("sql code actions")
        .iter()
        .find(|a| {
            a["title"]
                .as_str()
                .is_some_and(|title| title.contains("select-star"))
        })
        .expect("select-star quickfix");
    let sql_insert = sql_fix["edit"]["changes"][&sql_uri][0]["newText"]
        .as_str()
        .unwrap();
    assert!(
        sql_insert.contains("-- codeint-ignore-next-line select-star"),
        "expected SQL comment suppression, got: {sql_insert:?}"
    );

    client.send(&json!({
        "jsonrpc": "2.0",
        "method": "textDocument/didClose",
        "params": {
            "textDocument": { "uri": ts_uri }
        }
    }));
    let closed_diags = client.read_diagnostics_for(&ts_uri);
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
    client.send(&json!({
        "jsonrpc": "2.0",
        "id": 1,
        "method": "initialize",
        "params": { "processId": null, "rootUri": file_uri(repo.path()), "capabilities": {} }
    }));
    let _ = client.read_response(1);
    client.send(&json!({"jsonrpc": "2.0", "method": "initialized", "params": {}}));
    client.send(&json!({
        "jsonrpc": "2.0",
        "method": "textDocument/didOpen",
        "params": {
            "textDocument": {
                "uri": py_uri,
                "languageId": "python",
                "version": 1,
                "text": py_source
            }
        }
    }));

    let diags = client.read_diagnostics_for(&py_uri);
    let verbosity_diag = diags
        .iter()
        .find(|d| d["code"].as_str() == Some("verbosity"))
        .expect("verbosity diagnostic");

    client.send(&json!({
        "jsonrpc": "2.0",
        "id": 2,
        "method": "textDocument/codeAction",
        "params": {
            "textDocument": { "uri": py_uri },
            "range": verbosity_diag["range"],
            "context": { "diagnostics": [verbosity_diag] }
        }
    }));
    let actions = client.read_response(2);
    let fix = actions["result"]
        .as_array()
        .expect("actions")
        .first()
        .expect("python quickfix");
    let edit = &fix["edit"]["changes"][&py_uri][0];
    let inserted = edit["newText"].as_str().unwrap();
    assert!(
        inserted.starts_with("    # codeint-ignore-next-line ") && inserted.contains(" -- "),
        "expected indented Python hash comment with reason, got: {inserted:?}"
    );

    apply_single_line_insert(&py_path, edit);
    client.send(&json!({
        "jsonrpc": "2.0",
        "method": "textDocument/didSave",
        "params": { "textDocument": { "uri": py_uri } }
    }));
    let after_save = client.read_diagnostics_for(&py_uri);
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
