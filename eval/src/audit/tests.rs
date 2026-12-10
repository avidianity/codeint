use std::collections::{BTreeMap, BTreeSet};

use codeint_model::SourceSet;

use super::*;

fn single_repo_candidates(count: usize) -> Vec<AuditCandidate> {
    (0..count)
        .map(|index| AuditCandidate {
            language: "python".to_owned(),
            repository: "owner/repo".to_owned(),
            item: format!("owner/repo finding {index:03}"),
        })
        .collect()
}

fn orphan_report(count: usize) -> serde_json::Value {
    let findings: Vec<serde_json::Value> = (0..count)
        .map(|index| {
            serde_json::json!({
                "path": format!("src/file_{index:04}.py"),
                "kind": "unreferenced"
            })
        })
        .collect();
    serde_json::json!({
        "source_sets": {
            "production": {
                "verbosity": { "findings": [] },
                "orphan_files": { "findings": findings }
            }
        }
    })
}

fn full_report(prefix: &str, count: usize) -> (serde_json::Value, Vec<LoweredFile>) {
    let verbosity: Vec<serde_json::Value> = (0..count)
        .map(|index| {
            serde_json::json!({
                "path": format!("src/{prefix}_{index:03}.py"),
                "line": index + 1,
                "rule": "else-after-return"
            })
        })
        .collect();
    let orphans: Vec<serde_json::Value> = (0..count)
        .map(|index| {
            serde_json::json!({
                "path": format!("src/{prefix}_{index:03}.py"),
                "kind": "unreferenced"
            })
        })
        .collect();
    let lowered: Vec<LoweredFile> = (0..count)
        .map(|index| LoweredFile {
            path: format!("src/{prefix}_{index:03}.py"),
            outcome: LoweredOutcome::Measured {
                source_set: SourceSet::Production,
                functions: Vec::new(),
                imports: BTreeSet::new(),
                rejected_statements: 0,
            },
        })
        .collect();
    let report = serde_json::json!({
        "source_sets": {
            "production": {
                "verbosity": { "findings": verbosity },
                "orphan_files": { "findings": orphans }
            }
        }
    });
    (report, lowered)
}

#[test]
fn stratified_sample_is_deterministic_for_a_seed_and_ignores_input_order() {
    let forward = stratified_sample(
        single_repo_candidates(500),
        AuditCategory::OrphanFiles,
        42,
        100,
    );
    let mut reversed_input = single_repo_candidates(500);
    reversed_input.reverse();
    assert_eq!(
        forward,
        stratified_sample(reversed_input, AuditCategory::OrphanFiles, 42, 100)
    );
    assert_eq!(forward.len(), 100);
    assert_ne!(
        forward,
        stratified_sample(
            single_repo_candidates(500),
            AuditCategory::OrphanFiles,
            43,
            100
        )
    );
    let unique: BTreeSet<&String> = forward.iter().collect();
    assert_eq!(unique.len(), 100);
}

#[test]
fn stratified_sample_keeps_every_item_of_a_small_single_repository_population() {
    let mut sample =
        stratified_sample(single_repo_candidates(7), AuditCategory::SourceSets, 9, 100);
    sample.sort();
    let expected: Vec<String> = single_repo_candidates(7)
        .into_iter()
        .map(|candidate| candidate.item)
        .collect();
    assert_eq!(sample, expected);
}

#[test]
fn seed_depends_on_the_set_of_commits_not_their_order() {
    let first = vec!["b".repeat(40), "a".repeat(40)];
    let second = vec!["a".repeat(40), "b".repeat(40)];
    assert_eq!(seed_for(&first), seed_for(&second));
    assert_ne!(seed_for(&first), seed_for(&["c".repeat(40)]));
}

#[test]
fn polyglot_duplicate_repository_commits_and_findings_are_deduplicated() {
    let sha = "a".repeat(40);
    assert_eq!(
        seed_for(&[sha.clone(), sha.clone()]),
        seed_for(std::slice::from_ref(&sha))
    );
    let report = serde_json::json!({
        "source_sets": {
            "production": {
                "verbosity": {
                    "findings": [{"path": "src/a.py", "line": 4, "rule": "else-after-return"}]
                },
                "orphan_files": {
                    "findings": [{"path": "src/dead.py", "kind": "unreferenced"}]
                }
            }
        }
    });
    let mut pop = AuditPopulation::default();
    pop.add_repository("python", "owner/polyglot", &sha, &report, &[]);
    pop.add_repository("typescript", "owner/polyglot", &sha, &report, &[]);
    let samples = pop.draw(10);
    let flagged = samples
        .iter()
        .find(|s| s.category == AuditCategory::FlaggedLines)
        .expect("flagged sample");
    let orphans = samples
        .iter()
        .find(|s| s.category == AuditCategory::OrphanFiles)
        .expect("orphan sample");
    assert_eq!(flagged.population, 1);
    assert_eq!(flagged.items.len(), 1);
    assert_eq!(orphans.population, 1);
    assert_eq!(orphans.items.len(), 1);
}

#[test]
fn heavily_skewed_population_honors_per_repository_cap_and_covers_all_languages_and_repositories() {
    let languages = ["go", "python", "rust"];
    let mut forward = AuditPopulation::default();
    let mut reversed = AuditPopulation::default();
    let mut entries: Vec<(&str, String, String, usize)> =
        vec![("python", "giant/monorepo".to_owned(), "0".repeat(40), 900)];
    for index in 1..10 {
        let language = languages[index % languages.len()];
        entries.push((
            language,
            format!("{language}/repo-{index}"),
            format!("{index:040}"),
            10,
        ));
    }
    for (language, repo, sha, count) in &entries {
        forward.add_repository(language, repo, sha, &orphan_report(*count), &[]);
    }
    for (language, repo, sha, count) in entries.iter().rev() {
        reversed.add_repository(language, repo, sha, &orphan_report(*count), &[]);
    }
    let samples = forward.draw(50);
    let reversed_samples = reversed.draw(50);
    let orphans = samples
        .iter()
        .find(|s| s.category == AuditCategory::OrphanFiles)
        .expect("orphan sample");
    let reversed_orphans = reversed_samples
        .iter()
        .find(|s| s.category == AuditCategory::OrphanFiles)
        .expect("reversed orphan sample");
    assert_eq!(orphans, reversed_orphans);
    assert_eq!(orphans.population, 990);
    assert_eq!(orphans.items.len(), 50);
    let mut repo_counts: BTreeMap<&str, usize> = BTreeMap::new();
    let mut language_counts: BTreeMap<&str, usize> = BTreeMap::new();
    for item in &orphans.items {
        let repo = item.split(' ').next().expect("repo prefix");
        *repo_counts.entry(repo).or_default() += 1;
        let language = if repo == "giant/monorepo" {
            "python"
        } else {
            repo.split('/').next().expect("language prefix")
        };
        *language_counts.entry(language).or_default() += 1;
    }
    assert_eq!(repo_counts.len(), 10);
    assert_eq!(language_counts.len(), 3);
    for (repo, count) in &repo_counts {
        assert!(
            *count <= MAX_ITEMS_PER_REPOSITORY,
            "repository {repo} exceeded per-repository cap with {count} items"
        );
    }
}

#[test]
fn all_three_categories_stratify_across_languages_and_repositories() {
    let mut pop = AuditPopulation::default();
    let specs = [
        ("go", "go/alpha", "1".repeat(40), 40),
        ("python", "py/beta", "2".repeat(40), 40),
        ("rust", "rs/gamma", "3".repeat(40), 40),
        ("typescript", "ts/delta", "4".repeat(40), 40),
    ];
    for (language, repo, sha, count) in specs {
        let (report, lowered) = full_report(language, count);
        pop.add_repository(language, repo, &sha, &report, &lowered);
    }
    let samples = pop.draw(12);
    for category in [
        AuditCategory::SourceSets,
        AuditCategory::FlaggedLines,
        AuditCategory::OrphanFiles,
    ] {
        let sample = samples
            .iter()
            .find(|s| s.category == category)
            .expect("category sample");
        assert_eq!(sample.population, 160);
        assert_eq!(sample.items.len(), 12);
        let mut counts: BTreeMap<&str, usize> = BTreeMap::new();
        for item in &sample.items {
            let repo = item.split(' ').next().expect("repo");
            *counts.entry(repo).or_default() += 1;
        }
        assert_eq!(counts.len(), 4);
        assert!(counts.values().all(|count| *count == 3));
    }
}
