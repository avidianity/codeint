use codeint_lang_ts::TypeScriptAndJavaScript;
use codeint_model::{EnvRead, EnvSource, FileBoundaryFacts, LanguagePlugin, RepoPath};

fn lower_facts(path: &str, text: &str) -> FileBoundaryFacts {
    let repo_path = RepoPath::new(path).expect("valid repo path");
    let model = TypeScriptAndJavaScript
        .lower(&repo_path, text, None)
        .expect("file lowers");
    model
        .scope_artifact
        .as_deref()
        .and_then(FileBoundaryFacts::decode)
        .unwrap_or_default()
}

#[test]
fn extracts_use_client_use_server_and_server_only_import() {
    let client = lower_facts(
        "src/Button.tsx",
        "'use client';\nexport function Button() { return <button />; }\n",
    );
    assert!(client.is_use_client);
    assert!(!client.is_use_server);
    assert!(!client.imports_server_only);

    let server = lower_facts(
        "src/actions.ts",
        "\"use server\";\nexport async function save() { return 1; }\n",
    );
    assert!(!server.is_use_client);
    assert!(server.is_use_server);

    let server_only = lower_facts(
        "src/db.ts",
        "import 'server-only';\nexport const db = {};\n",
    );
    assert!(server_only.imports_server_only);
}

#[test]
fn extracts_process_env_and_import_meta_env_reads() {
    let facts = lower_facts(
        "src/env.ts",
        concat!(
            "export const a = process.env.DATABASE_URL;\n",
            "export const b = process.env['API_SECRET'];\n",
            "const { NEXT_PUBLIC_APP, JWT_KEY: jwt } = process.env;\n",
            "export const c = import.meta.env.SECRET_TOKEN;\n",
            "export const d = import.meta.env[\"VITE_URL\"];\n",
            "const { PRIVATE_KEY } = import.meta.env;\n",
            "export const dyn = process.env[a ?? 'x'];\n",
            "export const used = [NEXT_PUBLIC_APP, jwt, PRIVATE_KEY, dyn];\n",
        ),
    );
    assert_eq!(
        facts.env_reads,
        vec![
            EnvRead {
                source: EnvSource::ProcessEnv,
                variable: Some("DATABASE_URL".to_owned()),
                line: 1,
            },
            EnvRead {
                source: EnvSource::ProcessEnv,
                variable: Some("API_SECRET".to_owned()),
                line: 2,
            },
            EnvRead {
                source: EnvSource::ProcessEnv,
                variable: Some("NEXT_PUBLIC_APP".to_owned()),
                line: 3,
            },
            EnvRead {
                source: EnvSource::ProcessEnv,
                variable: Some("JWT_KEY".to_owned()),
                line: 3,
            },
            EnvRead {
                source: EnvSource::ImportMetaEnv,
                variable: Some("SECRET_TOKEN".to_owned()),
                line: 4,
            },
            EnvRead {
                source: EnvSource::ImportMetaEnv,
                variable: Some("VITE_URL".to_owned()),
                line: 5,
            },
            EnvRead {
                source: EnvSource::ImportMetaEnv,
                variable: Some("PRIVATE_KEY".to_owned()),
                line: 6,
            },
            EnvRead {
                source: EnvSource::ProcessEnv,
                variable: None,
                line: 7,
            },
        ]
    );
}

#[test]
fn extracts_runtime_re_export_specifiers_and_skips_type_only_re_exports() {
    let facts = lower_facts(
        "src/index.ts",
        concat!(
            "export { Button } from './Button';\n",
            "export * from './db';\n",
            "export type { DbConfig } from './types';\n",
            "export { type Helper } from './helper';\n",
        ),
    );
    assert_eq!(
        facts.re_export_specifiers,
        vec!["./Button".to_owned(), "./db".to_owned()]
    );
}
