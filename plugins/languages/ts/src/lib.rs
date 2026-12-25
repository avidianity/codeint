#![forbid(unsafe_code)]

mod boundary_facts;
mod catalogs_overrides;
mod declarations;
mod deleted_exports;
mod dependencies;
mod entry_points;
mod export_hygiene;
mod exports;
mod expressions;
mod frameworks;
mod functions;
mod hazards;
mod inner_type_names;
mod local_bindings;
mod members;
mod nesting;
mod overloads;
mod package_links;
mod package_scripts;
mod resolution;
mod rules;
mod runtime_imports;
mod sfc;
mod signature_collector;
mod signatures;
mod source_set;
mod tokens;
mod tool_configs;
mod workspaces;

use std::collections::{BTreeMap, BTreeSet};

use codeint_model::language::{FileModel, ImportEdge, LowerError};
use codeint_model::scan::CoreReferenceRanges;
use codeint_model::{LoweredFileModel, TokenRange};
use oxc_allocator::Allocator;
use oxc_parser::Parser;
use oxc_parser::config::TokensParserConfig;
use oxc_span::SourceType;

use crate::entry_points::entry_points as discover_entry_points;
use crate::functions::{CodeLines, functions_with_spans};
use crate::resolution::{ProjectResolver, manifest_paths};
use crate::runtime_imports::split_imports;
use crate::source_set::source_set;
use crate::tokens::tokens_with_starts;

pub use hazards::{TS_HAZARD_RULES, hazard_line_rules};
pub use rules::flagged_line_rules;

pub(crate) const EXTENSIONS: [&str; 11] = [
    "ts", "tsx", "js", "jsx", "mts", "cts", "mjs", "cjs", "vue", "svelte", "astro",
];
const REFERENCE_RANGE_PANEL: &str = "100 TypeScript and JavaScript repositories";

const TS_RANGES: CoreReferenceRanges = CoreReferenceRanges::new(
    (0.187, 0.671),
    (0.121, 0.532),
    (0.000, 0.002),
    (0.020, 0.329),
    Some((0.000, 0.182)),
);

pub struct TypeScriptAndJavaScript;

impl codeint_model::ProjectPolicy for TypeScriptAndJavaScript {
    fn manifest_script_binaries(
        &self,
        manifests: &[codeint_model::Manifest],
    ) -> Vec<codeint_model::ScriptBinaryInvocation> {
        package_scripts::extract_script_binary_invocations(manifests)
    }

    fn manifest_provided_binaries(
        &self,
        manifests: &[codeint_model::Manifest],
    ) -> Vec<codeint_model::ManifestUsedDep> {
        package_scripts::extract_provided_binaries(manifests)
    }

    fn catalog_override_facts(
        &self,
        manifests: &[codeint_model::Manifest],
    ) -> codeint_model::CatalogOverrideFacts {
        catalogs_overrides::extract_catalog_override_facts(manifests)
    }

    fn extra_used_dependencies(
        &self,
        model: &codeint_model::CodeModel,
        package_profiles: &[codeint_model::PackageFrameworkProfiles],
    ) -> Vec<codeint_model::ManifestUsedDep> {
        let mut declared: std::collections::HashSet<(&str, &str)> =
            std::collections::HashSet::new();
        for dep in &model.declared_dependencies {
            if matches!(
                dep.kind,
                codeint_model::language::DepKind::Runtime | codeint_model::language::DepKind::Dev
            ) {
                declared.insert((dep.package_root.as_str(), dep.name.as_str()));
            }
        }
        let inherited: std::collections::HashSet<&str> = model
            .root_dependency_inheritance
            .iter()
            .map(String::as_str)
            .collect();
        let mut used = BTreeSet::new();
        for entry in package_profiles {
            if !entry.active_profiles.iter().any(|name| name == "nextjs") {
                continue;
            }
            for pkg in ["next", "react-dom"] {
                if declared.contains(&(entry.package_root.as_str(), pkg)) {
                    used.insert((entry.package_root.clone(), pkg.to_owned()));
                } else if inherited.contains(entry.package_root.as_str())
                    && declared.contains(&("", pkg))
                {
                    used.insert((String::new(), pkg.to_owned()));
                }
            }
        }
        used.into_iter()
            .map(|(package_root, name)| codeint_model::ManifestUsedDep { package_root, name })
            .collect()
    }

    fn framework_read_exports(
        &self,
        model: &codeint_model::CodeModel,
        repository_paths: &[codeint_model::RepoPath],
        package_profiles: &[codeint_model::PackageFrameworkProfiles],
    ) -> BTreeMap<codeint_model::RepoPath, BTreeSet<String>> {
        let read_exports_by_root: BTreeMap<&str, Vec<frameworks::ReadExports>> = package_profiles
            .iter()
            .filter(|entry| !entry.active_profiles.is_empty())
            .map(|entry| {
                let read_exports = frameworks::package_read_exports(
                    &entry.package_root,
                    repository_paths,
                    &entry.active_profiles,
                );
                (entry.package_root.as_str(), read_exports)
            })
            .collect();
        if read_exports_by_root.is_empty() {
            return BTreeMap::new();
        }
        model
            .files
            .iter()
            .filter_map(|file| {
                let package_root = match model.package_of_file(&file.path) {
                    codeint_model::Package::Root => "",
                    codeint_model::Package::Member(root) => root.as_str(),
                };
                let names = frameworks::framework_read_exports(
                    package_root,
                    file.path.as_str(),
                    read_exports_by_root.get(package_root)?,
                );
                (!names.is_empty()).then(|| (file.path.clone(), names))
            })
            .collect()
    }

    fn extract_exports(
        &self,
        path: &codeint_model::RepoPath,
        text: &str,
    ) -> Result<Option<codeint_model::FileExports>, codeint_model::LowerError> {
        exports::extract_exports(path, text)
    }

    fn deleted_export_analysis<'change>(
        &self,
        change: &'change dyn codeint_model::SourceChange,
    ) -> Option<Box<dyn codeint_model::DeletedExportAnalysis + 'change>> {
        Some(Box::new(deleted_exports::ScriptAnalysis::new(change)))
    }
}

pub fn lower_with_spans_and_type_only_imports(
    path: &codeint_model::RepoPath,
    text: &str,
) -> Result<(LoweredFileModel, Vec<ImportEdge>), codeint_model::LowerError> {
    let path = path.as_str();
    if sfc::is_sfc(path) {
        return lower_sfc(path, text).map_err(codeint_model::LowerError::from);
    }
    let source_type = source_type(path).map_err(codeint_model::LowerError::from)?;
    if source_type.is_typescript_definition() {
        return Err(codeint_model::LowerError::DeclarationOnly);
    }
    lower_script(path, text, source_type).map_err(codeint_model::LowerError::from)
}

fn lower_ts_with_spans(
    _plugin: &TypeScriptAndJavaScript,
    path: &codeint_model::RepoPath,
    text: &str,
    _dialect: Option<&str>,
) -> Result<LoweredFileModel, codeint_model::LowerError> {
    lower_with_spans_and_type_only_imports(path, text).map(|(lowered, _)| lowered)
}

fn ts_entry_points(
    paths: &[codeint_model::RepoPath],
    manifests: &[codeint_model::Manifest],
) -> Vec<String> {
    discover_entry_points(paths, manifests, &EXTENSIONS)
}

fn resolve_ts_imports(
    paths: &[codeint_model::RepoPath],
    manifests: &[codeint_model::Manifest],
    requests: &[codeint_model::language::ImportRequest],
    package_profiles: &[codeint_model::PackageFrameworkProfiles],
) -> Vec<codeint_model::language::Resolution> {
    let resolver = ProjectResolver::new(paths, manifests.to_vec());
    requests
        .iter()
        .map(|request| {
            let active =
                codeint_model::active_profiles_for_path(package_profiles, &request.importer);
            resolver.resolve(request, active)
        })
        .collect()
}

codeint_model::impl_builtin_language_plugin!(
    TypeScriptAndJavaScript,
    EXTENSIONS,
    lower_spans(lower_ts_with_spans),
    TS_RANGES.build_calibrated(REFERENCE_RANGE_PANEL),
    flagged_lines(flagged_line_rules()),
    imports(
        manifest_paths,
        workspaces::analyze_manifests,
        resolve_ts_imports,
        ts_entry_points,
    ),
    frameworks(frameworks),
    hazards(TS_HAZARD_RULES),
);

pub(crate) fn is_declaration_file(path: &str) -> bool {
    SourceType::from_path(path).is_ok_and(SourceType::is_typescript_definition)
}

fn source_type(path: &str) -> Result<SourceType, LowerError> {
    let source_type = SourceType::from_path(path)
        .map_err(|error| LowerError::UnsupportedFile(error.to_string()))?;
    if source_type.is_javascript() {
        Ok(source_type.with_jsx(true))
    } else {
        Ok(source_type)
    }
}

fn lower_script(
    path: &str,
    text: &str,
    source_type: SourceType,
) -> Result<(LoweredFileModel, Vec<ImportEdge>), LowerError> {
    nesting::check_nesting_depth(text)?;
    let allocator = Allocator::default();
    let parsed = Parser::new(&allocator, text, source_type)
        .with_config(TokensParserConfig)
        .parse();
    if let Some(diagnostic) = parsed.diagnostics.first() {
        let message = match diagnostic.labels.first() {
            Some(label) => format!(
                "{diagnostic} at {}",
                position(text, label.offset() as usize)
            ),
            None => diagnostic.to_string(),
        };
        return Err(LowerError::Unparsable(message));
    }
    let comment_spans = parsed
        .program
        .comments
        .iter()
        .map(|comment| comment.span.start as usize..comment.span.end as usize);
    let code = blank_out(text, comment_spans);
    let header_comments = header_comments(text, &parsed.program.comments, &parsed.tokens);
    let code_lines = CodeLines::new(&code);
    let (functions, raw_function_spans) = functions_with_spans(&parsed.program, &code_lines);
    let (tokens, token_starts) = tokens_with_starts(text, &parsed.tokens, &parsed.program)?;
    let function_token_spans = raw_function_spans
        .into_iter()
        .map(|span| {
            let start = token_starts.partition_point(|&token_start| token_start < span.start);
            let end = token_starts.partition_point(|&token_start| token_start < span.end);
            Some(TokenRange {
                start,
                end: end.max(start),
            })
        })
        .collect();
    let imports = split_imports(&parsed.program);
    let boundary_facts = boundary_facts::extract_boundary_facts(&parsed.program, text);
    let scope_artifact = (!boundary_facts.is_empty()).then(|| boundary_facts.encode());
    Ok((
        LoweredFileModel {
            model: FileModel {
                source_lines: u32::try_from(code_lines.count())
                    .map_err(|_| LowerError::TooLarge)?,
                functions,
                tokens,
                flagged_lines: rules::flag(&parsed.program, &code, &code_lines)?,
                hazard_lines: hazards::evaluate(&parsed.program, &code_lines)?,
                runtime_imports: imports.runtime,
                is_tooling_file: source_set::is_tooling_file(path),
                scope_artifact,
                ..codeint_model::empty_file_model(source_set(path, header_comments))
            },
            function_token_spans,
        },
        imports.type_only,
    ))
}

fn lower_sfc(path: &str, text: &str) -> Result<(LoweredFileModel, Vec<ImportEdge>), LowerError> {
    let extracted = sfc::extract(path, text)?;
    let base_source_set = source_set(path, extracted.header_comments.into_iter());
    let is_tooling_file = source_set::is_tooling_file(path);
    let sfc_hazards = hazards::evaluate_sfc_markup(path, text);
    if extracted.scripts.is_empty() {
        return Ok((
            LoweredFileModel {
                model: FileModel {
                    hazard_lines: sfc_hazards,
                    is_tooling_file,
                    ..codeint_model::empty_file_model(base_source_set)
                },
                function_token_spans: Vec::new(),
            },
            Vec::new(),
        ));
    }
    let mut state = SfcAccumulator::new(base_source_set, sfc_hazards);
    for block in extracted.scripts {
        let padded = pad_lines(block.start_line, block.body);
        let (lowered, type_only) = lower_script(path, &padded, block.source_type)?;
        state.merge(lowered, type_only)?;
    }
    Ok(state.finish(is_tooling_file))
}

struct SfcAccumulator {
    source_set: codeint_model::language::SourceSet,
    total_lines: u32,
    functions: Vec<(codeint_model::language::Function, Option<TokenRange>)>,
    tokens: Vec<codeint_model::Token>,
    flagged: Vec<codeint_model::language::FlaggedLine>,
    hazards: Vec<codeint_model::language::HazardLine>,
    seen_imports: BTreeSet<(u8, String)>,
    imports: Vec<ImportEdge>,
    seen_type_only: BTreeSet<(u8, String)>,
    type_only: Vec<ImportEdge>,
    facts: codeint_model::FileBoundaryFacts,
}

impl SfcAccumulator {
    fn new(
        source_set: codeint_model::language::SourceSet,
        hazards: Vec<codeint_model::language::HazardLine>,
    ) -> Self {
        Self {
            source_set,
            total_lines: 0,
            functions: Vec::new(),
            tokens: Vec::new(),
            flagged: Vec::new(),
            hazards,
            seen_imports: BTreeSet::new(),
            imports: Vec::new(),
            seen_type_only: BTreeSet::new(),
            type_only: Vec::new(),
            facts: codeint_model::FileBoundaryFacts::default(),
        }
    }

    fn merge(
        &mut self,
        lowered: LoweredFileModel,
        type_only: Vec<ImportEdge>,
    ) -> Result<(), LowerError> {
        let token_offset = self.tokens.len();
        if lowered.model.source_set == codeint_model::language::SourceSet::Generated {
            self.source_set = codeint_model::language::SourceSet::Generated;
        }
        self.total_lines = self
            .total_lines
            .checked_add(lowered.model.source_lines)
            .ok_or(LowerError::TooLarge)?;
        for (function, span) in lowered
            .model
            .functions
            .into_iter()
            .zip(lowered.function_token_spans)
        {
            let shifted = span.map(|range| TokenRange {
                start: range.start + token_offset,
                end: range.end + token_offset,
            });
            self.functions.push((function, shifted));
        }
        self.tokens.extend(lowered.model.tokens);
        self.flagged.extend(lowered.model.flagged_lines);
        self.hazards.extend(lowered.model.hazard_lines);
        extend_unique_edges(
            &mut self.seen_imports,
            &mut self.imports,
            lowered.model.runtime_imports,
        );
        extend_unique_edges(&mut self.seen_type_only, &mut self.type_only, type_only);
        if let Some(bytes) = lowered.model.scope_artifact.as_deref()
            && let Some(facts) = codeint_model::FileBoundaryFacts::decode(bytes)
        {
            boundary_facts::merge_boundary_facts(&mut self.facts, facts);
        }
        Ok(())
    }
    fn finish(mut self, is_tooling_file: bool) -> (LoweredFileModel, Vec<ImportEdge>) {
        self.functions.sort_by_key(|(f, _)| (f.line, f.end_line));
        let (functions, function_token_spans): (Vec<_>, Vec<_>) =
            self.functions.into_iter().unzip();
        self.flagged
            .sort_by(|a, b| a.line.cmp(&b.line).then_with(|| a.rule.cmp(&b.rule)));
        self.hazards
            .sort_by(|a, b| a.line.cmp(&b.line).then_with(|| a.rule.cmp(&b.rule)));
        self.hazards.dedup();
        let scope_artifact = (!self.facts.is_empty()).then(|| self.facts.encode());
        (
            LoweredFileModel {
                model: FileModel {
                    source_lines: self.total_lines,
                    functions,
                    tokens: self.tokens,
                    flagged_lines: self.flagged,
                    hazard_lines: self.hazards,
                    runtime_imports: self.imports,
                    is_tooling_file,
                    scope_artifact,
                    ..codeint_model::empty_file_model(self.source_set)
                },
                function_token_spans,
            },
            self.type_only,
        )
    }
}

fn extend_unique_edges(
    seen: &mut BTreeSet<(u8, String)>,
    out: &mut Vec<ImportEdge>,
    edges: Vec<ImportEdge>,
) {
    for spec in edges {
        if seen.insert((spec.kind as u8, spec.specifier.clone())) {
            out.push(spec);
        }
    }
}

fn pad_lines(start_line: u32, body: &str) -> String {
    let prefix_newlines = start_line.saturating_sub(1) as usize;
    let mut out = String::with_capacity(prefix_newlines + body.len());
    out.extend(std::iter::repeat_n('\n', prefix_newlines));
    out.push_str(body);
    out
}

fn header_comments<'a>(
    text: &'a str,
    comments: &'a [oxc_ast::Comment],
    lexed: &[oxc_parser::Token],
) -> impl Iterator<Item = &'a str> {
    let first_code = lexed
        .iter()
        .find(|token| tokens::is_code_token(token.kind()))
        .map_or(u32::MAX, oxc_parser::Token::start);
    comments
        .iter()
        .take_while(move |comment| comment.span.end <= first_code)
        .map(|comment| &text[comment.span.start as usize..comment.span.end as usize])
}

fn position(text: &str, offset: usize) -> String {
    let before = text.get(..offset).unwrap_or(text);
    let line_start = before.rfind('\n').map_or(0, |newline| newline + 1);
    let line = before.matches('\n').count() + 1;
    let column = before[line_start..].chars().count() + 1;
    format!("line {line}, column {column}")
}

fn blank_out(text: &str, spans: impl Iterator<Item = std::ops::Range<usize>>) -> String {
    let mut code = String::with_capacity(text.len());
    let mut cursor = 0;
    for span in spans {
        code.push_str(&text[cursor..span.start]);
        for character in text[span.clone()].chars() {
            if character == '\n' {
                code.push('\n');
            } else {
                code.extend(std::iter::repeat_n(' ', character.len_utf8()));
            }
        }
        cursor = span.end;
    }
    code.push_str(&text[cursor..]);
    code
}
