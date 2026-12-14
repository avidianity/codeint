use std::collections::HashMap;
use std::io::{BufRead, Write};
use std::path::{Path, PathBuf};

use codeint_config::{FindingsShown, PluginHostConfig};
use codeint_git::Repository;
use codeint_report::LspFinding;
use serde::Serialize;
use serde_json::{Value, json};

use crate::check::{self, CheckScope, LoweringCache, WorkspaceRef};
use crate::workspace_cache::WorkspaceCache;

mod actions;
mod uri;

use actions::{build_code_actions, build_hover, diagnostic_to_json};
use uri::{repo_relative_path, uri_to_path};

const MAX_LSP_MESSAGE_BYTES: usize = 16 * 1024 * 1024;

struct OpenDocument {
    path: PathBuf,
    repo_root: Option<PathBuf>,
    repo_relative: Option<String>,
    text: Option<String>,
}

struct RepoDiagnostics {
    findings_by_path: HashMap<String, Vec<LspFinding>>,
    require_reason: bool,
}

pub(crate) fn serve_stdio(
    default_folder: &Path,
    plugin_host: PluginHostConfig,
) -> Result<(), std::io::Error> {
    let stdin = std::io::stdin();
    let stdout = std::io::stdout();
    let mut reader = stdin.lock();
    let mut writer = stdout.lock();
    serve(&mut reader, &mut writer, default_folder, plugin_host)
}

fn serve<R: BufRead, W: Write>(
    reader: &mut R,
    writer: &mut W,
    default_folder: &Path,
    plugin_host: PluginHostConfig,
) -> Result<(), std::io::Error> {
    let mut server = LspServer::new(default_folder, plugin_host);
    serve_with_state(reader, writer, &mut server)
}

fn serve_with_state<R: BufRead, W: Write>(
    reader: &mut R,
    writer: &mut W,
    server: &mut LspServer,
) -> Result<(), std::io::Error> {
    while let Some(raw_body) = read_lsp_message(reader)? {
        let message: Value = match serde_json::from_slice(&raw_body) {
            Ok(val) => val,
            Err(err) => {
                write_rpc_error(writer, Value::Null, -32700, &format!("Parse error: {err}"))?;
                continue;
            }
        };
        if server.handle_message(&message, writer)? {
            break;
        }
    }
    Ok(())
}

struct LspServer {
    default_folder: PathBuf,
    plugin_host: PluginHostConfig,
    workspace_cache: WorkspaceCache,
    lowering_cache: LoweringCache,
    open_documents: HashMap<String, OpenDocument>,
    repo_diagnostics: HashMap<PathBuf, RepoDiagnostics>,
    shutdown_requested: bool,
}

impl LspServer {
    fn new(default_folder: &Path, plugin_host: PluginHostConfig) -> LspServer {
        LspServer {
            default_folder: default_folder.to_path_buf(),
            plugin_host,
            workspace_cache: WorkspaceCache::default(),
            lowering_cache: LoweringCache::new(),
            open_documents: HashMap::new(),
            repo_diagnostics: HashMap::new(),
            shutdown_requested: false,
        }
    }

    fn handle_message<W: Write>(
        &mut self,
        message: &Value,
        writer: &mut W,
    ) -> Result<bool, std::io::Error> {
        let method = message
            .get("method")
            .and_then(Value::as_str)
            .unwrap_or_default();
        let params = message.get("params");
        if let Some(id) = message.get("id").cloned() {
            self.handle_request(writer, id, method, params)?;
            return Ok(false);
        }
        self.handle_notification(writer, method, params)
    }

    fn handle_request<W: Write>(
        &mut self,
        writer: &mut W,
        id: Value,
        method: &str,
        params: Option<&Value>,
    ) -> Result<(), std::io::Error> {
        match method {
            "initialize" => {
                self.apply_initialize_root(params);
                write_rpc_success(writer, id, initialize_result())
            }
            "shutdown" => {
                self.shutdown_requested = true;
                write_rpc_success(writer, id, Value::Null)
            }
            "textDocument/hover" => {
                let result = self.handle_hover(params);
                write_rpc_success(writer, id, result)
            }
            "textDocument/codeAction" => {
                let result = self.handle_code_action(params);
                write_rpc_success(writer, id, result)
            }
            other => write_rpc_error(writer, id, -32601, &format!("Method not found: {other}")),
        }
    }

    fn handle_notification<W: Write>(
        &mut self,
        writer: &mut W,
        method: &str,
        params: Option<&Value>,
    ) -> Result<bool, std::io::Error> {
        match method {
            "exit" => return Ok(true),
            "textDocument/didOpen" => self.handle_did_open(writer, params)?,
            "textDocument/didChange" => self.handle_did_change(params),
            "textDocument/didSave" => self.handle_did_save(writer, params)?,
            "textDocument/didClose" => self.handle_did_close(writer, params)?,
            _ => {}
        }
        Ok(false)
    }

    fn apply_initialize_root(&mut self, params: Option<&Value>) {
        let Some(params) = params else {
            return;
        };
        let uri_candidate = params.get("rootUri").and_then(Value::as_str).or_else(|| {
            params
                .get("workspaceFolders")
                .and_then(Value::as_array)
                .and_then(|folders| folders.first())
                .and_then(|folder| folder.get("uri"))
                .and_then(Value::as_str)
        });
        if let Some(path) = uri_candidate.and_then(uri_to_path) {
            self.default_folder = path;
        } else if let Some(root_path) = params.get("rootPath").and_then(Value::as_str) {
            self.default_folder = PathBuf::from(root_path);
        }
    }

    fn handle_did_open<W: Write>(
        &mut self,
        writer: &mut W,
        params: Option<&Value>,
    ) -> Result<(), std::io::Error> {
        let Some(doc) = params.and_then(|p| p.get("textDocument")) else {
            return Ok(());
        };
        let Some(uri_str) = doc.get("uri").and_then(Value::as_str) else {
            return Ok(());
        };
        let Some(path) = uri_to_path(uri_str) else {
            return Ok(());
        };
        let text = doc.get("text").and_then(Value::as_str).map(str::to_owned);
        let search_dir = path.parent().unwrap_or(&self.default_folder);
        let repo_root = Repository::discover(search_dir)
            .ok()
            .map(|repo| canonical_root(repo.root()));
        let repo_relative = repo_root
            .as_deref()
            .and_then(|root| repo_relative_path(root, &path));
        self.open_documents.insert(
            uri_str.to_owned(),
            OpenDocument {
                path,
                repo_root: repo_root.clone(),
                repo_relative,
                text,
            },
        );
        if let Some(root) = repo_root {
            self.refresh_repo_diagnostics(&root);
        }
        self.publish_diagnostics_for_uri(writer, uri_str)
    }

    fn handle_did_change(&mut self, params: Option<&Value>) {
        let Some(uri_str) = params
            .and_then(|p| p.get("textDocument"))
            .and_then(|d| d.get("uri"))
            .and_then(Value::as_str)
        else {
            return;
        };
        let Some(doc) = self.open_documents.get_mut(uri_str) else {
            return;
        };
        if let Some(changes) = params
            .and_then(|p| p.get("contentChanges"))
            .and_then(Value::as_array)
            && let Some(last) = changes.last()
            && last.get("range").is_none()
            && let Some(text) = last.get("text").and_then(Value::as_str)
        {
            doc.text = Some(text.to_owned());
        }
    }

    fn handle_did_save<W: Write>(
        &mut self,
        writer: &mut W,
        params: Option<&Value>,
    ) -> Result<(), std::io::Error> {
        let Some(uri_str) = params
            .and_then(|p| p.get("textDocument"))
            .and_then(|d| d.get("uri"))
            .and_then(Value::as_str)
        else {
            return Ok(());
        };
        let saved_text = params
            .and_then(|p| p.get("text"))
            .and_then(Value::as_str)
            .map(str::to_owned);
        let repo_root = if let Some(doc) = self.open_documents.get_mut(uri_str) {
            doc.text = saved_text.or_else(|| std::fs::read_to_string(&doc.path).ok());
            doc.repo_root.clone()
        } else {
            uri_to_path(uri_str)
                .and_then(|path| {
                    Repository::discover(path.parent().unwrap_or(&self.default_folder)).ok()
                })
                .map(|repo| canonical_root(repo.root()))
        };
        let Some(root) = repo_root else {
            return Ok(());
        };
        self.refresh_repo_diagnostics(&root);
        let affected_uris: Vec<String> = self
            .open_documents
            .iter()
            .filter(|(_, doc)| doc.repo_root.as_deref() == Some(root.as_path()))
            .map(|(uri, _)| uri.clone())
            .collect();
        for affected_uri in affected_uris {
            self.publish_diagnostics_for_uri(writer, &affected_uri)?;
        }
        Ok(())
    }

    fn handle_did_close<W: Write>(
        &mut self,
        writer: &mut W,
        params: Option<&Value>,
    ) -> Result<(), std::io::Error> {
        let Some(uri_str) = params
            .and_then(|p| p.get("textDocument"))
            .and_then(|d| d.get("uri"))
            .and_then(Value::as_str)
        else {
            return Ok(());
        };
        self.open_documents.remove(uri_str);
        write_notification(
            writer,
            "textDocument/publishDiagnostics",
            json!({
                "uri": uri_str,
                "diagnostics": []
            }),
        )
    }

    fn refresh_repo_diagnostics(&mut self, repo_root: &Path) {
        let Ok(repository) = Repository::discover(repo_root) else {
            return;
        };
        let Ok((configuration, plugins)) = self
            .workspace_cache
            .workspace(repository.root(), &self.plugin_host)
        else {
            return;
        };
        let require_reason = configuration.suppressions.require_reason;
        let scope = CheckScope {
            findings: FindingsShown::All,
            package: None,
            owner: None,
            coverage_reports: None,
            ignore_baseline: false,
        };
        let Ok(report) = check::check_with_workspace_and_cache(
            repository.root(),
            scope,
            WorkspaceRef {
                repository: &repository,
                configuration,
                plugins,
            },
            Some(&self.lowering_cache),
        ) else {
            return;
        };
        let mut findings_by_path: HashMap<String, Vec<LspFinding>> = HashMap::new();
        for finding in report.lsp_findings() {
            findings_by_path
                .entry(finding.path.clone())
                .or_default()
                .push(finding);
        }
        self.repo_diagnostics.insert(
            canonical_root(repository.root()),
            RepoDiagnostics {
                findings_by_path,
                require_reason,
            },
        );
    }

    fn publish_diagnostics_for_uri<W: Write>(
        &self,
        writer: &mut W,
        uri_str: &str,
    ) -> Result<(), std::io::Error> {
        let (findings, source_text) = self.document_findings(uri_str);
        let diagnostics: Vec<Value> = findings
            .iter()
            .map(|finding| diagnostic_to_json(finding, source_text.as_deref()))
            .collect();
        write_notification(
            writer,
            "textDocument/publishDiagnostics",
            json!({
                "uri": uri_str,
                "diagnostics": diagnostics,
            }),
        )
    }

    fn document_findings(&self, uri_str: &str) -> (Vec<&LspFinding>, Option<String>) {
        let Some(doc) = self.open_documents.get(uri_str) else {
            return (Vec::new(), None);
        };
        let source_text = doc
            .text
            .clone()
            .or_else(|| std::fs::read_to_string(&doc.path).ok());
        let Some(root) = &doc.repo_root else {
            return (Vec::new(), source_text);
        };
        let Some(rel_path) = &doc.repo_relative else {
            return (Vec::new(), source_text);
        };
        let findings = self
            .repo_diagnostics
            .get(root)
            .and_then(|repo| repo.findings_by_path.get(rel_path))
            .map(|list| list.iter().collect())
            .unwrap_or_default();
        (findings, source_text)
    }

    fn handle_hover(&self, params: Option<&Value>) -> Value {
        let Some(uri_str) = params
            .and_then(|p| p.get("textDocument"))
            .and_then(|d| d.get("uri"))
            .and_then(Value::as_str)
        else {
            return Value::Null;
        };
        let Some(line) = params
            .and_then(|p| p.get("position"))
            .and_then(|pos| pos.get("line"))
            .and_then(Value::as_u64)
            .and_then(|n| u32::try_from(n).ok())
        else {
            return Value::Null;
        };
        let (findings, source_text) = self.document_findings(uri_str);
        let one_based = line.saturating_add(1);
        let matching: Vec<&LspFinding> = findings
            .into_iter()
            .filter(|finding| one_based >= finding.start_line && one_based <= finding.end_line)
            .collect();
        build_hover(&matching, source_text.as_deref()).unwrap_or(Value::Null)
    }

    fn handle_code_action(&self, params: Option<&Value>) -> Value {
        let Some(uri_str) = params
            .and_then(|p| p.get("textDocument"))
            .and_then(|d| d.get("uri"))
            .and_then(Value::as_str)
        else {
            return json!([]);
        };
        let Some(doc) = self.open_documents.get(uri_str) else {
            return json!([]);
        };
        let Some(range) = params.and_then(|p| p.get("range")) else {
            return json!([]);
        };
        let start_line = range
            .get("start")
            .and_then(|pos| pos.get("line"))
            .and_then(Value::as_u64)
            .and_then(|n| u32::try_from(n).ok())
            .unwrap_or(0)
            .saturating_add(1);
        let end_line = range
            .get("end")
            .and_then(|pos| pos.get("line"))
            .and_then(Value::as_u64)
            .and_then(|n| u32::try_from(n).ok())
            .unwrap_or(0)
            .saturating_add(1);
        let require_reason = doc
            .repo_root
            .as_ref()
            .and_then(|root| self.repo_diagnostics.get(root))
            .is_some_and(|repo| repo.require_reason);
        let (findings, source_text) = self.document_findings(uri_str);
        let matching: Vec<&LspFinding> = findings
            .into_iter()
            .filter(|finding| finding.start_line <= end_line && finding.end_line >= start_line)
            .collect();
        Value::Array(build_code_actions(
            uri_str,
            &doc.path,
            source_text.as_deref(),
            &matching,
            require_reason,
        ))
    }
}

fn initialize_result() -> Value {
    json!({
        "capabilities": {
            "textDocumentSync": {
                "openClose": true,
                "change": 1,
                "save": { "includeText": false }
            },
            "hoverProvider": true,
            "codeActionProvider": {
                "codeActionKinds": ["quickfix"]
            }
        },
        "serverInfo": {
            "name": "codeint",
            "version": env!("CARGO_PKG_VERSION")
        }
    })
}

fn canonical_root(root: &Path) -> PathBuf {
    std::fs::canonicalize(root).unwrap_or_else(|_| root.to_path_buf())
}

fn read_lsp_message<R: BufRead>(reader: &mut R) -> Result<Option<Vec<u8>>, std::io::Error> {
    let mut content_length: Option<usize> = None;
    let mut saw_header = false;
    loop {
        let mut line = String::new();
        let bytes = reader.read_line(&mut line)?;
        if bytes == 0 {
            if !saw_header {
                return Ok(None);
            }
            return Err(std::io::Error::new(
                std::io::ErrorKind::UnexpectedEof,
                "truncated LSP header",
            ));
        }
        saw_header = true;
        let trimmed = line.trim_end_matches(['\r', '\n']);
        if trimmed.is_empty() {
            break;
        }
        if let Some((name, value)) = trimmed.split_once(':')
            && name.trim().eq_ignore_ascii_case("content-length")
        {
            let parsed = value.trim().parse::<usize>().map_err(|_| {
                std::io::Error::new(std::io::ErrorKind::InvalidData, "invalid Content-Length")
            })?;
            if parsed > MAX_LSP_MESSAGE_BYTES {
                return Err(std::io::Error::new(
                    std::io::ErrorKind::InvalidData,
                    "LSP message exceeds maximum size",
                ));
            }
            content_length = Some(parsed);
        }
    }
    let len = content_length.ok_or_else(|| {
        std::io::Error::new(std::io::ErrorKind::InvalidData, "missing Content-Length")
    })?;
    let mut body = vec![0u8; len];
    reader.read_exact(&mut body)?;
    Ok(Some(body))
}

fn write_lsp_message<W: Write, T: Serialize>(
    writer: &mut W,
    value: &T,
) -> Result<(), std::io::Error> {
    let body = serde_json::to_vec(value).map_err(std::io::Error::other)?;
    write!(writer, "Content-Length: {}\r\n\r\n", body.len())?;
    writer.write_all(&body)?;
    writer.flush()
}

fn write_rpc_success<W: Write>(
    writer: &mut W,
    id: Value,
    result: Value,
) -> Result<(), std::io::Error> {
    write_lsp_message(
        writer,
        &json!({ "jsonrpc": "2.0", "id": id, "result": result }),
    )
}

fn write_rpc_error<W: Write>(
    writer: &mut W,
    id: Value,
    code: i64,
    message: &str,
) -> Result<(), std::io::Error> {
    write_lsp_message(
        writer,
        &json!({ "jsonrpc": "2.0", "id": id, "error": { "code": code, "message": message } }),
    )
}

fn write_notification<W: Write>(
    writer: &mut W,
    method: &'static str,
    params: Value,
) -> Result<(), std::io::Error> {
    write_lsp_message(
        writer,
        &json!({ "jsonrpc": "2.0", "method": method, "params": params }),
    )
}

#[cfg(test)]
mod tests {
    use std::io::Cursor;

    use tempfile::TempDir;

    use super::*;

    fn frame(value: &Value) -> Vec<u8> {
        let body = serde_json::to_vec(value).unwrap();
        let mut out = format!("Content-Length: {}\r\n\r\n", body.len()).into_bytes();
        out.extend_from_slice(&body);
        out
    }

    fn init_repo(files: &[(&str, &str)]) -> TempDir {
        let dir = TempDir::new().unwrap();
        let run = |args: &[&str]| {
            let status = std::process::Command::new("git")
                .args(args)
                .current_dir(dir.path())
                .status()
                .unwrap();
            assert!(status.success(), "git {args:?} failed");
        };
        run(&["init", "-b", "main"]);
        run(&["config", "user.email", "test@example.com"]);
        run(&["config", "user.name", "Test"]);
        for (path, content) in files {
            let full = dir.path().join(path);
            if let Some(parent) = full.parent() {
                std::fs::create_dir_all(parent).unwrap();
            }
            std::fs::write(full, content).unwrap();
        }
        run(&["add", "."]);
        run(&["commit", "-m", "initial"]);
        dir
    }

    fn to_file_uri(path: &Path) -> String {
        let canonical = canonical_root(path);
        let raw = canonical.to_string_lossy().replace('\\', "/");
        if raw.starts_with('/') {
            format!("file://{raw}")
        } else {
            format!("file:///{raw}")
        }
    }

    #[test]
    fn reuses_lowering_cache_across_saves_for_unchanged_files() {
        let repo = init_repo(&[
            (
                "a.ts",
                "export function a(x: number): number { return x + 1; }\n",
            ),
            (
                "b.ts",
                "export function b(x: number): number { return x + 2; }\n",
            ),
            (
                "c.ts",
                "export function c(x: number): number { return x + 3; }\n",
            ),
        ]);
        let a_path = repo.path().join("a.ts");
        let a_uri = to_file_uri(&a_path);
        let mut server = LspServer::new(repo.path(), PluginHostConfig::default());
        let mut output = Vec::new();

        let open_input = frame(&json!({
            "jsonrpc": "2.0",
            "method": "textDocument/didOpen",
            "params": {
                "textDocument": {
                    "uri": a_uri,
                    "languageId": "typescript",
                    "version": 1,
                    "text": "export function a(x: number): number { return x + 1; }\n"
                }
            }
        }));
        serve_with_state(&mut Cursor::new(open_input), &mut output, &mut server).unwrap();
        assert_eq!(server.lowering_cache.miss_count(), 3);
        assert_eq!(server.lowering_cache.hit_count(), 0);

        std::fs::write(
            &a_path,
            "export function a(x: number): number { return x + 10; }\n",
        )
        .unwrap();
        let save_input = frame(&json!({
            "jsonrpc": "2.0",
            "method": "textDocument/didSave",
            "params": {
                "textDocument": { "uri": a_uri }
            }
        }));
        serve_with_state(&mut Cursor::new(save_input), &mut output, &mut server).unwrap();
        assert_eq!(server.lowering_cache.hit_count(), 2);
        assert_eq!(server.lowering_cache.miss_count(), 4);
        assert_eq!(server.workspace_cache.config_load_count(), 1);
        assert_eq!(server.workspace_cache.plugin_load_count(), 1);
    }
}
