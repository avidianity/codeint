use std::collections::BTreeMap;
use std::path::Path;

use codeint_eval::{SizeBucket, load_corpus};
use codeint_plugin_host::built_in_language_plugins;

#[test]
fn corpus_pins_five_stratified_public_repositories_per_calibrated_built_in_language() {
    let corpus = load_corpus(&Path::new(env!("CARGO_MANIFEST_DIR")).join("corpus.json"))
        .expect("valid corpus");
    let calibrated_languages: Vec<&str> = built_in_language_plugins()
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
    assert_eq!(corpus.repositories.len(), calibrated_languages.len() * 5);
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
    let stratified = vec![
        SizeBucket::Small,
        SizeBucket::Small,
        SizeBucket::Medium,
        SizeBucket::Medium,
        SizeBucket::Large,
    ];
    for language in calibrated_languages {
        let mut found = buckets.remove(language).unwrap_or_default();
        found.sort();
        assert_eq!(found, stratified, "{language}");
    }
    assert!(buckets.is_empty(), "{buckets:?}");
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
