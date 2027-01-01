use codeint_lang_batch::Batch;
use codeint_model::{LanguagePlugin, ProjectPolicy, RepoPath};

fn lower_batch(path: &str, src: &str) -> codeint_model::FileModel {
    Batch
        .lower(&RepoPath::new(path).unwrap(), src, None)
        .unwrap_or_else(|err| panic!("failed to lower {path}: {err}"))
}

fn check_flagged(rule: &str, positives: &[(&str, &str, &[u32])], negatives: &[(&str, &str)]) {
    for &(path, src, expected) in positives {
        let actual: Vec<u32> = lower_batch(path, src)
            .flagged_lines
            .into_iter()
            .filter(|item| item.rule == rule)
            .map(|item| item.line)
            .collect();
        assert_eq!(actual, expected, "flagged rule {rule} on {path}:\n{src}");
    }
    for &(path, src) in negatives {
        let actual: Vec<u32> = lower_batch(path, src)
            .flagged_lines
            .into_iter()
            .filter(|item| item.rule == rule)
            .map(|item| item.line)
            .collect();
        assert!(
            actual.is_empty(),
            "flagged rule {rule} unexpected hit {actual:?} on {path}:\n{src}"
        );
    }
}

fn check_hazard(rule: &str, positives: &[(&str, &str, &[u32])], negatives: &[(&str, &str)]) {
    for &(path, src, expected) in positives {
        let actual: Vec<u32> = lower_batch(path, src)
            .hazard_lines
            .into_iter()
            .filter(|item| item.rule == rule)
            .map(|item| item.line)
            .collect();
        assert_eq!(actual, expected, "hazard rule {rule} on {path}:\n{src}");
    }
    for &(path, src) in negatives {
        let actual: Vec<u32> = lower_batch(path, src)
            .hazard_lines
            .into_iter()
            .filter(|item| item.rule == rule)
            .map(|item| item.line)
            .collect();
        assert!(
            actual.is_empty(),
            "hazard rule {rule} unexpected hit {actual:?} on {path}:\n{src}"
        );
    }
}

#[test]
fn planted_defects_batch_flagged_line_rules() {
    check_flagged(
        "else-after-return",
        &[
            (
                "a.bat",
                "@echo off\nsetlocal\nif exist stop.txt (\n  exit /b 1\n) else (\n  echo continue\n)\n",
                &[5, 6, 7],
            ),
            (
                "b.cmd",
                "@echo off\nsetlocal\ncall :Check\ngoto :eof\n:Check\nif \"%~1\"==\"\" (\n  goto :eof\n) else (\n  echo ok\n)\ngoto :eof\n",
                &[8, 9, 10],
            ),
        ],
        &[
            (
                "safe_no_exit.bat",
                "@echo off\nsetlocal\nif exist a.txt (\n  echo yes\n) else (\n  echo no\n)\n",
            ),
            (
                "safe_cond_exit.bat",
                "@echo off\nsetlocal\nif exist a.txt (\n  cmd /c true || exit /b 1\n) else (\n  echo no\n)\n",
            ),
            (
                "safe_else_if.bat",
                "@echo off\nsetlocal\nif exist a.txt (\n  exit /b 1\n) else if exist b.txt (\n  echo b\n)\n",
            ),
        ],
    );

    check_flagged(
        "redundant-echo-off",
        &[
            ("a.bat", "@echo off\nsetlocal\n@echo off\necho hi\n", &[3]),
            ("b.cmd", "ECHO OFF\nECHO off\n", &[2]),
        ],
        &[
            ("first_only.bat", "@echo off\nsetlocal\necho hi\n"),
            ("re_enabled.bat", "@echo off\necho on\n@echo off\n"),
            ("quoted_off.bat", "@echo off\necho \"off\"\n"),
            (
                "conditional_first.bat",
                "if \"%DEBUG%\"==\"\" echo off\necho off\n",
            ),
        ],
    );

    check_flagged(
        "unnecessary-goto-next-line",
        &[
            (
                "a.bat",
                "@echo off\nsetlocal\ngoto :NextStep\n\n:NextStep\necho done\n",
                &[3],
            ),
            (
                "b.cmd",
                "@echo off\nsetlocal\ngoto done\n:DONE\necho finished\n",
                &[3],
            ),
        ],
        &[
            (
                "eof.bat",
                "@echo off\nsetlocal\ngoto :eof\n:Other\necho hi\n",
            ),
            (
                "cond.bat",
                "@echo off\nsetlocal\nif exist a.txt goto :Next\n:Next\necho hi\n",
            ),
            (
                "skip_code.bat",
                "@echo off\nsetlocal\ngoto :Later\necho skipped\n:Later\necho hi\n",
            ),
            (
                "or_chain.bat",
                "@echo off\nsetlocal\nwhere git || goto :Next\n:Next\necho hi\n",
            ),
        ],
    );
}

#[test]
fn planted_defects_setlocal_blocks_exit_and_errorlevel() {
    check_hazard(
        "missing-setlocal",
        &[
            (
                "a.bat",
                "@echo off\nset APP_ENV=prod\necho %APP_ENV%\n",
                &[2],
            ),
            ("b.cmd", "@echo off\nset \"OUT=dist\"\necho %OUT%\n", &[2]),
            ("c.bat", "@echo off\nset /a COUNT=1+2\n", &[2]),
            (
                "before_setlocal.bat",
                "@echo off\nset LEAKED=1\nsetlocal\nset SAFE=2\n",
                &[2],
            ),
            (
                "after_endlocal.bat",
                "@echo off\nsetlocal\nset SAFE=1\nendlocal\nset LEAKED=2\n",
                &[5],
            ),
            (
                "set_prompt_no_setlocal.bat",
                "@echo off\nset /p \"API_KEY=DatabasePassword:\"\n",
                &[2],
            ),
            (
                "glued_set_prompt_no_setlocal.bat",
                "@echo off\nset/p \"API_KEY=DatabasePassword:\"\n",
                &[2],
            ),
        ],
        &[
            (
                "safe_setlocal.bat",
                "@echo off\nsetlocal\nset APP_ENV=prod\necho %APP_ENV%\n",
            ),
            (
                "safe_delayed.cmd",
                "@echo off\nsetlocal enabledelayedexpansion\nset \"OUT=dist\"\n",
            ),
            ("no_set.bat", "@echo off\necho hello\n"),
            ("bare_set.bat", "@echo off\nset\nset PATH\n"),
        ],
    );

    check_hazard(
        "double-colon-in-block",
        &[
            (
                "a.bat",
                "@echo off\nsetlocal\nif exist a.txt (\n  :: broken inside if\n  echo ok\n)\n",
                &[4],
            ),
            (
                "b.cmd",
                "@echo off\nsetlocal\nfor %%i in (1 2) do (\n  :: broken inside for\n  echo %%i\n)\n",
                &[4],
            ),
        ],
        &[
            (
                "top_level.bat",
                "@echo off\n:: safe at top level\nsetlocal\nif exist a.txt (\n  REM safe inside block\n  echo ok\n)\n",
            ),
            (
                "quoted_colons.bat",
                "@echo off\nsetlocal\nif exist a.txt (\n  echo \":: not a comment\"\n)\n",
            ),
        ],
    );

    check_hazard(
        "bare-exit-without-b",
        &[
            ("a.bat", "@echo off\nsetlocal\nexit 1\n", &[3]),
            (
                "b.cmd",
                "@echo off\nsetlocal\ncall :Sub\ngoto :eof\n:Sub\nexit\n",
                &[6],
            ),
            (
                "else_inline_exit.bat",
                "@echo off\nsetlocal\nif exist a.txt (\n  echo yes\n) else exit 1\n",
                &[5],
            ),
        ],
        &[
            ("safe_b.bat", "@echo off\nsetlocal\nexit /b 1\n"),
            ("safe_glued_b.bat", "@echo off\nsetlocal\nexit/b 1\n"),
            ("safe_upper_b.cmd", "@echo off\nsetlocal\nEXIT /B 0\n"),
            ("safe_echo.bat", "@echo off\nsetlocal\necho exit 1\n"),
        ],
    );

    check_hazard(
        "if-errorlevel-zero",
        &[
            (
                "a.bat",
                "@echo off\nsetlocal\nif errorlevel 0 echo always true\n",
                &[3],
            ),
            (
                "b.cmd",
                "@echo off\nsetlocal\nIF NOT ERRORLEVEL 0 (\n  echo unreachable\n)\n",
                &[3],
            ),
        ],
        &[
            (
                "safe_one.bat",
                "@echo off\nsetlocal\nif errorlevel 1 exit /b 1\n",
            ),
            (
                "safe_not_one.bat",
                "@echo off\nsetlocal\nif not errorlevel 1 echo ok\n",
            ),
            (
                "safe_percent.bat",
                "@echo off\nsetlocal\nif %errorlevel% equ 0 echo ok\n",
            ),
        ],
    );
}

#[test]
fn planted_defects_percent_var_delete_cd_secrets_and_downloads() {
    check_hazard(
        "percent-var-in-block",
        &[
            (
                "a.bat",
                "@echo off\nsetlocal\nif exist a.txt (\n  set COUNT=1\n  echo %COUNT%\n)\n",
                &[5],
            ),
            (
                "b.cmd",
                "@echo off\nsetlocal\nfor %%i in (a b) do (\n  set \"CUR=%%i\"\n  echo %CUR%\n)\n",
                &[5],
            ),
            (
                "set_prompt_in_block.bat",
                "@echo off\nsetlocal\nif exist a.txt (\n  set /p \"TOKEN=TokenPrompt:\"\n  echo %TOKEN%\n)\n",
                &[5],
            ),
        ],
        &[
            (
                "delayed.bat",
                "@echo off\nsetlocal enabledelayedexpansion\nif exist a.txt (\n  set COUNT=1\n  echo !COUNT!\n)\n",
            ),
            (
                "after_block.bat",
                "@echo off\nsetlocal\nif exist a.txt (\n  set COUNT=1\n)\necho %COUNT%\n",
            ),
            (
                "read_pre_block_value.bat",
                "@echo off\nsetlocal\nif exist bin (\n  set \"PATH=%PATH%;bin\"\n)\n",
            ),
            (
                "unmodified_var.bat",
                "@echo off\nsetlocal\nset MSG=hi\nif exist a.txt (\n  echo %MSG%\n)\n",
            ),
        ],
    );

    check_hazard(
        "unguarded-destructive-delete",
        &[
            (
                "a.bat",
                "@echo off\nsetlocal\nrmdir /s /q %BUILD_DIR%\n",
                &[3],
            ),
            (
                "b.cmd",
                "@echo off\nsetlocal\nrd /S /Q \"%OUT_DIR%\\cache\"\n",
                &[3],
            ),
            (
                "c.bat",
                "@echo off\nsetlocal\ndel /s /q %TARGET%\\*.tmp\n",
                &[3],
            ),
            ("d.bat", "@echo off\nsetlocal\nerase /f /s /q %DIR%\n", &[3]),
            (
                "else_inline_del.bat",
                "@echo off\nsetlocal\nif exist a.txt (\n  echo yes\n) else del /s /f /q %DIR%\n",
                &[5],
            ),
            (
                "compound_rmdir_sq.bat",
                "@echo off\nsetlocal\nrmdir /s/q \"%X%\"\n",
                &[3],
            ),
            (
                "compound_rd_qs.bat",
                "@echo off\nsetlocal\nrd /q/s %X%\n",
                &[3],
            ),
            (
                "compound_del_fsq.bat",
                "@echo off\nsetlocal\ndel /f/s/q %X%\n",
                &[3],
            ),
            ("glued_rd_sq.bat", "@echo off\nsetlocal\nrd/s/q %X%\n", &[3]),
            (
                "glued_rmdir_s.bat",
                "@echo off\nsetlocal\nrmdir/s /q %X%\n",
                &[3],
            ),
            (
                "glued_del_fsq.bat",
                "@echo off\nsetlocal\ndel/f/s/q %X%\n",
                &[3],
            ),
            (
                "for_f_apostrophe_body.bat",
                "for /f %%a in ('echo it's') do (\n  rd /s /q %FOO%\n)\n",
                &[2],
            ),
        ],
        &[
            (
                "literal.bat",
                "@echo off\nsetlocal\nrmdir /s /q dist\ndel /s /q build\\*.tmp\n",
            ),
            (
                "script_dir.bat",
                "@echo off\nsetlocal\nrmdir /s /q \"%~dp0dist\"\ndel /s /q \"%~dp0tmp\\*.log\"\n",
            ),
            (
                "guarded_defined.bat",
                "@echo off\nsetlocal\nif defined BUILD_DIR rmdir /s /q \"%BUILD_DIR%\"\n",
            ),
            (
                "guarded_early_exit.bat",
                "@echo off\nsetlocal\nif not defined OUT_DIR exit /b 1\nrd /s /q \"%OUT_DIR%\\cache\"\n",
            ),
            (
                "guarded_empty_check.bat",
                "@echo off\nsetlocal\nif \"%TARGET%\"==\"\" exit /b 1\ndel /s /q \"%TARGET%\\*.tmp\"\n",
            ),
            (
                "non_recursive.bat",
                "@echo off\nsetlocal\ndel \"%TEMP_FILE%\"\n",
            ),
        ],
    );

    check_hazard(
        "unchecked-cd",
        &[
            ("a.bat", "@echo off\nsetlocal\ncd \"%WORK_DIR%\"\n", &[3]),
            ("b.cmd", "@echo off\nsetlocal\nchdir /d C:\\build\n", &[3]),
            (
                "glued_cd_d.bat",
                "@echo off\nsetlocal\ncd/d C:\\build\n",
                &[3],
            ),
            ("glued_cd_dotdot.bat", "@echo off\nsetlocal\ncd..\n", &[3]),
        ],
        &[
            (
                "or_exit.bat",
                "@echo off\nsetlocal\ncd /d \"%WORK_DIR%\" || exit /b 1\n",
            ),
            (
                "and_cmd.bat",
                "@echo off\nsetlocal\ncd \"%WORK_DIR%\" && dir\n",
            ),
            ("bare_cd.bat", "@echo off\nsetlocal\ncd\n"),
            ("pushd.bat", "@echo off\nsetlocal\npushd \"%WORK_DIR%\"\n"),
            (
                "next_line_err.bat",
                "@echo off\nsetlocal\ncd \"%WORK_DIR%\"\nif errorlevel 1 exit /b 1\n",
            ),
        ],
    );

    let api_secret_script = format!(
        "@echo off\nsetlocal\nset API_KEY={}{}\nset \"DB_PASSWORD={}{}\"\n",
        "live-secret-", "99887766", "super_secret_", "password"
    );
    let ghp_token = format!(
        "@echo off\nsetlocal\nset \"TOKEN={}{}\"\n",
        "ghp_", "1234567890abcdef1234567890"
    );
    let aws_token = format!(
        "@echo off\nsetlocal\necho \"{}{}\"\n",
        "AKIA", "IOSFODNN7EXAMPLE"
    );
    check_hazard(
        "hardcoded-secret",
        &[
            ("secret.bat", &api_secret_script, &[3, 4]),
            ("ghp.bat", &ghp_token, &[3]),
            ("aws.cmd", &aws_token, &[3]),
        ],
        &[
            (
                "from_var.bat",
                "@echo off\nsetlocal\nset \"API_KEY=%ENV_API_KEY%\"\n",
            ),
            (
                "path_var.bat",
                "@echo off\nsetlocal\nset \"PASSWORD_FILE=C:\\secrets\\db.txt\"\n",
            ),
            (
                "placeholder.bat",
                "@echo off\nsetlocal\nset API_KEY=changeme\nset DB_PASSWORD=<secret>\nset TOKEN_TYPE=bearer\n",
            ),
            (
                "safe_word.bat",
                "@echo off\nsetlocal\necho task-scheduler-worker-main\n",
            ),
            (
                "set_prompt_secret.bat",
                "@echo off\nsetlocal\nset /p \"API_KEY=DatabasePassword:\"\n",
            ),
            (
                "set_prompt_unquoted.bat",
                "@echo off\nsetlocal\nset /p DB_PASSWORD=EnterSecretKey:\n",
            ),
        ],
    );
    let secret_model = lower_batch("secret_non_leak.bat", &api_secret_script);
    for hazard in &secret_model.hazard_lines {
        assert!(!hazard.rule.contains("99887766"));
    }

    check_hazard(
        "insecure-tls-download",
        &[
            (
                "a.bat",
                "@echo off\nsetlocal\ncurl -k https://example.com\n",
                &[3],
            ),
            (
                "b.bat",
                "@echo off\nsetlocal\ncurl -fsSLk https://example.com\n",
                &[3],
            ),
            (
                "c.cmd",
                "@echo off\nsetlocal\ncurl --insecure https://example.com\n",
                &[3],
            ),
            (
                "d.cmd",
                "@echo off\nsetlocal\nwget --no-check-certificate https://example.com\n",
                &[3],
            ),
            (
                "e.bat",
                "@echo off\nsetlocal\npwsh -Command \"Invoke-WebRequest -SkipCertificateCheck https://example.com\"\n",
                &[3],
            ),
            (
                "f.bat",
                "@echo off\nsetlocal\ncurl -fsSLkobook.zip https://example.com\n",
                &[3],
            ),
        ],
        &[
            (
                "safe_curl.bat",
                "@echo off\nsetlocal\ncurl -fsSL https://example.com\n",
            ),
            (
                "safe_header.bat",
                "@echo off\nsetlocal\ncurl -H \"X-Flag: -k\" https://example.com\n",
            ),
            (
                "safe_attached_output_with_k.bat",
                "@echo off\nsetlocal\ncurl -obook.zip https://example.com\n",
            ),
            (
                "safe_cluster_output_with_k.bat",
                "@echo off\nsetlocal\ncurl -fsSLobook.zip https://example.com\n",
            ),
            (
                "safe_separate_output_dash_k.bat",
                "@echo off\nsetlocal\ncurl -o -k https://example.com\n",
            ),
            (
                "safe_wget.bat",
                "@echo off\nsetlocal\nwget -q https://example.com\n",
            ),
        ],
    );

    check_hazard(
        "pipe-download-to-shell",
        &[
            (
                "a.bat",
                "@echo off\nsetlocal\ncurl -fsSL https://example.com/i.bat | cmd\n",
                &[3],
            ),
            (
                "b.cmd",
                "@echo off\nsetlocal\ncurl -fsSL https://example.com/i.ps1 | pwsh\n",
                &[3],
            ),
            (
                "c.bat",
                "@echo off\nsetlocal\npowershell -Command \"irm https://example.com/i.ps1 | iex\"\n",
                &[3],
            ),
            (
                "d.bat",
                "@echo off\nsetlocal\ncertutil -urlcache -split -f https://example.com/p.bat p.bat && call p.bat\n",
                &[3],
            ),
            (
                "e.bat",
                "@echo off\nsetlocal\ncertutil -urlcache -split -f https://a x.exe && x.exe\n",
                &[3],
            ),
            (
                "f.bat",
                "@echo off\nsetlocal\ncertutil -urlcache -split -f https://a C:\\tmp\\drop.exe && .\\drop.exe\n",
                &[3],
            ),
        ],
        &[
            (
                "safe_save.bat",
                "@echo off\nsetlocal\ncurl -fsSL https://example.com/tool.zip -o tool.zip\n",
            ),
            (
                "safe_echo.bat",
                "@echo off\nsetlocal\necho \"curl https://example.com | cmd\"\n",
            ),
            (
                "safe_certutil_echo.bat",
                "@echo off\nsetlocal\ncertutil -urlcache -split -f https://a x.exe && echo done\n",
            ),
        ],
    );
}

#[test]
fn extracts_script_binaries_under_scripts_directory() {
    let path = RepoPath::new("scripts/ci.bat").unwrap();
    let text = "@echo off\nsetlocal\ncall npx --yes eslint .\nbunx vitest@2.0.0 run\npnpm --dir app exec biome check .\n";
    let bins: Vec<String> = Batch
        .file_script_binaries(&path, text)
        .into_iter()
        .map(|item| item.binary)
        .collect();
    assert_eq!(bins, vec!["biome", "eslint", "vitest"]);

    let outside = RepoPath::new("tools/ci.cmd").unwrap();
    assert!(Batch.file_script_binaries(&outside, text).is_empty());
}

#[test]
fn double_colon_in_block_counts_as_code_line_so_hazard_ratio_never_exceeds_one() {
    let src = "if exist a.txt (\n  :: broken one\n  :: broken two\n  :: broken three\n  :: broken four\n)\n";
    let model = lower_batch("ratio.bat", src);
    let double_colon_lines: Vec<u32> = model
        .hazard_lines
        .iter()
        .filter(|item| item.rule == "double-colon-in-block")
        .map(|item| item.line)
        .collect();
    assert_eq!(double_colon_lines, vec![2, 3, 4, 5]);
    let unique_hazard_lines: std::collections::BTreeSet<u32> =
        model.hazard_lines.iter().map(|item| item.line).collect();
    assert!(
        unique_hazard_lines.len() <= model.source_lines as usize,
        "unique hazard lines ({}) exceeded source_lines ({})",
        unique_hazard_lines.len(),
        model.source_lines
    );
    let ratio = unique_hazard_lines.len() as f64 / f64::from(model.source_lines);
    assert!(ratio <= 1.0, "hazard ratio exceeded 1.0: {ratio}");
}
