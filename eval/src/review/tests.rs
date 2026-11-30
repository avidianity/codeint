use super::*;

fn sample(category: AuditCategory, items: &[&str]) -> AuditSample {
    AuditSample {
        category,
        seed: "00".to_owned(),
        population: items.len() as u64,
        items: items.iter().map(|item| (*item).to_owned()).collect(),
    }
}

fn verdict(category: AuditCategory, item: &str, judgement: Judgement) -> Verdict {
    Verdict {
        category,
        item: item.to_owned(),
        verdict: judgement,
        note: String::new(),
    }
}

#[test]
fn a_review_counts_false_positives_and_unreviewed_items_per_category() {
    let samples = [
        sample(AuditCategory::FlaggedLines, &["a", "b", "c", "d"]),
        sample(AuditCategory::OrphanFiles, &["x"]),
    ];
    let file = VerdictFile {
        reviewer: "agent".to_owned(),
        verdicts: vec![
            verdict(AuditCategory::FlaggedLines, "a", Judgement::Correct),
            verdict(AuditCategory::FlaggedLines, "b", Judgement::FalsePositive),
            verdict(AuditCategory::FlaggedLines, "c", Judgement::Correct),
            verdict(
                AuditCategory::FlaggedLines,
                "gone",
                Judgement::FalsePositive,
            ),
        ],
    };
    let review = review_samples(&samples, &file);
    assert_eq!(review.reviewer, "agent");
    let flagged = &review.categories[0];
    assert_eq!(
        (flagged.sampled, flagged.reviewed, flagged.false_positives),
        (4, 3, 1)
    );
    assert!((flagged.false_positive_percent - 100.0 / 3.0).abs() < 1e-9);
    let orphans = &review.categories[1];
    assert_eq!((orphans.sampled, orphans.reviewed), (1, 0));
    assert_eq!(orphans.false_positive_percent, 0.0);
}

fn write_verdict_file(verdicts: Vec<Verdict>) -> (tempfile::TempDir, std::path::PathBuf) {
    let dir = tempfile::tempdir().expect("tempdir");
    let path = dir.path().join("verdicts.json");
    let file = VerdictFile {
        reviewer: "agent".to_owned(),
        verdicts,
    };
    std::fs::write(&path, serde_json::to_string(&file).expect("json")).expect("write");
    (dir, path)
}

#[test]
fn load_verdicts_rejects_empty_and_trivially_short_notes() {
    for bad_note in ["", "   ", "ok", "looks fine"] {
        let (_dir, path) = write_verdict_file(vec![Verdict {
            category: AuditCategory::OrphanFiles,
            item: "owner/repo src/a.py unreferenced".to_owned(),
            verdict: Judgement::FalsePositive,
            note: bad_note.to_owned(),
        }]);
        let error =
            load_verdicts(&path).expect_err(&format!("expected rejection for `{bad_note}`"));
        assert!(matches!(error, EvaluationError::Manifest { .. }));
    }
}

#[test]
fn load_verdicts_rejects_mass_duplicated_boilerplate_notes() {
    let boilerplate = "File belongs to a framework convention or dynamic loader.";
    let verdicts = (0..10)
        .map(|index| Verdict {
            category: AuditCategory::OrphanFiles,
            item: format!("owner/repo src/f{index}.py unreferenced"),
            verdict: Judgement::FalsePositive,
            note: if index % 2 == 0 {
                boilerplate.to_owned()
            } else {
                format!("  {}  ", boilerplate.to_uppercase())
            },
        })
        .collect();
    let (_dir, path) = write_verdict_file(verdicts);
    let error = load_verdicts(&path).expect_err("duplicated boilerplate must fail");
    assert!(matches!(error, EvaluationError::Manifest { .. }));
}

#[test]
fn load_verdicts_rejects_high_duplicate_ratio_in_smaller_category() {
    let repeated = "Generic framework entrypoint not modeled statically.";
    let verdicts = vec![
        Verdict {
            category: AuditCategory::FlaggedLines,
            item: "owner/repo src/a.py:1 rule".to_owned(),
            verdict: Judgement::FalsePositive,
            note: repeated.to_owned(),
        },
        Verdict {
            category: AuditCategory::FlaggedLines,
            item: "owner/repo src/b.py:2 rule".to_owned(),
            verdict: Judgement::FalsePositive,
            note: repeated.to_owned(),
        },
        Verdict {
            category: AuditCategory::FlaggedLines,
            item: "owner/repo src/c.py:3 rule".to_owned(),
            verdict: Judgement::FalsePositive,
            note: repeated.to_owned(),
        },
        Verdict {
            category: AuditCategory::FlaggedLines,
            item: "owner/repo src/d.py:4 rule".to_owned(),
            verdict: Judgement::Correct,
            note: "Confirmed redundant else after early return in handler.".to_owned(),
        },
    ];
    let (_dir, path) = write_verdict_file(verdicts);
    let error = load_verdicts(&path).expect_err("3 of 4 identical notes must fail");
    assert!(matches!(error, EvaluationError::Manifest { .. }));
}

#[test]
fn load_verdicts_accepts_published_stratified_audit_verdicts() {
    let published =
        std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../docs/evaluation-audit.json");
    let loaded = load_verdicts(&published).expect("published stratified audit file must pass");
    assert_eq!(loaded.verdicts.len(), 300);
}

#[test]
fn load_verdicts_accepts_varied_concrete_notes() {
    let notes = [
        "Loaded dynamically via importlib in cli/plugins.py.",
        "Registered as a Django migration discovered by filename.",
        "Entry point declared in pyproject.toml console_scripts.",
        "Unused legacy helper removed from imports in commit abc123.",
        "Next.js App Router page discovered by filesystem routing.",
    ];
    let verdicts = notes
        .into_iter()
        .enumerate()
        .map(|(index, note)| Verdict {
            category: AuditCategory::OrphanFiles,
            item: format!("owner/repo src/f{index}.py unreferenced"),
            verdict: Judgement::FalsePositive,
            note: note.to_owned(),
        })
        .collect();
    let (_dir, path) = write_verdict_file(verdicts);
    let loaded = load_verdicts(&path).expect("concrete notes should pass");
    assert_eq!(loaded.verdicts.len(), 5);
}

fn noted_verdict(category: AuditCategory, item: &str, judgement: Judgement, note: &str) -> Verdict {
    Verdict {
        category,
        item: item.to_owned(),
        verdict: judgement,
        note: note.to_owned(),
    }
}

fn assert_verdicts_rejected(verdicts: Vec<Verdict>, reason: &str) {
    let (_dir, path) = write_verdict_file(verdicts);
    let error = load_verdicts(&path).expect_err(reason);
    assert!(matches!(error, EvaluationError::Manifest { .. }));
}

#[test]
fn load_verdicts_rejects_duplicate_category_item_keys() {
    assert_verdicts_rejected(
        vec![
            noted_verdict(
                AuditCategory::FlaggedLines,
                "owner/repo src/a.py:1 rule",
                Judgement::Correct,
                "Confirmed redundant else after early return in handler.",
            ),
            noted_verdict(
                AuditCategory::FlaggedLines,
                "owner/repo src/a.py:1 rule",
                Judgement::Correct,
                "Duplicate entry added to pad the category denominator.",
            ),
        ],
        "duplicate category+item key must fail",
    );
}

#[test]
fn load_verdicts_rejects_three_of_three_identical_notes() {
    let repeated = "Generic framework entrypoint not modeled statically.";
    let verdicts = (0..3)
        .map(|index| {
            noted_verdict(
                AuditCategory::OrphanFiles,
                &format!("owner/repo src/f{index}.py unreferenced"),
                Judgement::FalsePositive,
                repeated,
            )
        })
        .collect();
    assert_verdicts_rejected(verdicts, "3 of 3 identical notes must fail");
}

#[test]
fn load_verdicts_rejects_low_unique_note_diversity_across_repeated_templates() {
    let verdicts = (0..100)
        .map(|index| {
            let template = index / 4;
            noted_verdict(
                AuditCategory::SourceSets,
                &format!("owner/repo src/f{index:03}.py production"),
                Judgement::Correct,
                &format!(
                    "Template boilerplate explanation number {template:02} for production source."
                ),
            )
        })
        .collect();
    assert_verdicts_rejected(verdicts, "25 templates repeated 4 times each must fail");
}
