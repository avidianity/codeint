use std::fs;
use std::io::ErrorKind;
use std::path::{Path, PathBuf};
use std::process::{Command, Output};
use std::thread;
use std::time::Duration;

use tempfile::TempDir;

fn run_exe(exe: &Path, args: &[&str], release_base: Option<&Path>) -> Output {
    run_exe_in_dir(exe, exe.parent(), args, release_base)
}

fn run_exe_in_dir(
    exe: &Path,
    working_dir: Option<&Path>,
    args: &[&str],
    release_base: Option<&Path>,
) -> Output {
    for attempt in 0..20 {
        let mut command = Command::new(exe);
        crate::common::isolate_codeint_cache(&mut command);
        command.args(args);
        if let Some(dir) = working_dir {
            command.current_dir(dir);
        }
        if let Some(base) = release_base {
            command.env("CODEINT_RELEASE_BASE_URL", base);
        }
        match command.output() {
            Ok(output) => return output,
            Err(error) if error.kind() == ErrorKind::ExecutableFileBusy && attempt < 19 => {
                thread::sleep(Duration::from_millis(10));
            }
            Err(error) => panic!("run: {error:?}"),
        }
    }
    unreachable!()
}

fn host_archive_name() -> &'static str {
    #[cfg(all(target_os = "macos", target_arch = "aarch64"))]
    return "codeint-aarch64-apple-darwin.tar.gz";
    #[cfg(all(target_os = "macos", target_arch = "x86_64"))]
    return "codeint-x86_64-apple-darwin.tar.gz";
    #[cfg(all(target_os = "linux", target_arch = "x86_64"))]
    return "codeint-x86_64-unknown-linux-musl.tar.gz";
    #[cfg(all(target_os = "linux", target_arch = "aarch64"))]
    return "codeint-aarch64-unknown-linux-musl.tar.gz";
    #[cfg(all(target_os = "windows", target_arch = "x86_64"))]
    return "codeint-x86_64-pc-windows-msvc.zip";
    #[cfg(all(target_os = "windows", target_arch = "aarch64"))]
    return "codeint-aarch64-pc-windows-msvc.zip";
}

fn stage_release_archive(release_dir: &Path, payload: &[u8]) -> String {
    let bin_name = if cfg!(windows) {
        "codeint.exe"
    } else {
        "codeint"
    };
    let payload_dir = release_dir.join("payload");
    fs::create_dir_all(&payload_dir).expect("payload dir");
    let bin_path = payload_dir.join(bin_name);
    fs::write(&bin_path, payload).expect("write payload");
    let archive_name = host_archive_name();
    let archive_path = release_dir.join(archive_name);

    #[cfg(windows)]
    {
        let status = Command::new("powershell")
            .args([
                "-NoProfile",
                "-NonInteractive",
                "-Command",
                "$ErrorActionPreference = 'Stop'; Compress-Archive -LiteralPath $env:CODEINT_SOURCE_PATH -DestinationPath $env:CODEINT_ARCHIVE_PATH -Force",
            ])
            .env("CODEINT_SOURCE_PATH", &bin_path)
            .env("CODEINT_ARCHIVE_PATH", &archive_path)
            .status()
            .expect("compress archive");
        assert!(status.success());
        let output = Command::new("powershell")
            .args([
                "-NoProfile",
                "-NonInteractive",
                "-Command",
                "$ErrorActionPreference = 'Stop'; (Get-FileHash -Algorithm SHA256 -LiteralPath $env:CODEINT_ARCHIVE_PATH).Hash.ToLowerInvariant()",
            ])
            .env("CODEINT_ARCHIVE_PATH", &archive_path)
            .output()
            .expect("hash");
        String::from_utf8_lossy(&output.stdout).trim().to_owned()
    }
    #[cfg(not(windows))]
    {
        let status = Command::new("tar")
            .arg("-C")
            .arg(&payload_dir)
            .arg("-czf")
            .arg(&archive_path)
            .arg(bin_name)
            .status()
            .expect("tar");
        assert!(status.success());
        let output = Command::new("sha256sum")
            .arg(&archive_path)
            .output()
            .or_else(|_| {
                Command::new("shasum")
                    .args(["-a", "256"])
                    .arg(&archive_path)
                    .output()
            })
            .expect("sha256");
        String::from_utf8_lossy(&output.stdout)
            .split_whitespace()
            .next()
            .expect("digest")
            .to_ascii_lowercase()
    }
}

fn copy_codeint_to(dir: &Path) -> PathBuf {
    let bin_name = if cfg!(windows) {
        "codeint.exe"
    } else {
        "codeint"
    };
    let dest = dir.join(bin_name);
    crate::common::place_codeint_executable(&dest);
    dest
}

fn setup_install_and_release_dirs() -> (TempDir, PathBuf, PathBuf) {
    let temp = TempDir::new().expect("temp");
    let install_dir = temp.path().join("bin");
    let release_dir = temp.path().join("release");
    fs::create_dir_all(&install_dir).expect("install dir");
    fs::create_dir_all(&release_dir).expect("release dir");
    let exe = copy_codeint_to(&install_dir);
    (temp, exe, release_dir)
}

#[test]
fn update_check_reports_up_to_date_and_available_update_without_modifying_binary() {
    let (_temp, exe, release_dir) = setup_install_and_release_dirs();
    let before_len = fs::metadata(&exe).expect("meta").len();

    fs::write(
        release_dir.join("LATEST"),
        format!("v{}\n", env!("CARGO_PKG_VERSION")),
    )
    .expect("latest");
    let up_to_date = run_exe(&exe, &["update", "--check"], Some(&release_dir));
    assert!(up_to_date.status.success(), "{up_to_date:?}");
    assert!(
        String::from_utf8_lossy(&up_to_date.stdout).contains("already up to date"),
        "{}",
        String::from_utf8_lossy(&up_to_date.stdout)
    );

    fs::write(release_dir.join("LATEST"), "v9.9.9\n").expect("latest");
    let available = run_exe(&exe, &["update", "--check"], Some(&release_dir));
    assert!(available.status.success(), "{available:?}");
    assert!(
        String::from_utf8_lossy(&available.stdout).contains("Update available"),
        "{}",
        String::from_utf8_lossy(&available.stdout)
    );
    assert_eq!(fs::metadata(&exe).expect("meta").len(), before_len);
}

#[test]
fn update_verifies_checksum_and_replaces_standalone_binary_in_place() {
    let (_temp, exe, release_dir) = setup_install_and_release_dirs();
    let new_payload = b"#!/bin/sh\necho updated-codeint\n";
    let digest = stage_release_archive(&release_dir, new_payload);
    fs::write(release_dir.join("LATEST"), "v9.9.9\n").expect("latest");
    fs::write(
        release_dir.join("SHA256SUMS"),
        format!("{digest}  {}\n", host_archive_name()),
    )
    .expect("sums");

    let output = run_exe(&exe, &["update"], Some(&release_dir));
    assert!(output.status.success(), "{output:?}");
    assert!(
        String::from_utf8_lossy(&output.stdout).contains("Updated codeint to v9.9.9"),
        "{}",
        String::from_utf8_lossy(&output.stdout)
    );
    assert_eq!(fs::read(&exe).expect("read replaced"), new_payload);
}

#[test]
fn update_refuses_checksum_mismatch_and_keeps_original_binary() {
    let (_temp, exe, release_dir) = setup_install_and_release_dirs();
    let original_len = fs::metadata(&exe).expect("meta").len();
    let _ = stage_release_archive(&release_dir, b"tampered");
    fs::write(release_dir.join("LATEST"), "v9.9.9\n").expect("latest");
    fs::write(
        release_dir.join("SHA256SUMS"),
        format!(
            "0000000000000000000000000000000000000000000000000000000000000000  {}\n",
            host_archive_name()
        ),
    )
    .expect("sums");

    let output = run_exe(&exe, &["update"], Some(&release_dir));
    assert_eq!(output.status.code(), Some(2));
    assert!(
        String::from_utf8_lossy(&output.stderr).contains("checksum verification failed"),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    assert_eq!(fs::metadata(&exe).expect("meta").len(), original_len);
}

#[test]
fn update_refuses_to_overwrite_node_modules_install() {
    let temp = TempDir::new().expect("temp");
    let nm_bin = temp
        .path()
        .join("node_modules/@avidian/codeint-darwin-arm64/bin");
    fs::create_dir_all(&nm_bin).expect("nm dir");
    let exe = copy_codeint_to(&nm_bin);

    let output = run_exe(&exe, &["update", "--check"], None);
    assert_eq!(output.status.code(), Some(2));
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert!(stderr.contains("managed by a package manager"), "{stderr}");
    assert!(stderr.contains("npm update -g codeint"), "{stderr}");
}

fn run_update_in_repo(temp: &TempDir, repo_dir: &Path, latest_tag: &str) -> Output {
    let install_dir = temp.path().join("bin");
    let release_dir = temp.path().join("release");
    if release_dir.join("SHA256SUMS").is_file()
        && fs::read_to_string(release_dir.join("LATEST"))
            .is_ok_and(|content| content.trim() == latest_tag)
    {
        let exe = copy_codeint_to(&install_dir);
        return run_exe_in_dir(&exe, Some(repo_dir), &["update"], Some(&release_dir));
    }
    fs::create_dir_all(&install_dir).expect("install dir");
    fs::create_dir_all(&release_dir).expect("release dir");
    let exe = copy_codeint_to(&install_dir);
    let digest = stage_release_archive(&release_dir, b"#!/bin/sh\necho ok\n");
    fs::write(release_dir.join("LATEST"), format!("{latest_tag}\n")).expect("latest");
    fs::write(
        release_dir.join("SHA256SUMS"),
        format!("{digest}  {}\n", host_archive_name()),
    )
    .expect("sums");
    run_exe_in_dir(&exe, Some(repo_dir), &["update"], Some(&release_dir))
}

#[test]
fn update_syncs_versioned_schema_in_codeint_json() {
    let temp = TempDir::new().expect("temp");
    let repo_dir = temp.path().join("repo");
    fs::create_dir_all(repo_dir.join(".git")).expect("git dir");
    let config_path = repo_dir.join("codeint.json");
    fs::write(
        &config_path,
        "{\n  \"$schema\": \"https://raw.githubusercontent.com/avidianity/codeint/v0.1.0/schema/codeint.schema.json\",\n  \"budgets\": {}\n}\n",
    )
    .expect("write codeint.json");

    let output = run_update_in_repo(&temp, &repo_dir, "v9.9.9");
    assert!(output.status.success(), "{output:?}");
    let updated_json = fs::read_to_string(&config_path).expect("read codeint.json");
    assert!(
        updated_json.contains(
            "https://raw.githubusercontent.com/avidianity/codeint/v9.9.9/schema/codeint.schema.json"
        ),
        "{updated_json}"
    );
    assert!(updated_json.contains("\"budgets\": {}"), "{updated_json}");
}

fn assert_update_rewrites(config_name: &str, cases: &[(&str, &str)]) {
    let temp = TempDir::new().expect("temp");
    let repo_dir = temp.path().join("repo");
    fs::create_dir_all(repo_dir.join(".git")).expect("git dir");
    let config_path = repo_dir.join(config_name);
    for (original, expected) in cases {
        fs::write(&config_path, original).expect("write config");
        let output = run_update_in_repo(&temp, &repo_dir, "v9.9.9");
        assert!(output.status.success(), "{output:?}");
        assert_eq!(
            fs::read_to_string(&config_path).expect("read config"),
            *expected
        );
    }
}

#[test]
fn update_syncs_only_active_schema_in_codeint_jsonc_and_preserves_comments() {
    let original = concat!(
        "{\n",
        "  // \"$schema\": \"https://raw.githubusercontent.com/avidianity/codeint/v0.0.1/schema/codeint.schema.json\",\n",
        "  /* \"$schema\": \"https://raw.githubusercontent.com/avidianity/codeint/v0.0.2/schema/codeint.schema.json\" */\n",
        "  \"$schema\": \"https://raw.githubusercontent.com/avidianity/codeint/v0.1.0/schema/codeint.schema.json\",\n",
        "  \"budgets\": {},\n",
        "}\n",
    );
    let expected = concat!(
        "{\n",
        "  // \"$schema\": \"https://raw.githubusercontent.com/avidianity/codeint/v0.0.1/schema/codeint.schema.json\",\n",
        "  /* \"$schema\": \"https://raw.githubusercontent.com/avidianity/codeint/v0.0.2/schema/codeint.schema.json\" */\n",
        "  \"$schema\": \"https://raw.githubusercontent.com/avidianity/codeint/v9.9.9/schema/codeint.schema.json\",\n",
        "  \"budgets\": {},\n",
        "}\n",
    );
    assert_update_rewrites("codeint.jsonc", &[(original, expected)]);
}

#[cfg(unix)]
#[test]
fn update_refuses_to_mutate_codeint_jsonc_when_broken_codeint_json_symlink_exists() {
    use std::os::unix::fs::symlink;

    let temp = TempDir::new().expect("temp");
    let repo_dir = temp.path().join("repo");
    fs::create_dir_all(repo_dir.join(".git")).expect("git dir");
    let config_path = repo_dir.join("codeint.jsonc");
    let original = "{\n  \"$schema\": \"https://raw.githubusercontent.com/avidianity/codeint/v0.1.0/schema/codeint.schema.json\",\n}\n";
    fs::write(&config_path, original).expect("write codeint.jsonc");
    symlink(repo_dir.join("missing.json"), repo_dir.join("codeint.json"))
        .expect("create broken codeint.json symlink");

    let output = run_update_in_repo(&temp, &repo_dir, "v9.9.9");
    assert!(output.status.success(), "{output:?}");
    assert_eq!(
        fs::read_to_string(&config_path).expect("read codeint.jsonc"),
        original
    );
}

#[test]
fn update_handles_duplicate_schema_keys_and_json_escapes() {
    let duplicated = concat!(
        "{\n",
        "  \"$schema\": \"https://raw.githubusercontent.com/avidianity/codeint/v0.1.0/schema/codeint.schema.json\",\n",
        "  \"$schema\": \"https://raw.githubusercontent.com/avidianity/codeint/v0.2.0/schema/codeint.schema.json\",\n",
        "}\n",
    );
    let duplicated_expected = concat!(
        "{\n",
        "  \"$schema\": \"https://raw.githubusercontent.com/avidianity/codeint/v0.1.0/schema/codeint.schema.json\",\n",
        "  \"$schema\": \"https://raw.githubusercontent.com/avidianity/codeint/v9.9.9/schema/codeint.schema.json\",\n",
        "}\n",
    );
    let custom_last = concat!(
        "{\n",
        "  \"$schema\": \"https://raw.githubusercontent.com/avidianity/codeint/v0.1.0/schema/codeint.schema.json\",\n",
        "  \"$schema\": \"https://example.invalid/custom.schema.json\",\n",
        "}\n",
    );
    let escaped_slash_in_ref = "{\n  \"$schema\": \"https://raw.githubusercontent.com/avidianity/codeint/v0.1.0\\u002fextra/schema/codeint.schema.json\",\n}\n";
    let escaped_valid_url = "{\n  \"$schema\": \"https:\\/\\/raw.githubusercontent.com\\/avidianity\\/codeint\\/v0.1.0\\/schema\\/codeint.schema.json\",\n}\n";
    let escaped_valid_expected = "{\n  \"$schema\": \"https://raw.githubusercontent.com/avidianity/codeint/v9.9.9/schema/codeint.schema.json\",\n}\n";
    assert_update_rewrites(
        "codeint.jsonc",
        &[
            (duplicated, duplicated_expected),
            (custom_last, custom_last),
            (escaped_slash_in_ref, escaped_slash_in_ref),
            (escaped_valid_url, escaped_valid_expected),
        ],
    );
}

#[cfg(unix)]
fn write_executable_script(path: &Path, body: &str) {
    use std::os::unix::fs::PermissionsExt;

    fs::write(path, body).expect("write script");
    fs::set_permissions(path, fs::Permissions::from_mode(0o755)).expect("chmod script");
}

#[cfg(unix)]
fn find_system_binary(name: &str) -> Option<PathBuf> {
    ["/usr/bin", "/bin"]
        .into_iter()
        .map(|dir| Path::new(dir).join(name))
        .find(|candidate| candidate.is_file())
}

#[cfg(unix)]
fn run_update_check_with_path(exe: &Path, working_dir: &Path, path_env: &str) -> Output {
    crate::common::isolate_codeint_cache(&mut Command::new(exe))
        .current_dir(working_dir)
        .args(["update", "--check"])
        .env("PATH", path_env)
        .env_remove("CODEINT_RELEASE_BASE_URL")
        .output()
        .expect("run update --check")
}

#[cfg(unix)]
fn run_update_check_with_release_payload(
    exe: &Path,
    working_dir: &Path,
    payload_file: &Path,
    path_env: &str,
    payload: &str,
) -> Output {
    fs::write(payload_file, payload).expect("write release json");
    run_update_check_with_path(exe, working_dir, path_env)
}

#[cfg(unix)]
fn assert_hardened_curl_args(args: &[&str]) {
    let has_flag_pair = |flag: &str, value: &str| {
        args.windows(2)
            .any(|pair| pair[0] == flag && pair[1] == value)
    };
    assert!(
        has_flag_pair("--proto", "=https"),
        "missing --proto =https in curl args: {args:?}"
    );
    assert!(
        args.contains(&"--tlsv1.2"),
        "missing --tlsv1.2 in curl args: {args:?}"
    );
    assert!(
        has_flag_pair("--proto-redir", "=https"),
        "missing --proto-redir =https in curl args: {args:?}"
    );
    assert!(
        args.contains(&"--connect-timeout"),
        "missing --connect-timeout in curl args: {args:?}"
    );
    assert!(
        args.contains(&"--max-time"),
        "missing --max-time in curl args: {args:?}"
    );
    let url_index = args.len().checked_sub(1).expect("at least one arg");
    assert!(
        url_index >= 1 && args[url_index - 1] == "--",
        "missing -- terminator before URL in curl args: {args:?}"
    );
}

#[cfg(unix)]
#[test]
fn update_passes_hardened_tls_timeout_and_terminator_flags_to_curl() {
    let temp = TempDir::new().expect("temp");
    let install_dir = temp.path().join("bin");
    let fake_bin = temp.path().join("fake-bin");
    let args_log = temp.path().join("curl-args.txt");
    fs::create_dir_all(&install_dir).expect("install dir");
    fs::create_dir_all(&fake_bin).expect("fake bin");
    let exe = copy_codeint_to(&install_dir);

    let script = format!(
        "#!/bin/sh\nprintf '%s\\n' \"$@\" > \"{}\"\nprintf '{{\"tag_name\":\"v9.9.9\"}}'\n",
        args_log.display()
    );
    write_executable_script(&fake_bin.join("curl"), &script);
    let joined_path = format!("{}:/usr/bin:/bin", fake_bin.display());

    let output = run_update_check_with_path(&exe, temp.path(), &joined_path);
    assert!(output.status.success(), "{output:?}");

    let recorded = fs::read_to_string(&args_log).expect("read curl args");
    let args: Vec<&str> = recorded.lines().collect();
    assert_hardened_curl_args(&args);
}

#[cfg(unix)]
fn setup_fake_curl_release_fixture() -> (TempDir, PathBuf, PathBuf, String) {
    let temp = TempDir::new().expect("temp");
    let install_dir = temp.path().join("bin");
    let fake_bin = temp.path().join("fake-bin");
    let payload_file = temp.path().join("release.json");
    fs::create_dir_all(&install_dir).expect("install dir");
    fs::create_dir_all(&fake_bin).expect("fake bin");
    let exe = copy_codeint_to(&install_dir);

    let script = format!("#!/bin/sh\ncat \"{}\"\n", payload_file.display());
    write_executable_script(&fake_bin.join("curl"), &script);
    let joined_path = format!("{}:/usr/bin:/bin", fake_bin.display());
    (temp, exe, payload_file, joined_path)
}

#[cfg(unix)]
#[test]
fn update_parses_github_release_json_and_rejects_malformed_payloads() {
    let (temp, exe, payload_file, joined_path) = setup_fake_curl_release_fixture();

    let valid_output = run_update_check_with_release_payload(
        &exe,
        temp.path(),
        &payload_file,
        &joined_path,
        r#"{"body":"Mentioned \"tag_name\": \"v0.0.1\" in notes","tag_name":"v9.8.7"}"#,
    );
    assert!(valid_output.status.success(), "{valid_output:?}");
    let stdout = String::from_utf8_lossy(&valid_output.stdout);
    assert!(
        stdout.contains("v9.8.7"),
        "expected parsed top-level tag v9.8.7, got: {stdout}"
    );

    let malformed_output = run_update_check_with_release_payload(
        &exe,
        temp.path(),
        &payload_file,
        &joined_path,
        r#"{"tag_name":"v9.8.7""#,
    );
    assert_eq!(
        malformed_output.status.code(),
        Some(2),
        "malformed JSON should fail with exit code 2, got: {malformed_output:?}"
    );

    for malicious_tag in [
        "v1/../../../../attacker/repo/releases/download/v1",
        "v",
        "v1.2.3?evil=1",
    ] {
        let payload = format!(r#"{{"tag_name":"{malicious_tag}"}}"#);
        let rejected = run_update_check_with_release_payload(
            &exe,
            temp.path(),
            &payload_file,
            &joined_path,
            &payload,
        );
        assert_eq!(
            rejected.status.code(),
            Some(2),
            "malicious tag {malicious_tag:?} should fail with exit code 2, got: {rejected:?}"
        );
    }
}

#[cfg(unix)]
#[test]
fn update_passes_hardened_curl_flags_on_archive_and_checksum_downloads() {
    let (temp, exe, release_dir) = setup_install_and_release_dirs();
    let fake_bin = temp.path().join("fake-bin");
    let args_log = temp.path().join("curl-download-args.txt");
    fs::create_dir_all(&fake_bin).expect("fake bin");

    let new_payload = b"#!/bin/sh\necho downloaded-via-curl\n";
    let digest = stage_release_archive(&release_dir, new_payload);
    fs::write(
        release_dir.join("SHA256SUMS"),
        format!("{digest}  {}\n", host_archive_name()),
    )
    .expect("write sums");

    let script = format!(
        "#!/bin/sh\nprintf '%s\\n' '---CALL---' \"$@\" >> \"{}\"\nout=\"\"\nprev=\"\"\nurl=\"\"\nfor arg in \"$@\"; do\n  if [ \"$prev\" = \"--output\" ]; then\n    out=\"$arg\"\n  fi\n  prev=\"$arg\"\n  url=\"$arg\"\ndone\nname=\"${{url##*/}}\"\ncp \"{}/$name\" \"$out\"\n",
        args_log.display(),
        release_dir.display()
    );
    write_executable_script(&fake_bin.join("curl"), &script);
    let joined_path = format!("{}:/usr/bin:/bin", fake_bin.display());

    let output = crate::common::isolate_codeint_cache(&mut Command::new(&exe))
        .current_dir(temp.path())
        .args(["update", "--version", "v9.9.9"])
        .env("PATH", &joined_path)
        .env(
            "CODEINT_RELEASE_BASE_URL",
            "https://example.invalid/releases/v9.9.9",
        )
        .output()
        .expect("run update via fake curl");
    assert!(output.status.success(), "{output:?}");
    assert_eq!(fs::read(&exe).expect("read replaced"), new_payload);

    let recorded = fs::read_to_string(&args_log).expect("read curl download args");
    let calls: Vec<Vec<&str>> = recorded
        .split("---CALL---\n")
        .filter(|chunk| !chunk.is_empty())
        .map(|chunk| chunk.lines().collect())
        .collect();
    assert_eq!(
        calls.len(),
        2,
        "expected curl calls for SHA256SUMS and archive, got: {calls:?}"
    );
    let expected_urls = [
        "https://example.invalid/releases/v9.9.9/SHA256SUMS".to_owned(),
        format!(
            "https://example.invalid/releases/v9.9.9/{}",
            host_archive_name()
        ),
    ];
    for (args, expected_url) in calls.iter().zip(&expected_urls) {
        assert_hardened_curl_args(args);
        assert_eq!(args.last().copied(), Some(expected_url.as_str()));
    }
}

#[cfg(unix)]
#[test]
fn update_verifies_checksum_in_process_without_external_checksum_binaries() {
    use std::os::unix::fs::symlink;

    let (temp, exe, release_dir) = setup_install_and_release_dirs();
    let minimal_bin = temp.path().join("minimal-bin");
    fs::create_dir_all(&minimal_bin).expect("minimal bin");

    let tar_path = find_system_binary("tar").expect("could not find tar in /usr/bin or /bin");
    symlink(&tar_path, minimal_bin.join("tar")).expect("symlink tar");
    if let Some(gzip_path) = find_system_binary("gzip") {
        symlink(&gzip_path, minimal_bin.join("gzip")).expect("symlink gzip");
    }

    let new_payload = b"#!/bin/sh\necho pure-rust-sha256\n";
    let digest = stage_release_archive(&release_dir, new_payload);
    fs::write(release_dir.join("LATEST"), "v9.9.9\n").expect("latest");
    fs::write(
        release_dir.join("SHA256SUMS"),
        format!("{digest}  {}\n", host_archive_name()),
    )
    .expect("sums");

    let output = crate::common::isolate_codeint_cache(&mut Command::new(&exe))
        .current_dir(temp.path())
        .arg("update")
        .env("PATH", &minimal_bin)
        .env("CODEINT_RELEASE_BASE_URL", &release_dir)
        .output()
        .expect("run update");
    assert!(
        output.status.success(),
        "expected pure-Rust SHA-256 verification without sha256sum/shasum, got: {output:?}"
    );
    assert_eq!(fs::read(&exe).expect("read replaced"), new_payload);
}

#[test]
fn update_reports_format_specific_schema_directive_notice_for_json_toml_and_yaml() {
    let cases = [
        (
            "codeint.json",
            "{\n  \"$schema\": \"https://raw.githubusercontent.com/avidianity/codeint/v0.1.0/schema/codeint.schema.json\"\n}\n",
            "Updated $schema in",
            None,
        ),
        (
            "codeint.jsonc",
            "{\n  \"$schema\": \"https://raw.githubusercontent.com/avidianity/codeint/v0.1.0/schema/codeint.schema.json\",\n}\n",
            "Updated $schema in",
            None,
        ),
        (
            "codeint.toml",
            "#:schema https://raw.githubusercontent.com/avidianity/codeint/v0.1.0/schema/codeint.schema.json\n\nformat = \"text\"\n",
            "Updated #:schema directive in",
            None,
        ),
        (
            "codeint.toml",
            "\"$schema\" = \"https://raw.githubusercontent.com/avidianity/codeint/v0.1.0/schema/codeint.schema.json\"\nformat = \"text\"\n",
            "Updated $schema in",
            Some("#:schema"),
        ),
        (
            "codeint.yaml",
            "# yaml-language-server: $schema=https://raw.githubusercontent.com/avidianity/codeint/v0.1.0/schema/codeint.schema.json\nformat: text\n",
            "Updated # yaml-language-server: $schema= directive in",
            None,
        ),
        (
            "codeint.yaml",
            "$schema: https://raw.githubusercontent.com/avidianity/codeint/v0.1.0/schema/codeint.schema.json\nformat: text\n",
            "Updated $schema in",
            Some("# yaml-language-server: $schema="),
        ),
    ];

    for (file_name, original, expected_notice, forbidden_notice) in cases {
        let temp = TempDir::new().expect("temp");
        let repo_dir = temp.path().join("repo");
        fs::create_dir_all(repo_dir.join(".git")).expect("git dir");
        fs::write(repo_dir.join(file_name), original).expect("write config");

        let output = run_update_in_repo(&temp, &repo_dir, "v9.9.9");
        assert!(output.status.success(), "{output:?}");
        let stdout = String::from_utf8_lossy(&output.stdout);
        assert!(
            stdout.contains(expected_notice),
            "expected {file_name} notice to mention {expected_notice:?}, got: {stdout}"
        );
        if let Some(forbidden) = forbidden_notice {
            assert!(
                !stdout.contains(forbidden),
                "expected {file_name} notice not to mention {forbidden:?}, got: {stdout}"
            );
        }
        assert!(
            stdout.contains("v9.9.9/schema/codeint.schema.json"),
            "expected {file_name} notice to include updated URL, got: {stdout}"
        );
    }
}

#[test]
fn update_rejects_malformed_version_flag_without_latest_release_or_network_error() {
    let temp = TempDir::new().expect("temp");
    let install_dir = temp.path().join("bin");
    fs::create_dir_all(&install_dir).expect("install dir");
    let exe = copy_codeint_to(&install_dir);

    for (args, bad_value) in [
        (vec!["update", "--version", "../../x"], "../../x"),
        (
            vec!["update", "--check", "--version", "v1.0.0-01"],
            "v1.0.0-01",
        ),
    ] {
        let output = run_exe(&exe, &args, None);
        assert_eq!(
            output.status.code(),
            Some(2),
            "expected exit code 2 for {args:?}, got: {output:?}"
        );
        let stderr = String::from_utf8_lossy(&output.stderr);
        let stderr_lower = stderr.to_ascii_lowercase();
        assert!(
            stderr.contains("--version"),
            "expected stderr to name --version for {args:?}, got: {stderr}"
        );
        assert!(
            stderr.contains(bad_value),
            "expected stderr to include invalid value {bad_value:?}, got: {stderr}"
        );
        assert!(
            !stderr_lower.contains("latest release"),
            "stderr must not mention latest release for --version error, got: {stderr}"
        );
        assert!(
            !stderr_lower.contains("network"),
            "stderr must not mention network for --version error, got: {stderr}"
        );
    }
}

#[cfg(unix)]
#[test]
fn update_rejects_leading_zero_prerelease_from_github_api_as_latest_release_error() {
    let (temp, exe, payload_file, joined_path) = setup_fake_curl_release_fixture();

    for invalid_tag in ["v1.2.3-01", "v1.2.3-rc.007"] {
        let payload = format!(r#"{{"tag_name":"{invalid_tag}"}}"#);
        let output = run_update_check_with_release_payload(
            &exe,
            temp.path(),
            &payload_file,
            &joined_path,
            &payload,
        );
        assert_eq!(
            output.status.code(),
            Some(2),
            "expected exit code 2 for API tag {invalid_tag:?}, got: {output:?}"
        );
        let stderr = String::from_utf8_lossy(&output.stderr);
        assert!(
            stderr.contains("cannot query the latest release"),
            "expected LatestRelease error for API tag {invalid_tag:?}, got: {stderr}"
        );
    }

    for valid_tag in ["v1.2.3-0", "v1.2.3-0a", "v1.2.3-alpha.01a"] {
        let payload = format!(r#"{{"tag_name":"{valid_tag}"}}"#);
        let output = run_update_check_with_release_payload(
            &exe,
            temp.path(),
            &payload_file,
            &joined_path,
            &payload,
        );
        assert!(
            output.status.success(),
            "expected API tag {valid_tag:?} to succeed, got: {output:?}"
        );
    }
}

#[cfg(unix)]
fn pack_tar_release_entry(release_dir: &Path, payload_dir: &Path) {
    let archive_name = host_archive_name();
    let archive_path = release_dir.join(archive_name);
    let status = Command::new("tar")
        .arg("-C")
        .arg(payload_dir)
        .arg("-czf")
        .arg(&archive_path)
        .arg("codeint")
        .status()
        .expect("tar custom payload");
    assert!(status.success(), "tar exited with {status}");
    let digest = crate::common::sha256_of(&archive_path);
    fs::write(
        release_dir.join("SHA256SUMS"),
        format!("{digest}  {archive_name}\n"),
    )
    .expect("write SHA256SUMS");
    fs::write(release_dir.join("LATEST"), "v9.9.9\n").expect("write LATEST");
}

#[cfg(unix)]
fn has_stray_update_stage_dir(dir: &Path) -> bool {
    fs::read_dir(dir)
        .expect("read install dir")
        .filter_map(Result::ok)
        .any(|entry| {
            entry
                .file_name()
                .to_str()
                .is_some_and(|name| name.starts_with(".codeint-update-"))
        })
}

#[cfg(unix)]
#[test]
fn update_refuses_symlinked_and_non_regular_extracted_binaries_without_touching_target() {
    use std::os::unix::fs::{PermissionsExt, symlink};

    let (temp, exe, release_dir) = setup_install_and_release_dirs();
    let install_dir = exe.parent().expect("install dir");
    let original_len = fs::symlink_metadata(&exe).expect("stat exe").len();

    let victim = temp.path().join("victim.txt");
    fs::write(&victim, b"untouched-secret").expect("write victim file");
    fs::set_permissions(&victim, fs::Permissions::from_mode(0o600)).expect("chmod victim 0o600");

    let symlink_payload = temp.path().join("symlink-payload");
    fs::create_dir_all(&symlink_payload).expect("create symlink payload dir");
    symlink(&victim, symlink_payload.join("codeint")).expect("create symlink entry");
    pack_tar_release_entry(&release_dir, &symlink_payload);

    let symlink_output = run_exe(&exe, &["update"], Some(&release_dir));
    assert_eq!(
        symlink_output.status.code(),
        Some(2),
        "symlinked binary must be rejected with exit code 2, got: {symlink_output:?}"
    );
    let symlink_stderr = String::from_utf8_lossy(&symlink_output.stderr);
    assert!(
        symlink_stderr.contains("symbolic link"),
        "expected symbolic link diagnostic, got: {symlink_stderr}"
    );
    let exe_meta = fs::symlink_metadata(&exe).expect("stat exe after symlink rejection");
    assert!(!exe_meta.file_type().is_symlink(), "exe became a symlink");
    assert_eq!(exe_meta.len(), original_len);
    let victim_mode = fs::symlink_metadata(&victim)
        .expect("stat victim")
        .permissions()
        .mode()
        & 0o777;
    assert_eq!(
        victim_mode, 0o600,
        "victim permissions must not be modified by symlinked archive entry"
    );
    assert_eq!(fs::read(&victim).expect("read victim"), b"untouched-secret");
    assert!(
        !has_stray_update_stage_dir(install_dir),
        "failed update must clean up staging directory"
    );

    let dir_payload = temp.path().join("dir-payload");
    fs::create_dir_all(dir_payload.join("codeint")).expect("create directory entry");
    pack_tar_release_entry(&release_dir, &dir_payload);

    let dir_output = run_exe(&exe, &["update"], Some(&release_dir));
    assert_eq!(
        dir_output.status.code(),
        Some(2),
        "directory entry named codeint must be rejected with exit code 2, got: {dir_output:?}"
    );
    let dir_stderr = String::from_utf8_lossy(&dir_output.stderr);
    assert!(
        dir_stderr.contains("regular file"),
        "expected regular file diagnostic, got: {dir_stderr}"
    );
    assert_eq!(
        fs::symlink_metadata(&exe).expect("stat exe").len(),
        original_len
    );
    assert!(
        !has_stray_update_stage_dir(install_dir),
        "failed update must clean up staging directory"
    );
}
