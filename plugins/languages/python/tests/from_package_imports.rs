use codeint_lang_python::Python;
use codeint_model::language::{ImportRequest, Resolution};
use codeint_model::{LanguagePlugin, RepoPath};

#[test]
fn from_package_imports_resolve_original_names_to_child_modules() {
    let importer = RepoPath::new("src/demo/main.py").unwrap();
    let model = Python
        .lower(
            &importer,
            "from demo.tasks import (worker as alias, batch, DEFAULT)\nfrom .jobs import queue\n",
            None,
        )
        .unwrap();
    let repo = [
        "src/demo/main.py",
        "src/demo/tasks/__init__.py",
        "src/demo/tasks/worker.py",
        "src/demo/tasks/batch/__init__.py",
        "src/demo/tasks/alias.py",
        "src/demo/jobs/__init__.py",
        "src/demo/jobs/queue.py",
    ]
    .map(|path| RepoPath::new(path).unwrap());
    let requests = model
        .runtime_imports
        .into_iter()
        .map(|specifier| ImportRequest {
            importer: importer.to_string(),
            specifier,
        })
        .collect();
    let mut targets = Vec::new();
    for resolution in Python
        .resolve_imports(&repo, vec![], requests, &[])
        .unwrap()
    {
        match resolution {
            Resolution::Resolved(paths) => targets.extend(paths),
            Resolution::Builtin => {}
            other => panic!("unexpected resolution: {other:?}"),
        }
    }
    targets.sort();
    assert_eq!(
        targets,
        [
            "src/demo/jobs/__init__.py",
            "src/demo/jobs/queue.py",
            "src/demo/tasks/__init__.py",
            "src/demo/tasks/batch/__init__.py",
            "src/demo/tasks/worker.py",
        ]
    );
}
