use std::time::{Duration, Instant};

use codeint_lang_batch::Batch;
use codeint_model::{FileModel, LanguagePlugin, LowerError, RepoPath};

const NESTING_LIMIT: usize = 256;
const LARGE_INPUT_BOUND: Duration = Duration::from_secs(30);

fn try_lower(path: &str, src: &str) -> Result<FileModel, LowerError> {
    Batch.lower(&RepoPath::new(path).unwrap(), src, None)
}

fn nested_if_blocks(depth: usize) -> String {
    let mut src = String::from("@echo off\nsetlocal\n");
    for _ in 0..depth {
        src.push_str("if 1==1 (\n");
    }
    src.push_str("echo leaf\n");
    for _ in 0..depth {
        src.push_str(")\n");
    }
    src
}

#[test]
fn paren_nesting_at_limit_lowers_and_one_past_limit_is_unparsable() {
    let at_limit = nested_if_blocks(NESTING_LIMIT);
    let model = try_lower("at_limit.bat", &at_limit).expect("at limit lowers");
    assert_eq!(model.functions.len(), 1);
    assert_eq!(model.functions[0].decision_points, NESTING_LIMIT as u32);

    let past_limit = nested_if_blocks(NESTING_LIMIT + 1);
    assert!(matches!(
        try_lower("past_limit.bat", &past_limit),
        Err(LowerError::Unparsable { .. })
    ));

    let deep = nested_if_blocks(4_000);
    assert!(matches!(
        try_lower("deep.cmd", &deep),
        Err(LowerError::Unparsable { .. })
    ));
}

#[test]
fn many_sequential_subroutines_lower_within_time_bound() {
    let mut src = String::from("@echo off\nsetlocal\n");
    let count = 5_000usize;
    for idx in 0..count {
        src.push_str(&format!("call :Sub{idx}\n"));
    }
    src.push_str("goto :eof\n");
    for idx in 0..count {
        src.push_str(&format!(":Sub{idx}\necho {idx}\ngoto :eof\n"));
    }
    let started = Instant::now();
    let model = try_lower("many.bat", &src).expect("large batch lowers");
    assert_eq!(model.functions.len(), count + 1);
    assert!(
        started.elapsed() < LARGE_INPUT_BOUND,
        "lowering took {:?}",
        started.elapsed()
    );
}

#[test]
fn malformed_and_non_ascii_inputs_never_panic_and_crlf_matches_lf() {
    let utf8_lf = "@echo off\nsetlocal\nREM café 日本語 🚀\nset \"MSG=héllo 🌍\"\nif exist \"файл.txt\" (\n  echo !MSG!\n)\n";
    let utf8_crlf = utf8_lf.replace('\n', "\r\n");
    let lf = try_lower("utf8.bat", utf8_lf).expect("utf8 lf lowers");
    let crlf = try_lower("utf8.bat", &utf8_crlf).expect("utf8 crlf lowers");
    assert_eq!(lf, crlf);

    let edge_cases = [
        "",
        "\u{feff}",
        ":",
        "::",
        "^",
        "^\n",
        "echo \"unterminated quote\n",
        "echo (unmatched paren outside block\n",
        "if\n",
        "for\n",
        "call\n",
        "goto\n",
        "set =\n",
        "%%% !!! %~ %~\n",
        "if 1==1 (REM inline)\n",
        "echo 日本語^&テスト\n",
    ];
    for (idx, src) in edge_cases.iter().enumerate() {
        let _ = try_lower(&format!("edge_{idx}.cmd"), src);
    }
}

#[test]
fn lone_cr_and_cr_only_files_keep_all_emitted_lines_within_host_line_bounds() {
    let cases = [
        "@echo off\r\r\necho hi\r\r\nset A=1\r\r\n",
        "@echo off\r\r\n@echo off\r\r\ncd build\r\r\n",
        "@echo off\nsetlocal\necho a\rb\ncd dist\r\n",
        "@echo off\recho hi\rset A=1",
    ];
    for (idx, src) in cases.iter().enumerate() {
        let host_lines = src.lines().count();
        let max_line = u32::try_from(host_lines).expect("host lines fit u32");
        let model = try_lower(&format!("cr_{idx}.bat"), src).expect("lone CR file lowers");
        assert!(model.source_lines <= max_line);
        for func in &model.functions {
            assert!(
                (1..=max_line).contains(&func.line) && (1..=max_line).contains(&func.end_line),
                "function {:?} lines {}..={} outside {max_line} for {src:?}",
                func.name,
                func.line,
                func.end_line
            );
        }
        for tok in &model.tokens {
            assert!(
                (1..=max_line).contains(&tok.line),
                "token line {} outside {max_line} for {src:?}",
                tok.line
            );
        }
        for flagged in &model.flagged_lines {
            assert!(
                (1..=max_line).contains(&flagged.line),
                "flagged line {} outside {max_line} for {src:?}",
                flagged.line
            );
        }
        for hazard in &model.hazard_lines {
            assert!(
                (1..=max_line).contains(&hazard.line),
                "hazard line {} outside {max_line} for {src:?}",
                hazard.line
            );
        }
    }
}

#[test]
fn inline_if_else_ampersand_chain_scales_linearly() {
    let mut src = String::new();
    for _ in 0..3_000 {
        src.push_str("if a==b (exit /b) else foo & ");
    }
    src.push_str("echo end\n");
    let started = Instant::now();
    let model = try_lower("many_else.bat", &src).expect("else chain lowers");
    assert_eq!(model.source_lines, 1);
    assert!(
        model
            .flagged_lines
            .iter()
            .any(|item| item.rule == "else-after-return" && item.line == 1)
    );
    assert!(
        started.elapsed() < Duration::from_secs(2),
        "3,000 inline if-else chain took {:?}",
        started.elapsed()
    );
}
