use crate::command::{CheckRunPublishConfig, DEFAULT_GITHUB_API_URL};

#[cfg(test)]
mod tests;

const GITHUB_TOKEN_VAR: &str = "GITHUB_TOKEN";
const GH_TOKEN_VAR: &str = "GH_TOKEN";
const GITHUB_REPOSITORY_VAR: &str = "GITHUB_REPOSITORY";
const GITHUB_API_URL_VAR: &str = "GITHUB_API_URL";
const GITHUB_SHA_VAR: &str = "GITHUB_SHA";
const GITHUB_BASE_REF_VAR: &str = "GITHUB_BASE_REF";

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct ResolvedCheckRunEnvironment {
    pub(crate) env_base_ref: Option<String>,
    pub(crate) head_sha: Option<String>,
    pub(crate) publish: CheckRunPublishConfig,
}

pub(crate) fn from_process(
    explicit_head_sha: Option<String>,
    explicit_repository: Option<String>,
) -> ResolvedCheckRunEnvironment {
    resolve(explicit_head_sha, explicit_repository, |name| {
        std::env::var(name).ok()
    })
}

pub(crate) fn resolve(
    explicit_head_sha: Option<String>,
    explicit_repository: Option<String>,
    read_env: impl Fn(&str) -> Option<String>,
) -> ResolvedCheckRunEnvironment {
    let token = non_empty(read_env(GITHUB_TOKEN_VAR)).or_else(|| non_empty(read_env(GH_TOKEN_VAR)));
    let repository =
        non_empty(explicit_repository).or_else(|| non_empty(read_env(GITHUB_REPOSITORY_VAR)));
    let api_url = non_empty(read_env(GITHUB_API_URL_VAR))
        .map(|url| url.trim_end_matches('/').to_owned())
        .filter(|url| !url.is_empty())
        .unwrap_or_else(|| DEFAULT_GITHUB_API_URL.to_owned());
    let head_sha = non_empty(explicit_head_sha).or_else(|| non_empty(read_env(GITHUB_SHA_VAR)));
    let env_base_ref = non_empty(read_env(GITHUB_BASE_REF_VAR)).map(|branch| {
        if branch.starts_with("origin/") {
            branch
        } else {
            format!("origin/{branch}")
        }
    });
    ResolvedCheckRunEnvironment {
        env_base_ref,
        head_sha,
        publish: CheckRunPublishConfig::new(repository, api_url, token),
    }
}

fn non_empty(value: Option<String>) -> Option<String> {
    value
        .map(|text| text.trim().to_owned())
        .filter(|text| !text.is_empty())
}
