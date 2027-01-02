use std::path::Path;

use super::*;
use crate::corpus::load_corpus;

fn python_case(source: &str, functions: Vec<[u32; 3]>) -> FactCase {
    FactCase {
        language: "python".to_owned(),
        dialect: None,
        name: "sample".to_owned(),
        path: "sample.py".to_owned(),
        source: vec![source.to_owned()],
        facts: FactSet {
            functions: Some(functions),
            imports: None,
        },
    }
}

fn failures(cases: &[&FactCase], scratch_root: &Path, protected: &[PathBuf]) -> Vec<String> {
    let folders = CaseFolders {
        protected_repositories: protected,
        scratch_root: Some(scratch_root),
    };
    run_cases(cases, None, &folders)
        .into_iter()
        .filter_map(|outcome| outcome.failure)
        .collect()
}

#[test]
fn codeint_reads_every_hand_written_case_of_the_pinned_corpus_as_stated() {
    let corpus = load_corpus(&Path::new(env!("CARGO_MANIFEST_DIR")).join("corpus.json"))
        .expect("valid corpus");
    let root = tempfile::tempdir().expect("scratch root");

    assert!(!corpus.fact_cases.is_empty());
    for case in &corpus.fact_cases {
        assert_eq!(
            failures(&[case], root.path(), &[]),
            Vec::<String>::new(),
            "{case:?}"
        );
    }
}

#[test]
fn a_case_that_codeint_cannot_parse_fails_each_of_its_facts() {
    let root = tempfile::tempdir().expect("scratch root");
    let case = python_case("def broken(:", vec![[1, 1, 0]]);

    assert_eq!(
        failures(&[&case], root.path(), &[]),
        vec!["case \"sample\": codeint cannot parse it".to_owned(); 2]
    );
}

#[test]
fn cases_that_cannot_run_fail_instead_of_stopping_the_run() {
    let root = tempfile::tempdir().expect("scratch root");
    let case = python_case("def f(): pass", vec![[1, 1, 0]]);

    let failures = failures(&[&case], root.path(), &[root.path().to_path_buf()]);

    assert_eq!(failures.len(), 2);
    for failure in failures {
        assert!(
            failure.starts_with("case \"sample\": did not run: "),
            "{failure}"
        );
    }
}
