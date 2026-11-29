use std::path::Path;

use codeint_config::CheckRunPublishConfig;

use super::{
    HttpMethod, build_curl_args, build_curl_auth_config, is_allowed_api_url, is_valid_repository,
    validate_publish_config,
};

#[test]
fn validates_repository_and_api_url_strictly() {
    assert!(is_valid_repository("avidianity/codeint"));
    assert!(is_valid_repository("my-org_1/repo.name"));
    assert!(!is_valid_repository("missing-slash"));
    assert!(!is_valid_repository("a/b/c"));
    assert!(!is_valid_repository("../escape"));
    assert!(!is_valid_repository("owner/.."));

    assert!(is_allowed_api_url("https://api.github.com"));
    assert!(is_allowed_api_url("https://ghe.internal/api/v3"));
    assert!(is_allowed_api_url("http://127.0.0.1:8080"));
    assert!(is_allowed_api_url("http://localhost:9000"));
    assert!(is_allowed_api_url("http://[::1]:9000"));
    assert!(!is_allowed_api_url("http://api.github.com"));
    assert!(!is_allowed_api_url("http://127.0.0.1.evil.test"));
    assert!(!is_allowed_api_url("http://127.0.0.1:80@evil.test"));
    assert!(!is_allowed_api_url("http://localhost:80@evil.test"));
    assert!(!is_allowed_api_url("http://[::1]:80@evil.test"));
    assert!(!is_allowed_api_url("http://[::1].evil.test"));
    assert!(!is_allowed_api_url("http://[::1]evil.test"));
    assert!(!is_allowed_api_url("https:// "));
    assert!(!is_allowed_api_url("https://evil.test\\path"));
    assert!(!is_allowed_api_url("https://user:pass@api.github.com"));
    assert!(!is_allowed_api_url("http://127.0.0.1:abc"));
    assert!(!is_allowed_api_url("file:///etc/passwd"));
}

#[test]
fn rejects_control_characters_in_token_and_never_puts_token_in_curl_args() {
    for bad_token in ["bad\ntoken", "bad\x07token", "bad\ttoken"] {
        let invalid = CheckRunPublishConfig::new(
            Some("acme/demo".to_owned()),
            "https://api.github.com".to_owned(),
            Some(bad_token.to_owned()),
        );
        assert!(validate_publish_config(&invalid).is_err());
    }

    let valid = CheckRunPublishConfig::new(
        Some("acme/demo".to_owned()),
        "https://api.github.com".to_owned(),
        Some("ghs_super_secret".to_owned()),
    );
    let validated = validate_publish_config(&valid).expect("valid config");

    let args = build_curl_args(
        &validated,
        HttpMethod::Post,
        "https://api.github.com/repos/acme/demo/check-runs",
        Path::new("/tmp/body.json"),
    );
    assert!(
        args.iter()
            .all(|arg| !arg.to_string_lossy().contains("ghs_super_secret"))
    );
    assert!(args.iter().any(|arg| arg == "--config"));
    assert_eq!(
        build_curl_auth_config("ghs_super_secret"),
        "header = \"Authorization: Bearer ghs_super_secret\"\n"
    );
}
