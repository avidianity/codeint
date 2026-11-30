use super::*;

fn temp_wasm(name: &str, bytes: &[u8]) -> std::path::PathBuf {
    let path =
        std::env::temp_dir().join(format!("codeint-conformance-{}-{name}", std::process::id()));
    std::fs::write(&path, bytes).expect("write temporary file");
    path
}

#[test]
fn unreadable_file_is_a_read_error() {
    let outcome = run_conformance(
        PluginKind::Language,
        Path::new("/nonexistent/plugin.wasm"),
        PluginLimits::default(),
        None,
        &[],
    );
    assert!(matches!(outcome, Err(PluginHostError::Read { .. })));
}

#[test]
fn garbage_bytes_fail_the_component_check_and_skip_the_rest() {
    let path = temp_wasm("garbage.wasm", b"not wasm");
    let report = run_conformance(
        PluginKind::Metric,
        &path,
        PluginLimits::default(),
        None,
        &[],
    )
    .expect("report");
    std::fs::remove_file(&path).expect("remove temporary file");
    assert!(!report.passed());
    assert_eq!(report.checks[0].id, "component");
    assert_eq!(report.checks[0].status, ConformanceStatus::Fail);
    assert!(report.checks[0].hint.is_some());
    assert!(
        report.checks[1..]
            .iter()
            .all(|check| check.status == ConformanceStatus::Skipped)
    );
}

#[test]
fn extension_check_rejects_empty_dotted_slashed_and_whitespace_extensions() {
    for extensions in [
        vec![],
        vec![String::new()],
        vec![".ts".to_owned()],
        vec!["a/b".to_owned()],
        vec!["a b".to_owned()],
    ] {
        let mut report = ConformanceReport {
            kind: PluginKind::Language,
            checks: Vec::new(),
            end_to_end: None,
        };
        check_extensions(&mut report, &extensions);
        assert_eq!(
            report.checks[0].status,
            ConformanceStatus::Fail,
            "{extensions:?}"
        );
    }
    let mut report = ConformanceReport {
        kind: PluginKind::Language,
        checks: Vec::new(),
        end_to_end: None,
    };
    check_extensions(&mut report, &["ts".to_owned(), "tsx".to_owned()]);
    assert_eq!(report.checks[0].status, ConformanceStatus::Pass);
}

#[test]
fn duplicate_extensions_pass_and_are_probed_once() {
    let mut report = ConformanceReport {
        kind: PluginKind::Language,
        checks: Vec::new(),
        end_to_end: None,
    };
    let extensions = ["ts".to_owned(), "ts".to_owned(), "tsx".to_owned()];
    check_extensions(&mut report, &extensions);
    assert_eq!(report.checks[0].status, ConformanceStatus::Pass);
    assert_eq!(probe_extensions(&extensions), ["ts", "tsx"]);
}

#[test]
fn built_in_probes_cover_every_extension_and_sources_once() {
    let extensions = ["aaa".to_owned(), "bbb".to_owned()];
    let sources = [ConformanceSource {
        file_name: "one.aaa".to_owned(),
        text: "x\n".to_owned(),
    }];
    let probes = built_in_probes(&extensions, &sources);
    assert_eq!(probes.len(), 8 * 2 + 1);
    for extension in &extensions {
        for index in 1..=8 {
            assert!(
                probes
                    .iter()
                    .any(|probe| probe.file_name == format!("probe-{index}.{extension}"))
            );
        }
    }
}

#[test]
fn probe_paths_never_panic_on_backslashes() {
    assert_eq!(
        probe_repo_path("a\\b.noimp", "noimp").as_str(),
        "src/a_b.noimp"
    );
    assert_eq!(probe_repo_path("..", "ts").as_str(), "src/probe.ts");
    assert!(!usable_extension("a\\b"));
    assert!(usable_extension("ts"));
}

#[test]
fn extension_check_accepts_a_backslash_extension_like_codeint_check() {
    let mut report = ConformanceReport {
        kind: PluginKind::Language,
        checks: Vec::new(),
        end_to_end: None,
    };
    check_extensions(&mut report, &["a\\b".to_owned()]);
    assert_eq!(report.checks[0].status, ConformanceStatus::Pass);
}

#[test]
fn finalize_orders_checks_and_adds_the_missing_ones_as_skipped() {
    let mut report = ConformanceReport {
        kind: PluginKind::Metric,
        checks: Vec::new(),
        end_to_end: None,
    };
    report.pass("limits", "ok");
    report.pass("component", "ok");
    report.finalize(&METRIC_CHECKS);
    let ids: Vec<&str> = report.checks.iter().map(|check| check.id).collect();
    assert_eq!(ids, METRIC_CHECKS);
    assert_eq!(report.checks[1].status, ConformanceStatus::Skipped);
}

type ListCheck = fn(&mut ConformanceReport, &[String]);

#[test]
fn duplicate_dialects_and_flagged_line_rules_fail_conformance() {
    let cases: [(&str, ListCheck); 2] = [
        ("postgres", check_dialects),
        ("redundant-pass", check_flagged_line_rules),
    ];
    for (item, check) in cases {
        for pair in [
            [item.to_owned(), item.to_owned()],
            [item.to_owned(), format!(" {item}")],
        ] {
            let mut report = ConformanceReport {
                kind: PluginKind::Language,
                checks: Vec::new(),
                end_to_end: None,
            };
            check(&mut report, &pair);
            assert_eq!(report.checks[0].status, ConformanceStatus::Fail);
            assert!(report.checks[0].message.contains(item));
        }
    }
}

#[test]
fn scope_analysis_problem_rejects_out_of_bounds_line_on_empty_probe_alongside_long_probe() {
    let probes = built_in_probes(&["hst".to_owned()], &[]);
    let mut collected = CollectedScopeArtifacts::default();
    for probe in &probes {
        let path = probe_repo_path(&probe.file_name, &probe.extension);
        collected.record(
            None,
            &path,
            SourceSet::Production,
            probe.text.lines().count(),
            b"ok".to_vec(),
        );
    }
    let empty_probe = &probes[0];
    assert!(empty_probe.text.is_empty());
    let empty_path = probe_repo_path(&empty_probe.file_name, &empty_probe.extension);
    let artifacts = &collected.by_dialect[&None];
    let line_counts = &collected.line_counts[&None];
    let listed: HashSet<String> = ["cross-file-risk".to_owned()].into_iter().collect();
    let analysis = codeint_model::ScopeAnalysis {
        extra_hazards: vec![codeint_model::FileHazards {
            path: empty_path.to_string(),
            hazard_lines: vec![HazardLine {
                line: 10,
                rule: "cross-file-risk".to_owned(),
            }],
        }],
        summaries: Vec::new(),
    };
    assert!(scope_analysis_problem("probe", analysis, artifacts, line_counts, &listed).is_some());
}

#[test]
fn scope_analysis_problem_rejects_non_artifact_path_and_out_of_bounds_line() {
    let artifacts = vec![FileScopeArtifact {
        path: "src/a.hst".to_owned(),
        source_set: SourceSet::Production,
        artifact: b"ok".to_vec(),
    }];
    let mut line_counts = BTreeMap::new();
    line_counts.insert("src/a.hst".to_owned(), 5);
    let listed: HashSet<String> = ["cross-file-risk".to_owned()].into_iter().collect();

    let bad_path = codeint_model::ScopeAnalysis {
        extra_hazards: vec![codeint_model::FileHazards {
            path: "not/in/artifacts.hst".to_owned(),
            hazard_lines: vec![HazardLine {
                line: 1,
                rule: "cross-file-risk".to_owned(),
            }],
        }],
        summaries: Vec::new(),
    };
    assert!(scope_analysis_problem("probe", bad_path, &artifacts, &line_counts, &listed).is_some());

    let bad_line = codeint_model::ScopeAnalysis {
        extra_hazards: vec![codeint_model::FileHazards {
            path: "src/a.hst".to_owned(),
            hazard_lines: vec![HazardLine {
                line: 4_000_000_000,
                rule: "cross-file-risk".to_owned(),
            }],
        }],
        summaries: Vec::new(),
    };
    assert!(scope_analysis_problem("probe", bad_line, &artifacts, &line_counts, &listed).is_some());
}
