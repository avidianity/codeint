use std::fs;
use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};
use std::process::{Command, Output};

use tempfile::TempDir;

struct VerifierHarness {
    root: TempDir,
    tools_dir: PathBuf,
    arch_log: PathBuf,
}

impl VerifierHarness {
    fn new() -> Self {
        let root = TempDir::new().expect("create verifier temp workspace");
        let tools_dir = root.path().join("tools");
        fs::create_dir_all(&tools_dir).expect("create stub tools directory");
        let arch_log = root.path().join("arch.log");
        fs::write(&arch_log, "").expect("create arch invocation log");
        Self {
            root,
            tools_dir,
            arch_log,
        }
    }

    fn write_script(&self, path: &Path, body: &str) {
        if let Some(parent) = path.parent() {
            fs::create_dir_all(parent).expect("create script parent folder");
        }
        fs::write(path, body).expect("write script");
        fs::set_permissions(path, fs::Permissions::from_mode(0o755))
            .expect("mark script executable");
    }

    fn install_binary(&self, target: &str, windows: bool, version_output: &str, exit_code: i32) {
        let file_name = if windows { "codeint.exe" } else { "codeint" };
        let path = self
            .root
            .path()
            .join("target")
            .join(target)
            .join("release")
            .join(file_name);
        self.write_script(
            &path,
            &format!(
                "#!/usr/bin/env bash\nset -euo pipefail\nprintf '{version_output}'\nexit {exit_code}\n"
            ),
        );
    }

    fn stub_lipo(&self, archs: &str, exit_code: i32) {
        self.write_script(
            &self.tools_dir.join("lipo"),
            &format!(
                "#!/usr/bin/env bash\nset -euo pipefail\nif [ \"${{1:-}}\" != \"-archs\" ]; then exit 2; fi\nprintf '%s\\n' '{archs}'\nexit {exit_code}\n"
            ),
        );
    }

    fn stub_file(&self, description: &str) {
        self.write_script(
            &self.tools_dir.join("file"),
            &format!("#!/usr/bin/env bash\nset -euo pipefail\nprintf '%s\\n' '{description}'\n"),
        );
    }

    fn stub_arch(&self, exit_code: Option<i32>) {
        let body = match exit_code {
            Some(code) => format!(
                "#!/usr/bin/env bash\nset -euo pipefail\nprintf '%s\\n' \"$*\" >> '{}'\nexit {code}\n",
                self.arch_log.display()
            ),
            None => format!(
                "#!/usr/bin/env bash\nset -euo pipefail\nprintf '%s\\n' \"$*\" >> '{}'\nshift\nexec \"$@\"\n",
                self.arch_log.display()
            ),
        };
        self.write_script(&self.tools_dir.join("arch"), &body);
    }

    fn stub_macos_target(
        &self,
        target: &str,
        version_output: &str,
        lipo_archs: &str,
        file_desc: &str,
        arch_exit: Option<i32>,
    ) {
        self.install_binary(target, false, version_output, 0);
        self.stub_lipo(lipo_archs, 0);
        self.stub_file(file_desc);
        self.stub_arch(arch_exit);
    }

    fn run(&self, target: &str, runner_os: &str, is_musl: bool, expected_version: &str) -> Output {
        let script =
            Path::new(env!("CARGO_MANIFEST_DIR")).join("../../scripts/verify-release-binary.sh");
        let path_env = format!("{}:/usr/bin:/bin", self.tools_dir.display());
        crate::common::isolate_codeint_cache(&mut Command::new("bash"))
            .arg(script)
            .current_dir(self.root.path())
            .env("PATH", path_env)
            .env("TARGET", target)
            .env("RUNNER_OS", runner_os)
            .env("IS_MUSL", if is_musl { "true" } else { "false" })
            .env("EXPECTED_VERSION", expected_version)
            .output()
            .expect("execute scripts/verify-release-binary.sh")
    }

    fn assert_ok(&self, target: &str, runner_os: &str, is_musl: bool, expected_version: &str) {
        let output = self.run(target, runner_os, is_musl, expected_version);
        assert!(
            output.status.success(),
            "target {target} failed\nstdout: {}\nstderr: {}",
            String::from_utf8_lossy(&output.stdout),
            String::from_utf8_lossy(&output.stderr)
        );
    }

    fn assert_fails_with(
        &self,
        target: &str,
        runner_os: &str,
        is_musl: bool,
        expected_version: &str,
        expected_stderr: &str,
    ) {
        let output = self.run(target, runner_os, is_musl, expected_version);
        assert!(
            !output.status.success(),
            "target {target} unexpectedly succeeded"
        );
        let stderr = String::from_utf8_lossy(&output.stderr);
        assert!(
            stderr.contains(expected_stderr),
            "expected stderr containing '{expected_stderr}', got: {stderr}"
        );
    }

    fn arch_invocations(&self) -> String {
        fs::read_to_string(&self.arch_log).expect("read arch invocation log")
    }
}

#[test]
fn release_workflow_cross_compiles_intel_macos_on_apple_silicon_and_runs_verifier() {
    let workflow = fs::read_to_string(
        Path::new(env!("CARGO_MANIFEST_DIR")).join("../../.github/workflows/release.yml"),
    )
    .expect("read .github/workflows/release.yml");

    assert!(
        !workflow.contains("macos-15-intel"),
        "release.yml still references retiring macos-15-intel runner"
    );
    assert!(
        workflow.contains("- target: aarch64-apple-darwin\n            runner: macos-15"),
        "release.yml missing aarch64-apple-darwin on macos-15"
    );
    assert!(
        workflow.contains("- target: x86_64-apple-darwin\n            runner: macos-15"),
        "release.yml missing x86_64-apple-darwin on macos-15"
    );
    for runner in [
        "runner: ubuntu-24.04",
        "runner: ubuntu-24.04-arm",
        "runner: windows-2025",
        "runner: windows-11-arm",
    ] {
        assert!(
            workflow.contains(runner),
            "release.yml changed non-macOS runner {runner}"
        );
    }
    assert!(
        workflow.contains("key: ${{ matrix.target }}"),
        "release.yml lost per-target Rust cache key isolation"
    );
    assert!(
        workflow.contains("bash scripts/verify-release-binary.sh"),
        "release.yml does not invoke scripts/verify-release-binary.sh"
    );
    assert!(
        workflow.contains("EXPECTED_VERSION: ${{ needs.verify.outputs.version }}"),
        "release.yml does not pass verified workspace version to verifier"
    );
    assert_eq!(
        workflow
            .matches("if: github.event_name == 'push' && startsWith(github.ref, 'refs/tags/v')")
            .count(),
        4,
        "all four publish jobs must remain gated on v* tag pushes"
    );
    for required in [
        "stage-crates:",
        "publish-crates:",
        "environment: crates-io",
        "rust-lang/crates-io-auth-action@3268eb413133e2960fa4ae0e963ca76380c54cd9",
        "bash scripts/publish-crates.sh --dry-run",
        "run: bash scripts/publish-crates.sh\n",
    ] {
        assert!(
            workflow.contains(required),
            "release.yml missing crates.io release line: {required}"
        );
    }
}

#[test]
fn intel_macos_verifier_checks_x86_64_macho_and_runs_under_rosetta_2() {
    let harness = VerifierHarness::new();
    harness.stub_macos_target(
        "x86_64-apple-darwin",
        "codeint 0.9.0\\n",
        "x86_64",
        "Mach-O 64-bit executable x86_64",
        None,
    );

    harness.assert_ok("x86_64-apple-darwin", "macOS", false, "0.9.0");
    assert_eq!(
        harness.arch_invocations().trim(),
        "-x86_64 target/x86_64-apple-darwin/release/codeint --version"
    );
}

#[test]
fn intel_macos_verifier_rejects_arm64_and_universal_binaries_even_with_x86_64_in_path() {
    for bad_archs in ["arm64", "x86_64 arm64"] {
        let harness = VerifierHarness::new();
        harness.stub_macos_target(
            "x86_64-apple-darwin",
            "codeint 0.9.0\\n",
            bad_archs,
            "Mach-O 64-bit executable arm64",
            None,
        );

        harness.assert_fails_with(
            "x86_64-apple-darwin",
            "macOS",
            false,
            "0.9.0",
            "Architecture mismatch for x86_64-apple-darwin",
        );
        assert!(
            harness.arch_invocations().is_empty(),
            "verifier must fail before running Rosetta 2 when arch '{bad_archs}' mismatches"
        );
    }
}

#[test]
fn apple_silicon_macos_verifier_checks_arm64_macho_and_runs_natively() {
    let ok_harness = VerifierHarness::new();
    ok_harness.stub_macos_target(
        "aarch64-apple-darwin",
        "codeint 0.9.0\\n",
        "arm64",
        "Mach-O 64-bit executable arm64",
        Some(99),
    );
    ok_harness.assert_ok("aarch64-apple-darwin", "macOS", false, "0.9.0");
    assert!(ok_harness.arch_invocations().is_empty());

    let bad_harness = VerifierHarness::new();
    bad_harness.stub_macos_target(
        "aarch64-apple-darwin",
        "codeint 0.9.0\\n",
        "x86_64",
        "Mach-O 64-bit executable x86_64",
        None,
    );
    bad_harness.assert_fails_with(
        "aarch64-apple-darwin",
        "macOS",
        false,
        "0.9.0",
        "Architecture mismatch for aarch64-apple-darwin",
    );
}

#[test]
fn linux_musl_verifier_requires_static_linking_and_matching_version() {
    for (target, file_desc) in [
        (
            "x86_64-unknown-linux-musl",
            "ELF 64-bit LSB executable, statically linked",
        ),
        (
            "aarch64-unknown-linux-musl",
            "ELF 64-bit LSB pie executable, static-pie linked",
        ),
    ] {
        let harness = VerifierHarness::new();
        harness.install_binary(target, false, "codeint 0.9.0\\n", 0);
        harness.stub_file(file_desc);
        harness.assert_ok(target, "Linux", true, "0.9.0");
    }

    let dynamic = VerifierHarness::new();
    dynamic.install_binary("x86_64-unknown-linux-musl", false, "codeint 0.9.0\\n", 0);
    dynamic.stub_file("ELF 64-bit LSB pie executable, dynamically linked");
    dynamic.assert_fails_with(
        "x86_64-unknown-linux-musl",
        "Linux",
        true,
        "0.9.0",
        "Expected statically linked binary",
    );
}

#[test]
fn windows_verifier_strips_crlf_and_enforces_expected_version() {
    let ok_harness = VerifierHarness::new();
    ok_harness.install_binary("x86_64-pc-windows-msvc", true, "codeint 0.9.0\\r\\n", 0);
    ok_harness.assert_ok("x86_64-pc-windows-msvc", "Windows", false, "0.9.0");

    let wrong_version = VerifierHarness::new();
    wrong_version.install_binary("aarch64-pc-windows-msvc", true, "codeint 0.8.0\\r\\n", 0);
    wrong_version.assert_fails_with(
        "aarch64-pc-windows-msvc",
        "Windows",
        false,
        "0.9.0",
        "Version mismatch for aarch64-pc-windows-msvc",
    );
}

#[test]
fn verifier_rejects_version_mismatch_rosetta_failure_empty_version_and_missing_binary() {
    let mismatch = VerifierHarness::new();
    mismatch.stub_macos_target(
        "x86_64-apple-darwin",
        "codeint 0.8.0\\n",
        "x86_64",
        "Mach-O 64-bit executable x86_64",
        None,
    );
    mismatch.assert_fails_with(
        "x86_64-apple-darwin",
        "macOS",
        false,
        "0.9.0",
        "Version mismatch for x86_64-apple-darwin",
    );

    let rosetta_fail = VerifierHarness::new();
    rosetta_fail.stub_macos_target(
        "x86_64-apple-darwin",
        "codeint 0.9.0\\n",
        "x86_64",
        "Mach-O 64-bit executable x86_64",
        Some(126),
    );
    assert_eq!(
        rosetta_fail
            .run("x86_64-apple-darwin", "macOS", false, "0.9.0")
            .status
            .code(),
        Some(126)
    );

    let empty_version = VerifierHarness::new();
    empty_version.install_binary("x86_64-unknown-linux-musl", false, "codeint \\n", 0);
    empty_version.stub_file("ELF 64-bit LSB executable, statically linked");
    empty_version.assert_fails_with(
        "x86_64-unknown-linux-musl",
        "Linux",
        true,
        "",
        "Missing EXPECTED_VERSION environment variable",
    );

    let missing_binary = VerifierHarness::new();
    missing_binary.assert_fails_with(
        "x86_64-apple-darwin",
        "macOS",
        false,
        "0.9.0",
        "Binary not found:",
    );
}
