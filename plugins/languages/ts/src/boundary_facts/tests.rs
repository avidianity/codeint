use codeint_model::EnvSource;
use oxc_allocator::Allocator;
use oxc_parser::Parser;
use oxc_span::SourceType;

use super::extract_boundary_facts;

fn env_reads(source: &str) -> Vec<(EnvSource, Option<String>)> {
    let allocator = Allocator::default();
    let parsed = Parser::new(&allocator, source, SourceType::ts()).parse();
    assert!(parsed.diagnostics.is_empty());
    extract_boundary_facts(&parsed.program, source)
        .env_reads
        .into_iter()
        .map(|read| (read.source, read.variable))
        .collect()
}

#[test]
fn computed_env_accesses_match_dot_notation_controls() {
    let dot_control = env_reads(
        r#"
const a = process.env.DB_PASSWORD;
const b = globalThis.process.env.DB_PASSWORD;
const c = import.meta.env.SECRET;
"#,
    );
    let computed = env_reads(
        r#"
const a = process["env"].DB_PASSWORD;
const b = globalThis["process"]["env"].DB_PASSWORD;
const c = import.meta["env"].SECRET;
"#,
    );
    assert_eq!(computed, dot_control);
    assert_eq!(
        env_reads(r#"const x = process["env"]["DB_PASSWORD"];"#),
        vec![(EnvSource::ProcessEnv, Some("DB_PASSWORD".to_owned()))]
    );
    assert_eq!(
        env_reads(r#"const raw = process["env"];"#),
        vec![(EnvSource::ProcessEnv, None)]
    );
}
