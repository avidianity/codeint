#![forbid(unsafe_code)]

mod dependencies;
mod entry_points;
mod frameworks;
mod functions;
mod imports;
mod lexer;
mod resolution;
mod rules;
mod source_set;
mod tool_configs;
mod workspaces;

use std::collections::BTreeSet;

use codeint_model::language::{FileModel, Token, TokenKind};
use codeint_model::scan::CoreReferenceRanges;
use codeint_model::token_text_hash;

use crate::entry_points::discover as discover_entry_points;
use crate::lexer::{DartKind, DartToken};

pub use rules::flagged_line_rules;

pub struct Dart;

impl codeint_model::ProjectPolicy for Dart {
    fn extra_used_dependencies(
        &self,
        model: &codeint_model::CodeModel,
        _package_profiles: &[codeint_model::PackageFrameworkProfiles],
    ) -> Vec<codeint_model::ManifestUsedDep> {
        let sorted_roots = codeint_model::scan::sort_package_roots(
            model
                .dependency_manifests
                .iter()
                .map(|entry| entry.package_root.as_str()),
        );
        if sorted_roots.is_empty() {
            return Vec::new();
        }
        let mut candidates_by_root: std::collections::HashMap<
            &str,
            std::collections::HashSet<&str>,
        > = std::collections::HashMap::new();
        for file in &model.files {
            let Some(owner) =
                codeint_model::scan::owning_package_root(file.path.as_str(), &sorted_roots)
            else {
                continue;
            };
            let has_g_dart = file.path.as_str().ends_with(".g.dart")
                || file
                    .model
                    .runtime_imports
                    .iter()
                    .any(|edge| edge.specifier.ends_with(".g.dart"));
            let has_freezed = file.path.as_str().ends_with(".freezed.dart")
                || file
                    .model
                    .runtime_imports
                    .iter()
                    .any(|edge| edge.specifier.ends_with(".freezed.dart"));
            if has_g_dart {
                candidates_by_root.entry(owner).or_default().extend([
                    "build_runner",
                    "json_serializable",
                    "source_gen",
                    "source_helper",
                ]);
            }
            if has_freezed {
                candidates_by_root.entry(owner).or_default().extend([
                    "build_runner",
                    "freezed",
                    "source_gen",
                    "source_helper",
                ]);
            }
        }
        let mut used = BTreeSet::new();
        for dep in &model.declared_dependencies {
            if !matches!(
                dep.kind,
                codeint_model::language::DepKind::Runtime | codeint_model::language::DepKind::Dev
            ) {
                continue;
            }
            if candidates_by_root
                .get(dep.package_root.as_str())
                .is_some_and(|names| names.contains(dep.name.as_str()))
            {
                used.insert((dep.package_root.clone(), dep.name.clone()));
            }
        }
        used.into_iter()
            .map(|(package_root, name)| codeint_model::ManifestUsedDep { package_root, name })
            .collect()
    }
}

const DART_RANGES: CoreReferenceRanges = CoreReferenceRanges::new(
    (0.039, 0.495),
    (0.000, 0.378),
    (0.000, 0.011),
    (0.027, 0.257),
    Some((0.061, 0.600)),
);

fn map_token_kind(kind: DartKind) -> TokenKind {
    match kind {
        DartKind::Ident => TokenKind::Identifier,
        DartKind::StringLit | DartKind::NumberLit => TokenKind::Literal,
        DartKind::Keyword | DartKind::Punct => TokenKind::Other,
    }
}

fn lower_tokens(raw: &[DartToken], import_spans: &BTreeSet<usize>) -> Vec<Token> {
    let mut out = Vec::with_capacity(raw.len());
    for (idx, tok) in raw.iter().enumerate() {
        let kind = if import_spans.contains(&idx) {
            TokenKind::ImportOrExport
        } else {
            map_token_kind(tok.kind)
        };
        out.push(Token {
            kind,
            text_hash: token_text_hash(&tok.text),
            line: tok.line,
        });
    }
    out
}

fn lower_dart_with_spans(
    path: &str,
    text: &str,
) -> Result<codeint_model::LoweredFileModel, codeint_model::LowerError> {
    let lexed = lexer::scan(text).map_err(codeint_model::LowerError::from)?;
    let (runtime_imports, marked_indices) = imports::scan_directives(&lexed.tokens);
    let (functions, function_token_spans) =
        functions::extract_with_spans(&lexed.tokens, &lexed.code_lines);
    let flagged_lines = rules::evaluate(&lexed.tokens, &lexed.code_lines);
    let tokens = lower_tokens(&lexed.tokens, &marked_indices);
    let source_set = source_set::classify(path, &lexed.header_comments);
    let source_lines =
        u32::try_from(lexed.code_lines.len()).map_err(|_| codeint_model::LowerError::TooLarge)?;
    Ok(codeint_model::LoweredFileModel {
        model: FileModel {
            runtime_imports: runtime_imports.into_iter().map(Into::into).collect(),
            flagged_lines,
            tokens,
            functions,
            source_lines,
            is_tooling_file: source_set::is_tooling_file(path),
            ..codeint_model::empty_file_model(source_set)
        },
        function_token_spans,
    })
}

codeint_model::impl_builtin_language_plugin!(
    Dart,
    ["dart"],
    lower_ext_spans(lower_dart_with_spans, ".dart", "Dart"),
    DART_RANGES.build_calibrated("100 Dart repositories"),
    flagged_lines(flagged_line_rules()),
    imports(
        resolution::find_pubspecs,
        workspaces::analyze_manifests,
        resolution::resolve_dart_imports,
        discover_entry_points,
    ),
    frameworks(frameworks),
    hazards(none),
);
