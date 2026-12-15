use oxc_allocator::Allocator;
use oxc_parser::Parser;
use oxc_span::SourceType;

use crate::functions::CodeLines;
use crate::hazards::evaluate;

fn hazard_rules(source: &str) -> Vec<String> {
    let allocator = Allocator::default();
    let parsed = Parser::new(&allocator, source, SourceType::ts()).parse();
    assert!(parsed.diagnostics.is_empty());
    let lines = CodeLines::new(source);
    evaluate(&parsed.program, &lines)
        .expect("evaluate hazards")
        .into_iter()
        .map(|hit| hit.rule)
        .collect()
}

#[test]
fn unrelated_starts_with_does_not_suppress_path_traversal_sink() {
    let source = r#"
import fs from "node:fs";
export function handler(req: any) {
  if (req.headers.accept.startsWith("image/")) {
    return fs.readFileSync(req.query.file, "utf8");
  }
  return "";
}
"#;
    assert_eq!(hazard_rules(source), vec!["path-traversal-sink".to_owned()]);
}

#[test]
fn receiver_matched_starts_with_still_suppresses_path_traversal_sink() {
    let source = r#"
import fs from "node:fs";
import path from "node:path";
export function handler(req: any) {
  const baseDir = "/srv/uploads";
  const resolved = path.resolve(baseDir, req.query.file);
  if (!resolved.startsWith(baseDir)) {
    return "";
  }
  return fs.readFileSync(resolved, "utf8");
}
"#;
    assert!(hazard_rules(source).is_empty());
}
