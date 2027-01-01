use std::error::Error;
use std::ffi::OsString;
use std::path::Path;

use codeint_config::{
    DEFAULT_UPDATE_CONNECT_TIMEOUT_SECONDS, DEFAULT_UPDATE_DOWNLOAD_MAX_TIME_SECONDS,
    DEFAULT_UPDATE_METADATA_MAX_TIME_SECONDS, RewrittenSchemaForm, Sha256Digest,
};

use super::{
    UpdateError, build_curl_download_args, build_curl_text_args, constant_time_equal,
    create_stage_dir, extract_tag_name, format_schema_sync_notice, validate_release_tag,
    validate_requested_version, verify_extracted_binary, verify_sha256_bytes,
};

fn as_strings(args: &[OsString]) -> Vec<String> {
    args.iter()
        .map(|arg| arg.to_string_lossy().into_owned())
        .collect()
}

fn has_flag_pair(args: &[String], flag: &str, value: &str) -> bool {
    args.windows(2)
        .any(|pair| pair[0] == flag && pair[1] == value)
}

fn assert_rejects_release_tag(invalid_tag: &str) {
    assert!(
        matches!(
            validate_release_tag(invalid_tag),
            Err(UpdateError::LatestRelease { .. })
        ),
        "expected {invalid_tag:?} to be rejected"
    );
    let payload = serde_json::json!({ "tag_name": invalid_tag }).to_string();
    assert!(
        matches!(
            extract_tag_name(&payload),
            Err(UpdateError::LatestRelease { .. })
        ),
        "expected JSON tag_name {invalid_tag:?} to fail as LatestRelease"
    );
}

#[test]
fn build_curl_text_args_enforces_https_tls12_timeouts_and_url_terminator() {
    let url = "-https://example.invalid/releases/latest";
    let args = as_strings(&build_curl_text_args(url));
    let connect_timeout = DEFAULT_UPDATE_CONNECT_TIMEOUT_SECONDS.to_string();
    let metadata_max_time = DEFAULT_UPDATE_METADATA_MAX_TIME_SECONDS.to_string();

    assert!(has_flag_pair(&args, "--proto", "=https"));
    assert!(args.iter().any(|arg| arg == "--tlsv1.2"));
    assert!(has_flag_pair(&args, "--proto-redir", "=https"));
    assert!(has_flag_pair(&args, "--connect-timeout", &connect_timeout));
    assert!(has_flag_pair(&args, "--max-time", &metadata_max_time));
    assert_eq!(args[args.len() - 2], "--");
    assert_eq!(args[args.len() - 1], url);
}

#[test]
fn build_curl_download_args_enforces_https_tls12_timeouts_and_url_terminator() {
    let url = "https://github.com/avidianity/codeint/releases/download/v1.0.0/codeint.tar.gz";
    let dest = Path::new("/tmp/codeint.tar.gz");
    let args = as_strings(&build_curl_download_args(url, dest));
    let connect_timeout = DEFAULT_UPDATE_CONNECT_TIMEOUT_SECONDS.to_string();
    let download_max_time = DEFAULT_UPDATE_DOWNLOAD_MAX_TIME_SECONDS.to_string();

    assert!(has_flag_pair(&args, "--proto", "=https"));
    assert!(args.iter().any(|arg| arg == "--tlsv1.2"));
    assert!(has_flag_pair(&args, "--proto-redir", "=https"));
    assert!(has_flag_pair(&args, "--connect-timeout", &connect_timeout));
    assert!(has_flag_pair(&args, "--max-time", &download_max_time));
    assert!(has_flag_pair(&args, "--output", "/tmp/codeint.tar.gz"));
    assert_eq!(args[args.len() - 2], "--");
    assert_eq!(args[args.len() - 1], url);
}

#[test]
fn extract_tag_name_parses_semver_json_and_rejects_malformed_or_traversal_tags() {
    let with_body_decoy =
        r#"{"body":"mentions \"tag_name\": \"v0.0.1\"","tag_name":"1.2.3","draft":false}"#;
    assert_eq!(
        extract_tag_name(with_body_decoy).expect("valid release json"),
        "v1.2.3"
    );
    assert_eq!(
        extract_tag_name(r#"{"tag_name":"v1.2.3-rc.1"}"#).expect("valid prerelease tag"),
        "v1.2.3-rc.1"
    );

    for malformed in [
        r#"{"tag_name":"v1.2.3""#,
        r#"{"name":"v1.2.3"}"#,
        r#"{"tag_name":123}"#,
    ] {
        let error = extract_tag_name(malformed).expect_err("malformed json must fail");
        assert!(matches!(error, UpdateError::LatestReleaseJson(_)));
        assert!(error.source().is_some());
    }

    for invalid_tag in [
        "",
        "   ",
        "v",
        "vv1.2.3",
        "v1.2",
        "v1.2.3.4",
        "v01.2.3",
        "v1.2.3-",
        "v1.2.3-rc..1",
        "v1.2.3-.rc",
        "v1.2.3-rc.",
        "v1/../../../../attacker/repo/releases/download/v1",
        "v1.2.3/../v0.0.1",
        "v1.2.3\\evil",
        "v1.2.3?token=abc",
        "v1.2.3#fragment",
        "v1.2.3 extra",
    ] {
        assert_rejects_release_tag(invalid_tag);
    }
}

#[test]
fn validate_release_tag_enforces_semver_prerelease_leading_zero_rules() {
    for valid_tag in ["v1.2.3-0", "v1.2.3-0a", "v1.2.3-rc.1", "v1.2.3-alpha.01a"] {
        assert_eq!(
            validate_release_tag(valid_tag).expect("valid SemVer prerelease tag"),
            valid_tag
        );
        let payload = serde_json::json!({ "tag_name": valid_tag }).to_string();
        assert_eq!(
            extract_tag_name(&payload).expect("valid SemVer prerelease tag in JSON"),
            valid_tag
        );
    }

    for invalid_tag in ["v1.2.3-01", "v1.2.3-rc.007", "v1.2.3-00"] {
        assert_rejects_release_tag(invalid_tag);
    }
}

#[test]
fn validate_requested_version_returns_invalid_version_error_for_malformed_input() {
    assert_eq!(
        validate_requested_version("1.2.3").expect("valid version"),
        "v1.2.3"
    );
    assert_eq!(
        validate_requested_version("v1.2.3-0a").expect("valid prerelease"),
        "v1.2.3-0a"
    );

    for bad in ["../../x", "v1.0.0-01", "v1.2.3-rc.007", ""] {
        let error =
            validate_requested_version(bad).expect_err("malformed --version must be rejected");
        assert!(
            matches!(error, UpdateError::InvalidVersion { .. }),
            "expected InvalidVersion for {bad:?}, got {error:?}"
        );
        let rendered = error.to_string();
        assert!(rendered.contains("--version"), "{rendered}");
        assert!(!rendered.to_ascii_lowercase().contains("latest release"));
    }
}

#[test]
fn verify_sha256_bytes_accepts_matching_digest_and_rejects_mismatch_or_malformed_hex() {
    let expected_abc = "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad";

    verify_sha256_bytes(b"abc", "codeint.tar.gz", expected_abc).expect("matching lowercase digest");
    verify_sha256_bytes(b"abc", "codeint.tar.gz", &expected_abc.to_ascii_uppercase())
        .expect("matching uppercase digest");

    let wrong_digest = "0000000000000000000000000000000000000000000000000000000000000000";
    assert!(matches!(
        verify_sha256_bytes(b"abc", "codeint.tar.gz", wrong_digest),
        Err(UpdateError::ChecksumMismatch { .. })
    ));
    assert!(matches!(
        verify_sha256_bytes(b"abc", "codeint.tar.gz", "not-a-sha256"),
        Err(UpdateError::ChecksumMismatch { .. })
    ));
}

#[test]
fn constant_time_equal_compares_parsed_sha256_digests() {
    let hex = "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad";
    let digest = Sha256Digest::parse_hex(hex).expect("valid 64-char hex");
    assert!(constant_time_equal(digest.as_bytes(), digest.as_bytes()));

    let mut flipped = *digest.as_bytes();
    flipped[31] ^= 0x01;
    assert!(!constant_time_equal(digest.as_bytes(), &flipped));
}

#[test]
fn format_schema_sync_notice_matches_each_rewritten_schema_form() {
    let url =
        "https://raw.githubusercontent.com/avidianity/codeint/v1.0.0/schema/codeint.schema.json";

    assert_eq!(
        format_schema_sync_notice(RewrittenSchemaForm::JsonKey, Path::new("codeint.json"), url),
        format!("Updated $schema in codeint.json to {url}")
    );
    assert_eq!(
        format_schema_sync_notice(
            RewrittenSchemaForm::TomlDirective,
            Path::new("codeint.toml"),
            url
        ),
        format!("Updated #:schema directive in codeint.toml to {url}")
    );
    assert_eq!(
        format_schema_sync_notice(RewrittenSchemaForm::TomlKey, Path::new("codeint.toml"), url),
        format!("Updated $schema in codeint.toml to {url}")
    );
    assert_eq!(
        format_schema_sync_notice(
            RewrittenSchemaForm::TomlDirectiveAndKey,
            Path::new("codeint.toml"),
            url
        ),
        format!("Updated #:schema directive and $schema in codeint.toml to {url}")
    );
    assert_eq!(
        format_schema_sync_notice(
            RewrittenSchemaForm::YamlDirective,
            Path::new("codeint.yaml"),
            url
        ),
        format!("Updated # yaml-language-server: $schema= directive in codeint.yaml to {url}")
    );
    assert_eq!(
        format_schema_sync_notice(
            RewrittenSchemaForm::YamlKey,
            Path::new(".codeint/config.yml"),
            url
        ),
        format!("Updated $schema in .codeint/config.yml to {url}")
    );
    assert_eq!(
        format_schema_sync_notice(
            RewrittenSchemaForm::YamlDirectiveAndKey,
            Path::new("codeint.yaml"),
            url
        ),
        format!(
            "Updated # yaml-language-server: $schema= directive and $schema in codeint.yaml to {url}"
        )
    );
}

#[test]
fn zip_extract_command_passes_paths_as_env_data_not_command_text() {
    let archive = std::path::Path::new(r"C:\tmp\release with spaces\$(whoami);'a'.zip");
    let destination = std::path::Path::new(r"C:\tmp\dest with spaces\$(calc);'b'");
    let command = super::zip_extract_command(archive, destination);

    let args: Vec<&std::ffi::OsStr> = command.get_args().collect();
    assert!(
        !args
            .iter()
            .any(|arg| *arg == archive.as_os_str() || *arg == destination.as_os_str()),
        "archive and destination paths must not be passed as PowerShell -Command arguments: {args:?}"
    );
    let envs: Vec<(&std::ffi::OsStr, Option<&std::ffi::OsStr>)> = command.get_envs().collect();
    assert!(
        envs.iter().any(|(key, val)| {
            *key == std::ffi::OsStr::new("CODEINT_ARCHIVE_PATH")
                && *val == Some(archive.as_os_str())
        }),
        "archive path must be passed via CODEINT_ARCHIVE_PATH env var: {envs:?}"
    );
    assert!(
        envs.iter().any(|(key, val)| {
            *key == std::ffi::OsStr::new("CODEINT_EXTRACT_DEST")
                && *val == Some(destination.as_os_str())
        }),
        "destination path must be passed via CODEINT_EXTRACT_DEST env var: {envs:?}"
    );
}

#[test]
fn create_stage_dir_creates_unique_private_randomized_dirs_without_clobbering_pid_path() {
    let parent = tempfile::tempdir().expect("create parent dir");
    let exe_path = parent.path().join("codeint");
    let predictable = parent
        .path()
        .join(format!(".codeint-update-{}", std::process::id()));
    std::fs::write(&predictable, b"keep-me").expect("create decoy at predictable pid path");

    let first = create_stage_dir(&exe_path).expect("create first stage dir");
    let second = create_stage_dir(&exe_path).expect("create second stage dir");
    let first_path = AsRef::<Path>::as_ref(&first).to_path_buf();
    let second_path = AsRef::<Path>::as_ref(&second).to_path_buf();

    assert_eq!(first_path.parent(), Some(parent.path()));
    assert_eq!(second_path.parent(), Some(parent.path()));
    assert_ne!(
        first_path, predictable,
        "stage dir must not use predictable pid path"
    );
    assert_ne!(
        second_path, predictable,
        "stage dir must not use predictable pid path"
    );
    assert_ne!(
        first_path, second_path,
        "each staging dir must have a unique randomized name"
    );
    assert!(
        first_path
            .file_name()
            .and_then(|name| name.to_str())
            .is_some_and(|name| name.starts_with(".codeint-update-")),
        "unexpected stage dir name: {}",
        first_path.display()
    );
    assert_eq!(
        std::fs::read(&predictable).expect("decoy at predictable pid path must remain intact"),
        b"keep-me"
    );

    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let mode = std::fs::symlink_metadata(&first_path)
            .expect("stat stage dir")
            .permissions()
            .mode()
            & 0o777;
        assert_eq!(mode, 0o700, "stage dir must be owner-only 0o700");
    }

    drop(first);
    assert!(
        !first_path.exists(),
        "dropping stage dir must clean it up automatically"
    );
    drop(second);
    assert!(
        !second_path.exists(),
        "dropping second stage dir must clean it up automatically"
    );
}

#[test]
fn verify_extracted_binary_accepts_regular_file_and_rejects_missing_dir_or_symlink() {
    let dir = tempfile::tempdir().expect("create extract dir");

    let missing = dir.path().join("missing");
    assert!(matches!(
        verify_extracted_binary(&missing, "codeint"),
        Err(UpdateError::Extract { detail }) if detail.contains("did not contain codeint")
    ));

    let regular = dir.path().join("codeint");
    std::fs::write(&regular, b"binary").expect("write regular binary");
    verify_extracted_binary(&regular, "codeint").expect("regular file must pass");

    let sub_dir = dir.path().join("dir-as-bin");
    std::fs::create_dir(&sub_dir).expect("create dir");
    assert!(matches!(
        verify_extracted_binary(&sub_dir, "codeint"),
        Err(UpdateError::Extract { detail }) if detail.contains("regular file")
    ));

    #[cfg(unix)]
    {
        use std::os::unix::fs::symlink;
        let link_to_file = dir.path().join("link-to-file");
        symlink(&regular, &link_to_file).expect("create symlink to regular file");
        assert!(matches!(
            verify_extracted_binary(&link_to_file, "codeint"),
            Err(UpdateError::Extract { detail }) if detail.contains("symbolic link")
        ));

        let dangling = dir.path().join("dangling");
        symlink(dir.path().join("does-not-exist"), &dangling).expect("create dangling symlink");
        assert!(matches!(
            verify_extracted_binary(&dangling, "codeint"),
            Err(UpdateError::Extract { detail }) if detail.contains("symbolic link")
        ));
    }
}
