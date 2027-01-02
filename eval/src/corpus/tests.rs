use super::*;

#[test]
fn size_buckets_follow_the_production_line_bands() {
    assert_eq!(SizeBucket::for_production_lines(1_999), None);
    assert_eq!(
        SizeBucket::for_production_lines(2_000),
        Some(SizeBucket::Small)
    );
    assert_eq!(
        SizeBucket::for_production_lines(9_999),
        Some(SizeBucket::Small)
    );
    assert_eq!(
        SizeBucket::for_production_lines(10_000),
        Some(SizeBucket::Medium)
    );
    assert_eq!(
        SizeBucket::for_production_lines(49_999),
        Some(SizeBucket::Medium)
    );
    assert_eq!(
        SizeBucket::for_production_lines(50_000),
        Some(SizeBucket::Large)
    );
}

fn entry(language: &str, commit: &str) -> CorpusEntry {
    CorpusEntry {
        name: "owner/name".to_owned(),
        language: language.to_owned(),
        bucket: SizeBucket::Small,
        url: "https://github.com/owner/name".to_owned(),
        commit: commit.to_owned(),
        panel: None,
        dialect: None,
    }
}

fn manifest(repositories: &str, case_studies: &str) -> String {
    format!(
        r#"{{"measured_on":"2026-11-25","repositories":[{repositories}],"case_studies":[{case_studies}]}}"#
    )
}

const SHA: &str = "0123456789abcdef0123456789abcdef01234567";

fn repository_in(language: &str, panel: &str) -> String {
    format!(
        r#"{{"name":"owner/name","language":"{language}","bucket":"small","url":"https://github.com/owner/name","commit":"{SHA}"{panel}}}"#
    )
}

fn repository(panel: &str) -> String {
    repository_in("typescript-javascript", panel)
}

fn load(text: &str) -> Result<Corpus, EvaluationError> {
    let folder = tempfile::tempdir().expect("temporary folder");
    let path = folder.path().join("panels.json");
    std::fs::write(&path, text).expect("manifest written");
    load_corpus(&path)
}

#[test]
fn one_repository_may_join_several_panels_but_not_the_same_panel_twice() {
    let react = repository(r#","panel":"react""#);
    let vue = repository(r#","panel":"vue3""#);
    let both = format!("{react},{vue},{}", repository(""));
    assert_eq!(
        load(&manifest(&both, ""))
            .expect("valid")
            .repositories
            .len(),
        3
    );
    let twice = format!("{react},{react}");
    assert!(load(&manifest(&twice, "")).is_err_and(|error| error.to_string().contains("(react)")));
}

#[test]
fn one_repository_may_join_two_different_base_language_panels_but_not_the_same_language_twice() {
    let python = repository_in("python", "");
    let shell = repository_in("shell", "");
    let loaded = load(&manifest(&format!("{python},{shell}"), ""))
        .expect("polyglot repository may appear in distinct base language panels");
    assert_eq!(loaded.repositories.len(), 2);
    let duplicate = load(&manifest(&format!("{python},{python}"), ""));
    assert!(duplicate.is_err_and(|error| error.to_string().contains("(python)")));
}

#[test]
fn case_studies_pin_both_commits() {
    let study = |after: &str| {
        format!(
            r#"{{"name":"study","url":"https://github.com/owner/name","before":"{SHA}","after":"{after}","change":"split a module"}}"#
        )
    };
    let valid = load(&manifest(&repository(""), &study(SHA))).expect("valid");
    assert_eq!(valid.case_studies.len(), 1);
    assert!(load(&manifest(&repository(""), &study("main"))).is_err());
}

#[test]
fn entries_need_a_built_in_language_and_a_full_commit_sha() {
    let sha = "0123456789abcdef0123456789abcdef01234567";
    assert_eq!(validate_entry(&entry("python", sha)), Ok(()));
    assert!(validate_entry(&entry("cobol", sha)).is_err_and(|message| message.contains("cobol")));
    assert!(validate_entry(&entry("python", "main")).is_err_and(|message| message.contains("40")));
    assert!(validate_entry(&entry("python", &sha.to_uppercase())).is_err());
}

#[test]
fn entries_and_case_studies_reject_option_like_urls() {
    let mut bad = entry("python", SHA);
    bad.url = "--upload-pack=touch /tmp/pwned".to_owned();
    assert!(validate_entry(&bad).is_err());
    let study = CaseStudy {
        name: "study".to_owned(),
        url: "--upload-pack=id".to_owned(),
        before: SHA.to_owned(),
        after: SHA.to_owned(),
        change: "change".to_owned(),
    };
    assert!(validate_case_study(&study).is_err());
}

#[test]
fn entries_validate_optional_dialects_against_the_language_plugin() {
    let mut valid = entry("sql", SHA);
    valid.dialect = Some("mssql".to_owned());
    assert_eq!(validate_entry(&valid), Ok(()));

    let mut unknown = entry("sql", SHA);
    unknown.dialect = Some("oracle".to_owned());
    assert!(
        validate_entry(&unknown).is_err_and(|message| message.contains("oracle")),
        "unknown sql dialect must be rejected"
    );

    let mut unsupported = entry("python", SHA);
    unsupported.dialect = Some("py3".to_owned());
    assert!(
        validate_entry(&unsupported).is_err_and(|message| message.contains("python")),
        "dialect on a dialect-less language must be rejected"
    );
}

fn load_with_fact_case(case: &str) -> Result<Corpus, EvaluationError> {
    load(&format!(
        r#"{{"measured_on":"2027-01-03","repositories":[{}],"fact_cases":[{case}]}}"#,
        repository("")
    ))
}

const FACT_CASE: &str = r#"{"language":"typescript-javascript","name":"import","path":"a.ts","source":["import './b';"],"facts":{"imports":["./b"]}}"#;

#[test]
fn a_fact_case_loads_beside_the_repositories_of_its_language() {
    let corpus = load_with_fact_case(FACT_CASE).expect("valid fact case");

    assert_eq!(
        corpus.fact_cases[0].facts.imports,
        Some(vec!["./b".to_owned()])
    );
}

#[test]
fn a_fact_case_that_could_never_prove_anything_is_rejected() {
    for (case, reason) in [
        (
            FACT_CASE.replace("typescript-javascript", "rust"),
            "which no repository in the manifest covers",
        ),
        (
            FACT_CASE.replace("a.ts", "../a.ts"),
            "needs a relative path",
        ),
        (FACT_CASE.replace("a.ts", "a.py"), "needs a relative path"),
        (
            FACT_CASE.replace(r#""imports":["./b"]"#, ""),
            "states no fact",
        ),
        (
            FACT_CASE.replace(r#""name":"import""#, r#""name":"""#),
            "needs a name",
        ),
        (format!("{FACT_CASE},{FACT_CASE}"), "is listed twice"),
    ] {
        let error = load_with_fact_case(&case).expect_err(reason).to_string();
        assert!(error.contains(reason), "{error}");
    }
}
