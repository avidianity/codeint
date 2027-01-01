use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;

use codeint_eval::{SizeBucket, load_corpus};
use codeint_plugin_host::built_in_language_plugins;

#[test]
fn corpus_pins_five_stratified_public_repositories_per_covered_built_in_language() {
    let corpus = load_corpus(&Path::new(env!("CARGO_MANIFEST_DIR")).join("corpus.json"))
        .expect("valid corpus");
    let calibrated_languages: BTreeSet<&str> = built_in_language_plugins()
        .iter()
        .filter(|entry| {
            entry
                .plugin
                .reference_ranges()
                .unwrap_or_else(|error| panic!("load `{}` reference ranges: {error}", entry.name))
                .iter()
                .next()
                .is_some()
        })
        .map(|entry| entry.name)
        .collect();
    let mut buckets: BTreeMap<&str, Vec<SizeBucket>> = BTreeMap::new();
    for entry in &corpus.repositories {
        assert_eq!(
            entry.url,
            format!("https://github.com/{}", entry.name),
            "{entry:?}"
        );
        buckets
            .entry(entry.language.as_str())
            .or_default()
            .push(entry.bucket);
    }
    for language in &calibrated_languages {
        assert!(
            buckets.contains_key(language),
            "calibrated built-in language `{language}` is missing from eval/corpus.json"
        );
    }
    for required in ["batch", "powershell"] {
        assert!(
            buckets.contains_key(required),
            "built-in language `{required}` is missing from eval/corpus.json"
        );
    }
    let stratified = vec![
        SizeBucket::Small,
        SizeBucket::Small,
        SizeBucket::Medium,
        SizeBucket::Medium,
        SizeBucket::Large,
    ];
    assert_eq!(corpus.repositories.len(), buckets.len() * 5);
    for (language, mut found) in buckets {
        found.sort();
        assert_eq!(found, stratified, "{language}");
    }
}

#[test]
fn corpus_pins_five_stratified_public_powershell_repositories_and_wires_ci_matrix() {
    let manifest_dir = Path::new(env!("CARGO_MANIFEST_DIR"));
    let corpus = load_corpus(&manifest_dir.join("corpus.json")).expect("valid corpus");
    let mut buckets: Vec<SizeBucket> = corpus
        .repositories
        .iter()
        .filter(|entry| entry.language == "powershell")
        .map(|entry| {
            assert_eq!(
                entry.url,
                format!("https://github.com/{}", entry.name),
                "{entry:?}"
            );
            entry.bucket
        })
        .collect();
    buckets.sort();
    assert_eq!(
        buckets,
        vec![
            SizeBucket::Small,
            SizeBucket::Small,
            SizeBucket::Medium,
            SizeBucket::Medium,
            SizeBucket::Large,
        ],
        "powershell corpus entries must cover 2 Small, 2 Medium, and 1 Large repository"
    );

    let workflow = std::fs::read_to_string(
        manifest_dir
            .parent()
            .expect("workspace root")
            .join(".github/workflows/corpus-eval.yml"),
    )
    .expect("read .github/workflows/corpus-eval.yml");
    assert!(
        workflow.lines().any(|line| line.trim() == "- powershell"),
        ".github/workflows/corpus-eval.yml must include powershell in evaluate matrix"
    );
}

#[test]
fn mssql_verification_slice_pins_public_tsql_repositories_across_size_buckets() {
    let slice = load_corpus(&Path::new(env!("CARGO_MANIFEST_DIR")).join("mssql.json"))
        .expect("valid mssql verification slice");
    assert_eq!(slice.repositories.len(), 5);
    let mut buckets = Vec::new();
    for entry in &slice.repositories {
        assert_eq!(entry.language, "sql");
        assert_eq!(entry.dialect.as_deref(), Some("mssql"));
        assert_eq!(
            entry.url,
            format!("https://github.com/{}", entry.name),
            "{entry:?}"
        );
        buckets.push(entry.bucket);
    }
    assert!(buckets.contains(&SizeBucket::Small), "{buckets:?}");
    assert!(buckets.contains(&SizeBucket::Medium), "{buckets:?}");
    assert!(buckets.contains(&SizeBucket::Large), "{buckets:?}");
}
