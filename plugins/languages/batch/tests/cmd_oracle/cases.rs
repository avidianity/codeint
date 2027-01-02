use crate::harness::{BatchCmdCase, CmdExpectation, CodeintFact, ExpectedDifference};

type DecisionDiffRow = (
    &'static str,
    &'static str,
    &'static [&'static str],
    u32,
    u32,
    &'static str,
);

pub(crate) fn all_cases() -> Vec<BatchCmdCase> {
    let mut cases = Vec::new();
    cases.extend(baseline_cases());
    cases.extend(caret_cases());
    cases.extend(delimiter_and_help_cases());
    cases.extend(block_cases());
    cases.extend(label_matching_cases());
    cases.extend(conflict_cases());
    cases
}

fn markers_case(
    id: &'static str,
    script: impl Into<String>,
    markers: Vec<&'static str>,
    cmd_fact: CodeintFact,
    expected_difference: Option<ExpectedDifference>,
) -> BatchCmdCase {
    BatchCmdCase {
        id,
        script: script.into(),
        expected_cmd: CmdExpectation::Markers {
            markers,
            require_success: true,
        },
        cmd_fact,
        expected_difference,
    }
}

fn decision_diff_cases(ticket: u32, rows: &[DecisionDiffRow]) -> Vec<BatchCmdCase> {
    rows.iter()
        .map(
            |&(id, script, markers, cmd_decisions, codeint_decisions, note)| {
                markers_case(
                    id,
                    script,
                    markers.to_vec(),
                    CodeintFact::DecisionPoints(cmd_decisions),
                    Some(ExpectedDifference {
                        ticket,
                        codeint_actual: CodeintFact::DecisionPoints(codeint_decisions),
                        note,
                    }),
                )
            },
        )
        .collect()
}

fn call_label_script(call_stmt: &str, label_line: &str) -> String {
    format!(
        "@echo off\r\n{call_stmt}\r\ngoto :eof\r\n{label_line}\r\necho MARKER:CALLED\r\ngoto :eof\r\n"
    )
}

fn call_diff_cases(
    rows: &[(&'static str, &'static str, &'static str, &'static str)],
) -> Vec<BatchCmdCase> {
    rows.iter()
        .map(|&(id, call_stmt, label_line, note)| {
            markers_case(
                id,
                call_label_script(call_stmt, label_line),
                vec!["MARKER:CALLED"],
                CodeintFact::SubroutineCalled { called: true },
                Some(ExpectedDifference {
                    ticket: 1004,
                    codeint_actual: CodeintFact::SubroutineCalled { called: false },
                    note,
                }),
            )
        })
        .collect()
}

fn baseline_cases() -> Vec<BatchCmdCase> {
    vec![
        markers_case(
            "baseline_if_true",
            "@echo off\r\nif 1==1 echo MARKER:IF_TRUE\r\n",
            vec!["MARKER:IF_TRUE"],
            CodeintFact::DecisionPoints(1),
            None,
        ),
        markers_case(
            "baseline_for_loop",
            "@echo off\r\nfor %%a in (one two) do echo MARKER:%%a\r\n",
            vec!["MARKER:one", "MARKER:two"],
            CodeintFact::DecisionPoints(1),
            None,
        ),
        markers_case(
            "baseline_and_or_chain",
            "@echo off\r\nver >nul && echo MARKER:AND_OK\r\nverify other 2>nul || echo MARKER:OR_OK\r\n",
            vec!["MARKER:AND_OK", "MARKER:OR_OK"],
            CodeintFact::DecisionPoints(2),
            None,
        ),
        markers_case(
            "baseline_call_subroutine",
            call_label_script("call :helper", ":helper"),
            vec!["MARKER:CALLED"],
            CodeintFact::SubroutineCalled { called: true },
            None,
        ),
        markers_case(
            "baseline_rem_single_arg_caret_joins",
            "@echo off\r\nrem foo^\r\nif 1==1 echo MARKER:SHOULD_NOT_RUN\r\necho MARKER:DONE\r\n",
            vec!["MARKER:DONE"],
            CodeintFact::DecisionPoints(0),
            None,
        ),
    ]
}

fn caret_cases() -> Vec<BatchCmdCase> {
    let mut cases = decision_diff_cases(
        1001,
        &[
            (
                "caret_escapes_first_ampersand_of_and_and",
                "@echo off\r\necho MARKER:A ^\r\n&& echo MARKER:B\r\n",
                &["MARKER:A &", "MARKER:B"],
                0,
                1,
                "trailing caret escapes first ampersand of &&",
            ),
            (
                "caret_after_amp_escapes_space_before_for",
                "@echo off\r\necho MARKER:A &^\r\n for %%A in (a) do echo MARKER:LOOP_%%A\r\necho MARKER:DONE\r\nexit /b 0\r\n",
                &["MARKER:A", "MARKER:DONE"],
                0,
                1,
                "trailing caret escapes leading space before for",
            ),
            (
                "rem_space_caret_does_not_join_next_line",
                "@echo off\r\nrem foo ^\r\nif 1==1 echo MARKER:AFTER_REM\r\n",
                &["MARKER:AFTER_REM"],
                1,
                0,
                "rem with space before trailing caret does not join next line",
            ),
            (
                "double_colon_caret_joins_next_line",
                "@echo off\r\n:: c ^\r\nif 1==1 echo MARKER:SHOULD_NOT_RUN\r\necho MARKER:DONE\r\n",
                &["MARKER:DONE"],
                0,
                1,
                "double-colon line ending in caret joins next line",
            ),
            (
                "label_caret_fallthrough",
                "@echo off\r\n:lab ^\r\nif 1==1 echo MARKER:FALLTHROUGH\r\necho MARKER:DONE\r\n",
                &["MARKER:DONE"],
                0,
                1,
                "label line ending in caret joins next line on fallthrough",
            ),
        ],
    );
    cases.push(markers_case(
        "label_caret_called",
        "@echo off\r\ncall :lab\r\ngoto :eof\r\n:lab ^\r\nif 1==1 echo MARKER:CALLED\r\ngoto :eof\r\n",
        vec!["MARKER:CALLED"],
        CodeintFact::SubroutineDecisions {
            name_lower: ":lab",
            decision_points: 1,
        },
        None,
    ));
    cases
}

fn delimiter_and_help_cases() -> Vec<BatchCmdCase> {
    decision_diff_cases(
        1002,
        &[
            (
                "leading_delimiters_before_if",
                "@echo off\r\n,;= if 1==1 echo MARKER:LEADING_DELIM\r\n",
                &["MARKER:LEADING_DELIM"],
                1,
                0,
                "leading comma, semicolon, and equals before if",
            ),
            (
                "tab_and_vertical_tab_before_if",
                "@echo off\r\n\t\x0bif 1==1 echo MARKER:VTAB_IF\r\n",
                &["MARKER:VTAB_IF"],
                1,
                0,
                "tab and vertical tab before if",
            ),
            (
                "if_glued_open_paren_comparison",
                "@echo off\r\nif(1==1) (echo MARKER:THEN) else echo MARKER:ELSE\r\n",
                &["MARKER:ELSE"],
                1,
                0,
                "open paren ends if keyword",
            ),
            (
                "if_glued_open_paren_equal_sides",
                "@echo off\r\nif(a)==(a) echo MARKER:PAREN_EQ\r\n",
                &["MARKER:PAREN_EQ"],
                1,
                0,
                "open paren ends if keyword with equal parenthesized operands",
            ),
            (
                "if_semicolon_delimiter",
                "@echo off\r\nif;a==a echo MARKER:IF_SEMI\r\n",
                &["MARKER:IF_SEMI"],
                1,
                0,
                "semicolon ends if keyword",
            ),
            (
                "for_comma_delimiter",
                "@echo off\r\nfor,%%a in (d) do echo MARKER:FOR_%%a\r\n",
                &["MARKER:FOR_d"],
                1,
                0,
                "comma ends for keyword",
            ),
            (
                "if_slash_i_is_plain_command",
                "@echo off\r\nif/i a==a echo MARKER:SHOULD_NOT_RUN 2>nul\r\necho MARKER:DONE\r\nexit /b 0\r\n",
                &["MARKER:DONE"],
                0,
                1,
                "slash does not end if keyword",
            ),
            (
                "for_slash_l_is_plain_command",
                "@echo off\r\nfor/l %%a in (1,1,2) do echo MARKER:LOOP_%%a 2>nul\r\necho MARKER:DONE\r\nexit /b 0\r\n",
                &["MARKER:DONE"],
                0,
                1,
                "slash does not end for keyword",
            ),
            (
                "if_dot_exe_is_plain_command",
                "@echo off\r\nif.exe a==a echo MARKER:SHOULD_NOT_RUN 2>nul\r\necho MARKER:DONE\r\nexit /b 0\r\n",
                &["MARKER:DONE"],
                0,
                1,
                "dot does not end if keyword",
            ),
            (
                "if_help_switch_with_and",
                "@echo off\r\nif /? && echo MARKER:IF_HELP_AND\r\n",
                &["MARKER:IF_HELP_AND"],
                1,
                2,
                "if /? prints help and runs following && without conditional if",
            ),
            (
                "for_help_switch_with_and",
                "@echo off\r\nfor /? && echo MARKER:FOR_HELP_AND\r\n",
                &["MARKER:FOR_HELP_AND"],
                1,
                2,
                "for /? prints help and runs following && without for loop",
            ),
            (
                "rem_help_switch_with_and",
                "@echo off\r\nrem /? && echo MARKER:REM_HELP_AND\r\n",
                &["MARKER:REM_HELP_AND"],
                1,
                0,
                "rem /? prints help and runs following &&",
            ),
        ],
    )
}

fn block_cases() -> Vec<BatchCmdCase> {
    decision_diff_cases(
        1003,
        &[
            (
                "rem_close_paren_else_if_in_block",
                "@echo off\r\nif 1==1 (\r\n    REM ) else if 1==2 (\r\n    echo MARKER:IN_BLOCK\r\n)\r\n",
                &["MARKER:IN_BLOCK"],
                1,
                2,
                "REM inside block hides closing paren on its line",
            ),
            (
                "label_followed_by_label_and_in_block",
                "@echo off\r\nif 1==1 (\r\n    :x\r\n    :y 2>nul && echo MARKER:AND || echo MARKER:OR\r\n)\r\nexit /b 0\r\n",
                &["MARKER:OR"],
                3,
                1,
                "line after label inside block parses as command with operators",
            ),
            (
                "label_followed_by_paren_if_in_block",
                "@echo off\r\nif 1==1 (\r\n    :x\r\n    (if 1==1 echo MARKER:INNER_IF)\r\n)\r\necho MARKER:DONE\r\nexit /b 0\r\n",
                &["MARKER:DONE"],
                1,
                2,
                "open paren right after label inside block does not open a nested block",
            ),
        ],
    )
}

fn label_matching_cases() -> Vec<BatchCmdCase> {
    let mut cases = call_diff_cases(&[
        (
            "call_double_colon_finds_label",
            "call ::a",
            ":a",
            "call ::a finds :a",
        ),
        (
            "call_plus_suffix_finds_label",
            "call :a+x",
            ":a",
            "call :a+x finds :a",
        ),
        (
            "call_equals_suffix_finds_label",
            "call :a=1",
            ":a",
            "call :a=1 finds :a",
        ),
        (
            "call_colon_suffix_finds_label",
            "call :a:b",
            ":a",
            "call :a:b finds :a",
        ),
        (
            "call_semicolon_prefix_finds_label",
            "call ;:a",
            ":a",
            "call ;:a finds :a",
        ),
        (
            "call_finds_space_after_colon_label",
            "call :a",
            ": a",
            "call :a finds : a",
        ),
        (
            "call_finds_semicolon_before_colon_label",
            "call :a",
            ";:a",
            "call :a finds ;:a",
        ),
        (
            "call_finds_caret_escaped_label",
            "call :ab",
            ":a^b",
            "call :ab finds :a^b",
        ),
    ]);
    cases.push(markers_case(
        "call_does_not_find_paren_in_label_name",
        "@echo off\r\ncall :a\r\necho MARKER:DONE\r\nexit /b 0\r\n:a(x)\r\necho MARKER:CALLED\r\ngoto :eof\r\n",
        vec!["MARKER:DONE"],
        CodeintFact::SubroutineCalled { called: false },
        Some(ExpectedDifference {
            ticket: 1004,
            codeint_actual: CodeintFact::SubroutineCalled { called: true },
            note: "open paren does not end a label name",
        }),
    ));
    cases
}

fn build_lf_512_boundary_script() -> String {
    let header = "@echo off\ncall :target\necho MARKER:DONE\nexit /b 0\n";
    let pad_prefix = "rem ";
    let pad_len = 510 - header.len() - pad_prefix.len() - 1;
    let mut script = String::with_capacity(600);
    script.push_str(header);
    script.push_str(pad_prefix);
    script.extend(std::iter::repeat_n('x', pad_len));
    script.push_str("\n:target\necho MARKER:FOUND\ngoto :eof\n");
    script
}

fn conflict_cases() -> Vec<BatchCmdCase> {
    vec![
        markers_case(
            "conflict_and_binds_tighter_than_or",
            "@echo off\r\nver >nul || echo MARKER:OR && echo MARKER:AND\r\necho MARKER:DONE\r\n",
            vec!["MARKER:DONE"],
            CodeintFact::DecisionPoints(2),
            None,
        ),
        markers_case(
            "conflict_duplicate_label_picks_next_after_call",
            "@echo off\r\ngoto :start\r\n:dup\r\necho MARKER:FIRST\r\ngoto :eof\r\n:start\r\ncall :dup\r\ngoto :eof\r\n:dup\r\necho MARKER:SECOND\r\ngoto :eof\r\n",
            vec!["MARKER:SECOND"],
            CodeintFact::SubroutineAtLine {
                name_lower: ":dup",
                line: Some(9),
            },
            Some(ExpectedDifference {
                ticket: 1004,
                codeint_actual: CodeintFact::SubroutineAtLine {
                    name_lower: ":dup",
                    line: Some(3),
                },
                note: "duplicate label search starts after current statement",
            }),
        ),
        BatchCmdCase {
            id: "conflict_for_f_unescaped_space_is_syntax_error",
            script: "@echo off\r\nfor /f tokens^=1^,2 delims^=, %%a in (\"x,y\") do echo MARKER:%%a_%%b\r\necho MARKER:AFTER\r\n".to_owned(),
            expected_cmd: CmdExpectation::ParseRejected {
                forbidden_markers: vec!["MARKER:x_y", "MARKER:AFTER"],
            },
            cmd_fact: CodeintFact::LowersWithoutPanic,
            expected_difference: None,
        },
        markers_case(
            "conflict_for_f_escaped_space_parses_and_runs",
            "@echo off\r\nfor /f tokens^=1^,2^ delims^=, %%a in (\"x,y\") do echo MARKER:%%a_%%b\r\n",
            vec!["MARKER:x_y"],
            CodeintFact::DecisionPoints(1),
            None,
        ),
        markers_case(
            "conflict_lone_close_paren_hides_line",
            "@echo off\r\n) if 1==1 echo MARKER:HIDDEN_IF\r\necho MARKER:AFTER_LONE_PAREN\r\n",
            vec!["MARKER:AFTER_LONE_PAREN"],
            CodeintFact::DecisionPoints(0),
            None,
        ),
        markers_case(
            "conflict_for_f_bad_options_parse_ok_until_runtime",
            "@echo off\r\nif 1==2 (\r\n    for /f \"tokens=0\" %%a in (\"x\") do echo MARKER:LOOP\r\n)\r\necho MARKER:PARSED_OK\r\n",
            vec!["MARKER:PARSED_OK"],
            CodeintFact::DecisionPoints(2),
            None,
        ),
        markers_case(
            "conflict_lf_label_spanning_512_byte_boundary",
            build_lf_512_boundary_script(),
            vec!["MARKER:DONE"],
            CodeintFact::LowersWithoutPanic,
            None,
        ),
    ]
}
