use super::finding_id_lock_problems;

fn snapshot_json(suite: &str, hash: &str, metric: Option<(&str, u32, &str)>) -> String {
    let metric_body = match metric {
        Some((name, version, ids_json)) => {
            format!("\"{name}\": {{\"metric_version\": {version}, \"finding_ids\": {ids_json}}}")
        }
        None => String::new(),
    };
    format!(
        "{{\"schema_version\": 1, \"suites\": {{\"{suite}\": {{\"input_hash\": \"{hash}\", \"metrics\": {{{metric_body}}}}}}}}}"
    )
}

#[test]
fn enforces_finding_id_stability_version_monotonicity_and_append_only_suites() {
    let base = snapshot_json(
        "dart",
        "0123456789abcdef",
        Some(("production.duplication", 2, "[\"aaaaaaaaaaaaaaaa\"]")),
    );
    let rejection_cases = [
        (
            "unbumped drift",
            snapshot_json(
                "dart",
                "0123456789abcdef",
                Some(("production.duplication", 2, "[\"bbbbbbbbbbbbbbbb\"]")),
            ),
            &[
                "dart/production.duplication",
                "without bumping metric_version (still 2)",
            ][..],
        ),
        (
            "version decrease",
            snapshot_json(
                "dart",
                "0123456789abcdef",
                Some(("production.duplication", 1, "[\"aaaaaaaaaaaaaaaa\"]")),
            ),
            &["lowered metric_version"][..],
        ),
        (
            "suite rename",
            snapshot_json(
                "dart_v2",
                "0123456789abcdef",
                Some(("production.duplication", 2, "[\"bbbbbbbbbbbbbbbb\"]")),
            ),
            &["removed suite \"dart\""][..],
        ),
        (
            "metric removal",
            snapshot_json("dart", "0123456789abcdef", None),
            &["removed Metric dart/production.duplication"][..],
        ),
        (
            "input hash mutation and lower version",
            snapshot_json(
                "dart",
                "fedcba9876543210",
                Some(("production.duplication", 1, "[\"cccccccccccccccc\"]")),
            ),
            &[
                "changed input_hash of existing suite \"dart\"",
                "lowered metric_version",
            ][..],
        ),
    ];
    for (label, head, needles) in rejection_cases {
        let problems = finding_id_lock_problems(&base, &head).expect("parse snapshots");
        let joined = problems.join("\n");
        for needle in needles {
            assert!(
                joined.contains(needle),
                "{label}: expected {needle:?} in {joined:?}"
            );
        }
    }

    let bumped = snapshot_json(
        "dart",
        "0123456789abcdef",
        Some(("production.duplication", 3, "[\"bbbbbbbbbbbbbbbb\"]")),
    );
    assert!(
        finding_id_lock_problems(&base, &bumped)
            .expect("parse bumped")
            .is_empty()
    );

    let extended = r#"{
  "schema_version": 1,
  "suites": {
    "dart": {
      "input_hash": "0123456789abcdef",
      "metrics": {
        "production.duplication": {
          "metric_version": 2,
          "finding_ids": ["aaaaaaaaaaaaaaaa"]
        }
      }
    },
    "rust": {
      "input_hash": "1111222233334444",
      "metrics": {
        "production.duplication": {
          "metric_version": 2,
          "finding_ids": ["dddddddddddddddd"]
        }
      }
    }
  }
}"#;
    assert!(
        finding_id_lock_problems(&base, extended)
            .expect("parse extended")
            .is_empty()
    );

    let malformed = snapshot_json(
        "dart",
        "0123456789abcdef",
        Some(("production.duplication", 2, "[123]")),
    );
    let err = finding_id_lock_problems(&base, &malformed).expect_err("must reject number");
    assert!(err.contains("non-string entry in finding_ids"));
}
