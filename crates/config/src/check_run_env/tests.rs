use std::collections::HashMap;

use super::resolve;

fn lookup(entries: &[(&str, &str)]) -> impl Fn(&str) -> Option<String> {
    let map: HashMap<String, String> = entries
        .iter()
        .map(|(k, v)| ((*k).to_owned(), (*v).to_owned()))
        .collect();
    move |key| map.get(key).cloned()
}

#[test]
fn prefers_github_token_over_gh_token_and_redacts_debug_output() {
    let resolved = resolve(
        None,
        None,
        lookup(&[
            ("GITHUB_TOKEN", "ghs_primary"),
            ("GH_TOKEN", "ghp_secondary"),
            ("GITHUB_REPOSITORY", "acme/app"),
            ("GITHUB_API_URL", "https://ghe.example.test/api/v3/"),
            ("GITHUB_SHA", "abcdef1234567890"),
            ("GITHUB_BASE_REF", "main"),
        ]),
    );

    assert_eq!(resolved.publish.token.as_deref(), Some("ghs_primary"));
    assert_eq!(resolved.publish.repository.as_deref(), Some("acme/app"));
    assert_eq!(resolved.publish.api_url, "https://ghe.example.test/api/v3");
    assert_eq!(resolved.head_sha.as_deref(), Some("abcdef1234567890"));
    assert_eq!(resolved.env_base_ref.as_deref(), Some("origin/main"));

    let debug_text = format!("{:?}", resolved.publish);
    assert!(!debug_text.contains("ghs_primary"));
    assert!(debug_text.contains("[REDACTED]"));
}

#[test]
fn falls_back_to_gh_token_and_explicit_arguments_override_environment() {
    let resolved = resolve(
        Some("11112222".to_owned()),
        Some("org/override".to_owned()),
        lookup(&[
            ("GITHUB_TOKEN", "   "),
            ("GH_TOKEN", "ghp_fallback"),
            ("GITHUB_REPOSITORY", "org/from-env"),
            ("GITHUB_SHA", "99998888"),
            ("GITHUB_BASE_REF", "origin/develop"),
        ]),
    );

    assert_eq!(resolved.publish.token.as_deref(), Some("ghp_fallback"));
    assert_eq!(resolved.publish.repository.as_deref(), Some("org/override"));
    assert_eq!(resolved.publish.api_url, "https://api.github.com");
    assert_eq!(resolved.head_sha.as_deref(), Some("11112222"));
    assert_eq!(resolved.env_base_ref.as_deref(), Some("origin/develop"));
}
