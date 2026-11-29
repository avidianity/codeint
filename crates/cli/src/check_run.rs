use std::collections::{BTreeMap, BTreeSet};
use std::ffi::OsString;
use std::io::Write;
use std::path::Path;
use std::process::{Command, Stdio};

use codeint_config::{
    CHECK_RUN_API_ERROR_MAX_CHARS, CheckRunConfig, CheckRunPublishConfig, ReportInput,
};
use codeint_git::{CommitId, GitError, Repository};
use codeint_report::{
    CheckRunLineRange, CheckRunOutput, CheckRunPlan, CheckRunRequestOptions, CheckRunStatus,
    UpdateCheckRunBody,
};
use serde::{Deserialize, Serialize};
use tempfile::NamedTempFile;

use crate::report::{RerenderError, read_saved_report};

#[cfg(test)]
mod tests;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum HttpMethod {
    Post,
    Patch,
}

impl HttpMethod {
    fn as_str(self) -> &'static str {
        match self {
            HttpMethod::Post => "POST",
            HttpMethod::Patch => "PATCH",
        }
    }
}

impl std::fmt::Display for HttpMethod {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter.write_str(self.as_str())
    }
}

#[derive(Debug, thiserror::Error)]
pub(crate) enum CheckRunError {
    #[error(transparent)]
    Report(#[from] RerenderError),
    #[error(transparent)]
    Git(#[from] GitError),
    #[error(
        "cannot determine the base Git ref for check-run annotations; pass --check-run-base <REF> or supply a diff JSON report"
    )]
    MissingBaseRef,
    #[error(
        "GITHUB_TOKEN or GH_TOKEN is required to publish a check run; pass it through the environment, never as a command argument"
    )]
    MissingToken,
    #[error("GITHUB_TOKEN or GH_TOKEN contains invalid control characters")]
    InvalidToken,
    #[error(
        "GitHub repository is required to publish a check run; pass --check-run-repo <OWNER/REPO> or set GITHUB_REPOSITORY"
    )]
    MissingRepository,
    #[error("invalid GitHub repository {repository:?}; expected owner/repo")]
    InvalidRepository { repository: String },
    #[error("insecure GitHub API URL {url:?}; only https:// URLs are allowed")]
    InsecureApiUrl { url: String },
    #[error("cannot serialize check run payload")]
    Serialize(#[source] serde_json::Error),
    #[error("cannot write temporary request payload for curl")]
    TempFile(#[source] std::io::Error),
    #[error("cannot invoke curl to call GitHub Checks API")]
    CurlSpawn(#[source] std::io::Error),
    #[error("cannot pass authentication configuration to curl")]
    CurlWrite(#[source] std::io::Error),
    #[error("curl failed while calling GitHub Checks API ({method}): {detail}")]
    CurlFailed { method: HttpMethod, detail: String },
    #[error("GitHub Checks API returned HTTP {status} for {method}: {detail}")]
    ApiStatus {
        status: u16,
        method: HttpMethod,
        detail: String,
    },
    #[error("invalid GitHub Checks API JSON response")]
    InvalidResponse(#[source] serde_json::Error),
}

struct ValidatedPublishConfig<'a> {
    repository: &'a str,
    api_url: &'a str,
    token: &'a str,
    connect_timeout_seconds: u64,
    max_time_seconds: u64,
}

#[derive(Debug, Deserialize)]
struct CheckRunApiResponse {
    id: u64,
    html_url: String,
}

#[derive(Debug, Deserialize)]
struct ApiErrorBody {
    message: Option<String>,
}

pub(crate) fn run(
    folder: &Path,
    input: &ReportInput,
    config: &CheckRunConfig,
) -> Result<String, CheckRunError> {
    let saved = read_saved_report(input)?;
    let validated_publish = config
        .publish
        .as_ref()
        .map(validate_publish_config)
        .transpose()?;

    let (head_sha, changed_lines) = load_changed_lines(folder, &saved, config)?;
    let plan = saved.check_run_plan(&CheckRunRequestOptions {
        name: &config.name,
        head_sha: &head_sha,
        conclusion_mode: config.conclusion,
        max_annotations: config.max_annotations,
        changed_lines: &changed_lines,
    });

    match validated_publish {
        None => serde_json::to_string_pretty(&plan.as_requests()).map_err(CheckRunError::Serialize),
        Some(publish) => publish_plan(&publish, &config.name, &plan),
    }
}

fn load_changed_lines(
    folder: &Path,
    saved: &codeint_report::SavedReport,
    config: &CheckRunConfig,
) -> Result<(String, BTreeMap<String, Vec<CheckRunLineRange>>), CheckRunError> {
    let repository = Repository::discover(folder)?;
    let base_ref = resolve_base_ref(saved, config)?;
    let explicit_head = config
        .head_sha
        .as_deref()
        .or_else(|| saved.diff_head_commit());
    let (head_sha, target_commit) = resolve_head_sha(&repository, explicit_head)?;
    let (base_snapshot, measured_snapshot, measured_commit) =
        resolve_snapshots(&repository, base_ref, saved.diff_head_commit())?;
    let shifted_paths = compute_shifted_paths(&repository, measured_commit, target_commit)?;
    let raw_changed = measured_snapshot.changed_line_ranges_from(&base_snapshot, &shifted_paths)?;
    Ok((head_sha, convert_changed_lines(raw_changed)))
}

fn resolve_base_ref<'a>(
    saved: &'a codeint_report::SavedReport,
    config: &'a CheckRunConfig,
) -> Result<&'a str, CheckRunError> {
    config
        .base_ref
        .as_deref()
        .or_else(|| saved.diff_base_merge_base())
        .or(config.env_base_ref.as_deref())
        .ok_or(CheckRunError::MissingBaseRef)
}

fn resolve_snapshots(
    repository: &Repository,
    base_ref: &str,
    diff_head_commit: Option<&str>,
) -> Result<(codeint_git::Snapshot, codeint_git::Snapshot, CommitId), CheckRunError> {
    match diff_head_commit {
        Some(diff_commit) => {
            let merge_base = repository.merge_base(base_ref, diff_commit)?;
            let commit_id = repository.resolve(diff_commit)?;
            Ok((
                repository.commit(merge_base)?,
                repository.commit(commit_id)?,
                commit_id,
            ))
        }
        None => {
            let merge_base = repository.merge_base_with_head(base_ref)?;
            let head_commit = repository.resolve("HEAD")?;
            Ok((
                repository.commit(merge_base)?,
                repository.working_tree()?,
                head_commit,
            ))
        }
    }
}

fn convert_changed_lines(
    raw_changed: BTreeMap<String, Vec<codeint_git::LineRange>>,
) -> BTreeMap<String, Vec<CheckRunLineRange>> {
    raw_changed
        .into_iter()
        .map(|(path, ranges)| {
            let converted = ranges
                .into_iter()
                .map(|range| CheckRunLineRange {
                    start: range.start,
                    end: range.end,
                })
                .collect();
            (path, converted)
        })
        .collect()
}

fn resolve_head_sha(
    repository: &Repository,
    explicit: Option<&str>,
) -> Result<(String, Option<CommitId>), CheckRunError> {
    let candidate = explicit.unwrap_or("HEAD");
    if is_commit_sha(candidate) {
        let local_commit = match repository.resolve(candidate) {
            Ok(commit_id) => Some(commit_id),
            Err(GitError::UnknownRef { .. }) => None,
            Err(other) => return Err(CheckRunError::Git(other)),
        };
        return Ok((candidate.to_ascii_lowercase(), local_commit));
    }
    let commit_id = repository.resolve(candidate)?;
    Ok((commit_id.to_string(), Some(commit_id)))
}

fn compute_shifted_paths(
    repository: &Repository,
    measured_commit: CommitId,
    target_commit: Option<CommitId>,
) -> Result<BTreeSet<String>, CheckRunError> {
    let Some(target) = target_commit else {
        return Ok(BTreeSet::new());
    };
    if target == measured_commit {
        return Ok(BTreeSet::new());
    }
    let measured_snapshot = repository.commit(measured_commit)?;
    let target_snapshot = repository.commit(target)?;
    let changed = measured_snapshot.changed_files_from(&target_snapshot)?;
    Ok(changed
        .into_iter()
        .map(|path| path.as_str().to_owned())
        .collect())
}

fn is_commit_sha(value: &str) -> bool {
    (value.len() == 40 || value.len() == 64) && value.bytes().all(|byte| byte.is_ascii_hexdigit())
}

fn validate_publish_config(
    publish: &CheckRunPublishConfig,
) -> Result<ValidatedPublishConfig<'_>, CheckRunError> {
    let token = publish
        .token
        .as_deref()
        .filter(|value| !value.is_empty())
        .ok_or(CheckRunError::MissingToken)?;
    if token.bytes().any(|byte| byte.is_ascii_control()) {
        return Err(CheckRunError::InvalidToken);
    }
    let repository = publish
        .repository
        .as_deref()
        .filter(|value| !value.is_empty())
        .ok_or(CheckRunError::MissingRepository)?;
    if !is_valid_repository(repository) {
        return Err(CheckRunError::InvalidRepository {
            repository: repository.to_owned(),
        });
    }
    if !is_allowed_api_url(&publish.api_url) {
        return Err(CheckRunError::InsecureApiUrl {
            url: publish.api_url.clone(),
        });
    }
    Ok(ValidatedPublishConfig {
        repository,
        api_url: &publish.api_url,
        token,
        connect_timeout_seconds: publish.connect_timeout_seconds,
        max_time_seconds: publish.max_time_seconds,
    })
}

fn is_valid_repository(repository: &str) -> bool {
    let Some((owner, name)) = repository.split_once('/') else {
        return false;
    };
    if name.contains('/') {
        return false;
    }
    is_valid_repo_segment(owner) && is_valid_repo_segment(name)
}

fn is_valid_repo_segment(segment: &str) -> bool {
    !segment.is_empty()
        && segment != "."
        && segment != ".."
        && segment
            .bytes()
            .all(|byte| byte.is_ascii_alphanumeric() || matches!(byte, b'.' | b'_' | b'-'))
}

fn is_allowed_api_url(url: &str) -> bool {
    if url.contains(['?', '#', '\\'])
        || url
            .bytes()
            .any(|byte| byte.is_ascii_control() || byte.is_ascii_whitespace())
    {
        return false;
    }
    if let Some(rest) = url.strip_prefix("https://") {
        let authority = rest.split('/').next().unwrap_or("");
        return !authority.is_empty() && !authority.contains('@');
    }
    if let Some(rest) = url.strip_prefix("http://") {
        let authority = rest.split('/').next().unwrap_or("");
        if authority.contains('@') {
            return false;
        }
        return is_loopback_authority(authority);
    }
    false
}

fn is_loopback_authority(authority: &str) -> bool {
    if let Some(rest) = authority.strip_prefix("[::1]") {
        return match rest {
            "" => true,
            _ => rest.strip_prefix(':').is_some_and(is_valid_port_digits),
        };
    }
    let (host, port) = match authority.split_once(':') {
        Some((h, p)) => (h, Some(p)),
        None => (authority, None),
    };
    matches!(host, "127.0.0.1" | "localhost") && port.is_none_or(is_valid_port_digits)
}

fn is_valid_port_digits(digits: &str) -> bool {
    !digits.is_empty() && digits.bytes().all(|byte| byte.is_ascii_digit())
}

fn publish_plan(
    publish: &ValidatedPublishConfig<'_>,
    name: &str,
    plan: &CheckRunPlan,
) -> Result<String, CheckRunError> {
    let create_url = format!(
        "{}/repos/{}/check-runs",
        publish.api_url, publish.repository
    );
    let created = send_json_request(publish, HttpMethod::Post, &create_url, &plan.create)?;

    let update_url = format!(
        "{}/repos/{}/check-runs/{}",
        publish.api_url, publish.repository, created.id
    );
    for update in &plan.updates {
        if let Err(error) = send_json_request(publish, HttpMethod::Patch, &update_url, update) {
            complete_failed_check_run(publish, &update_url, created.id, plan);
            return Err(error);
        }
    }

    Ok(format!(
        "Published check run \"{name}\" ({}): {}",
        plan.title(),
        created.html_url
    ))
}

fn complete_failed_check_run(
    publish: &ValidatedPublishConfig<'_>,
    update_url: &str,
    check_run_id: u64,
    plan: &CheckRunPlan,
) {
    let body = UpdateCheckRunBody {
        status: Some(CheckRunStatus::Completed),
        conclusion: Some(plan.final_conclusion),
        output: CheckRunOutput {
            title: plan.title().to_owned(),
            summary: plan.summary().to_owned(),
            annotations: Vec::new(),
        },
    };
    if let Err(error) = send_json_request(publish, HttpMethod::Patch, update_url, &body) {
        eprintln!(
            "codeint: failed to mark check run {check_run_id} completed after error: {error}"
        );
    }
}

fn send_json_request<T: Serialize>(
    publish: &ValidatedPublishConfig<'_>,
    method: HttpMethod,
    url: &str,
    body: &T,
) -> Result<CheckRunApiResponse, CheckRunError> {
    let temp_file = write_payload_file(body)?;
    let args = build_curl_args(publish, method, url, temp_file.path());
    let output = invoke_curl(&args, publish.token)?;
    parse_curl_response(method, &output)
}

fn write_payload_file<T: Serialize>(body: &T) -> Result<NamedTempFile, CheckRunError> {
    let payload = serde_json::to_vec(body).map_err(CheckRunError::Serialize)?;
    let mut temp_file = NamedTempFile::new().map_err(CheckRunError::TempFile)?;
    temp_file
        .write_all(&payload)
        .and_then(|()| temp_file.flush())
        .map_err(CheckRunError::TempFile)?;
    Ok(temp_file)
}

fn invoke_curl(args: &[OsString], token: &str) -> Result<std::process::Output, CheckRunError> {
    let mut child = Command::new("curl")
        .args(args)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .map_err(CheckRunError::CurlSpawn)?;

    if let Some(mut stdin) = child.stdin.take() {
        let auth_config = build_curl_auth_config(token);
        stdin
            .write_all(auth_config.as_bytes())
            .map_err(CheckRunError::CurlWrite)?;
    }

    child.wait_with_output().map_err(CheckRunError::CurlSpawn)
}

fn parse_curl_response(
    method: HttpMethod,
    output: &std::process::Output,
) -> Result<CheckRunApiResponse, CheckRunError> {
    if !output.status.success() {
        let stderr = String::from_utf8_lossy(&output.stderr).trim().to_owned();
        let detail = if stderr.is_empty() {
            format!("exit status {}", output.status)
        } else {
            stderr
        };
        return Err(CheckRunError::CurlFailed { method, detail });
    }

    let raw_stdout = String::from_utf8_lossy(&output.stdout);
    let (response_body, status_text) = raw_stdout
        .rsplit_once('\n')
        .unwrap_or(("", raw_stdout.as_ref()));
    let status: u16 = status_text
        .trim()
        .parse()
        .map_err(|_| CheckRunError::CurlFailed {
            method,
            detail: format!("unexpected HTTP status line {status_text:?}"),
        })?;
    if !(200..300).contains(&status) {
        let detail = extract_api_error_detail(response_body);
        return Err(CheckRunError::ApiStatus {
            status,
            method,
            detail,
        });
    }
    serde_json::from_str(response_body).map_err(CheckRunError::InvalidResponse)
}

fn build_curl_args(
    publish: &ValidatedPublishConfig<'_>,
    method: HttpMethod,
    url: &str,
    body_path: &Path,
) -> Vec<OsString> {
    let mut args = vec![
        OsString::from("--silent"),
        OsString::from("--show-error"),
        OsString::from("--connect-timeout"),
        OsString::from(publish.connect_timeout_seconds.to_string()),
        OsString::from("--max-time"),
        OsString::from(publish.max_time_seconds.to_string()),
    ];
    if url.starts_with("https://") {
        args.extend([
            OsString::from("--proto"),
            OsString::from("=https"),
            OsString::from("--tlsv1.2"),
            OsString::from("--proto-redir"),
            OsString::from("=https"),
        ]);
    } else {
        args.extend([
            OsString::from("--proto"),
            OsString::from("=http"),
            OsString::from("--proto-redir"),
            OsString::from("=http"),
        ]);
    }
    let mut data_arg = OsString::from("@");
    data_arg.push(body_path.as_os_str());
    args.extend([
        OsString::from("-X"),
        OsString::from(method.as_str()),
        OsString::from("-H"),
        OsString::from("Accept: application/vnd.github+json"),
        OsString::from("-H"),
        OsString::from("Content-Type: application/json"),
        OsString::from("-H"),
        OsString::from("User-Agent: codeint"),
        OsString::from("-H"),
        OsString::from("X-GitHub-Api-Version: 2022-11-28"),
        OsString::from("--config"),
        OsString::from("-"),
        OsString::from("--data-binary"),
        data_arg,
        OsString::from("--write-out"),
        OsString::from("\n%{http_code}"),
        OsString::from("--"),
        OsString::from(url),
    ]);
    args
}

fn build_curl_auth_config(token: &str) -> String {
    let escaped = token.replace('\\', "\\\\").replace('"', "\\\"");
    format!("header = \"Authorization: Bearer {escaped}\"\n")
}

fn extract_api_error_detail(body: &str) -> String {
    if let Ok(parsed) = serde_json::from_str::<ApiErrorBody>(body)
        && let Some(message) = parsed.message
        && !message.trim().is_empty()
    {
        return message;
    }
    let trimmed = body.trim();
    if trimmed.is_empty() {
        "empty response body".to_owned()
    } else {
        trimmed
            .chars()
            .take(CHECK_RUN_API_ERROR_MAX_CHARS)
            .collect()
    }
}
