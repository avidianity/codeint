use codeint_lang_python::Python;
use codeint_model::language::{ImportRequest, Resolution};
use codeint_model::{LanguagePlugin, RepoPath};

#[test]
fn from_package_imports_resolve_original_names_to_child_modules() {
    let importer = RepoPath::new("src/demo/main.py").unwrap();
    let model = Python
        .lower(
            &importer,
            "from demo.tasks import (worker as alias, batch, DEFAULT)\nfrom .jobs import queue\nfrom .settings import CONFIG\n",
            None,
        )
        .unwrap();
    assert_eq!(
        model.runtime_imports,
        [
            "from .jobs import queue",
            "from .settings import CONFIG",
            "from demo.tasks import DEFAULT,batch,worker",
        ]
    );
    let repo = [
        "src/demo/main.py",
        "src/demo/tasks/__init__.py",
        "src/demo/tasks/worker.py",
        "src/demo/tasks/batch.py",
        "src/demo/tasks/batch/__init__.py",
        "src/demo/tasks/alias.py",
        "src/demo/jobs/__init__.py",
        "src/demo/jobs.py",
        "src/demo/jobs/queue.py",
        "src/demo/settings.py",
        "src/demo/settings/CONFIG.py",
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
            other => panic!("unexpected resolution: {other:?}"),
        }
    }
    targets.sort();
    assert_eq!(
        targets,
        [
            "src/demo/jobs/__init__.py",
            "src/demo/jobs/queue.py",
            "src/demo/settings.py",
            "src/demo/tasks/__init__.py",
            "src/demo/tasks/batch/__init__.py",
            "src/demo/tasks/worker.py",
        ]
    );
}
