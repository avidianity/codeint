#![forbid(unsafe_code)]

mod cfg_test;
mod dependencies;
mod entry_points;
mod functions;
mod imports;
mod resolution;
mod rules;
mod source_set;
mod tokens;
mod workspaces;

use std::collections::BTreeSet;

use codeint_model::language::{FileModel, SourceSet};
use codeint_model::scan::CoreReferenceRanges;
use codeint_model::{LoweredFileModel, TokenRange};

use crate::cfg_test::excluded_cfg_test_lines;
use crate::entry_points::entry_points as discover_entry_points;
use crate::functions::{CodeLines, functions_with_spans};
use crate::imports::runtime_import_specifiers;
use crate::resolution::{RustResolver, manifest_paths};
use crate::tokens::tokens_with_positions;

pub use rules::flagged_line_rules;

pub(crate) const EXTENSIONS: [&str; 1] = ["rs"];

pub struct Rust;

const RUST_RANGES: CoreReferenceRanges = CoreReferenceRanges::new(
    (0.245, 0.704),
    (0.176, 0.585),
    (0.000, 0.005),
    (0.049, 0.419),
    Some((0.000, 0.611)),
);

fn lower_rust_with_spans(
    path: &str,
    text: &str,
) -> Result<LoweredFileModel, codeint_model::LowerError> {
    let parsed = syn::parse_file(text).map_err(|error| {
        let start = error.span().start();
        codeint_model::LowerError::Unparsable {
            message: format!(
                "{error} at line {}, column {}",
                start.line,
                start.column + 1
            ),
        }
    })?;
    let source_set = source_set::classify(path, text);
    let exclude_cfg_test = source_set == SourceSet::Production;
    let excluded_lines = if exclude_cfg_test {
        excluded_cfg_test_lines(&parsed)
    } else {
        BTreeSet::new()
    };
    let code_lines = CodeLines::new(text, &excluded_lines);
    let (functions, raw_spans) = functions_with_spans(&parsed, &code_lines, exclude_cfg_test);
    let (tokens, token_positions) =
        tokens_with_positions(text, &parsed, &excluded_lines, exclude_cfg_test)
            .map_err(codeint_model::LowerError::from)?;
    let function_token_spans = raw_spans
        .into_iter()
        .map(|(start_pos, end_pos)| {
            let start = token_positions.partition_point(|&pos| pos < start_pos);
            let end = token_positions.partition_point(|&pos| pos < end_pos);
            Some(TokenRange {
                start,
                end: end.max(start),
            })
        })
        .collect();
    Ok(LoweredFileModel {
        model: FileModel {
            source_lines: u32::try_from(code_lines.count())
                .map_err(|_| codeint_model::LowerError::TooLarge)?,
            functions,
            tokens,
            flagged_lines: rules::flag(&parsed, &code_lines, exclude_cfg_test),
            runtime_imports: runtime_import_specifiers(&parsed, exclude_cfg_test)
                .into_iter()
                .map(Into::into)
                .collect(),
            ..codeint_model::empty_file_model(source_set)
        },
        function_token_spans,
    })
}

codeint_model::impl_builtin_language_plugin!(
    Rust,
    EXTENSIONS,
    lower_ext_spans(lower_rust_with_spans, ".rs", "Rust"),
    RUST_RANGES.build_calibrated("100 Rust repositories"),
    flagged_lines(flagged_line_rules()),
    imports(
        manifest_paths,
        workspaces::analyze_manifests,
        |paths, manifests, requests, _| {
            let resolver = RustResolver::new(paths, manifests, requests);
            requests
                .iter()
                .map(|request| resolver.resolve(request))
                .collect()
        },
        discover_entry_points,
    ),
    frameworks(none),
    hazards(none),
);

impl codeint_model::ProjectPolicy for Rust {
    fn catalog_override_facts(
        &self,
        manifests: &[codeint_model::Manifest],
    ) -> codeint_model::CatalogOverrideFacts {
        dependencies::extract_catalog_override_facts(manifests)
    }
}
