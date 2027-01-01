use std::collections::{BTreeMap, HashMap, HashSet};
use std::string::FromUtf8Error;
use std::sync::RwLock;
#[cfg(test)]
use std::sync::atomic::{AtomicUsize, Ordering};

use codeint_config::{ConfigFileKind, LanguageCoverage};
use codeint_git::{BlobId, Snapshot};
use codeint_model::{
    CodeModel, FileExports, InlineSuppression, LowerError, LoweredFileModel, RepoPath,
    ScriptBinaryInvocation, SkippedFile, SourceFile, TokenRange, Workspace, language,
    scan_suppressions_for_path, settle_source_set, validate_file_diagnostics,
    validate_hazard_lines,
};
use codeint_plugin_host::{
    CSS_PLUGIN_NAME, NamedLanguagePlugin, is_embedded_style_host, lower_embedded_styles,
    lower_with_spans_and_type_only_imports, sha256,
};
use codeint_report::FileDiagnosticEntry;
use rayon::prelude::{IndexedParallelIterator, IntoParallelRefIterator, ParallelIterator};

use super::errors::CheckError;

#[derive(Clone, Copy)]
pub(crate) struct VersionedLanguagePlugin<'a> {
    pub(crate) named: NamedLanguagePlugin<'a>,
    pub(crate) version: &'a str,
}

#[derive(Clone, Debug, PartialEq, Eq, Hash)]
enum ContentIdentity {
    Blob(BlobId),
    Sha256([u8; 32]),
}

#[derive(Clone, Debug, PartialEq, Eq, Hash)]
struct LoweringCacheKey {
    path: RepoPath,
    content: ContentIdentity,
    plugin_name: String,
    plugin_version: String,
    dialect: Option<String>,
}

#[derive(Default)]
pub(crate) struct LoweringCache {
    entries: RwLock<HashMap<LoweringCacheKey, LoweredOutcome>>,
    #[cfg(test)]
    hits: AtomicUsize,
    #[cfg(test)]
    misses: AtomicUsize,
}

impl LoweringCache {
    pub(crate) fn new() -> LoweringCache {
        LoweringCache::default()
    }

    fn get(&self, key: &LoweringCacheKey) -> Option<LoweredOutcome> {
        let entries = self
            .entries
            .read()
            .unwrap_or_else(|poisoned| poisoned.into_inner());
        let found = entries.get(key).cloned();
        #[cfg(test)]
        if found.is_some() {
            self.hits.fetch_add(1, Ordering::Relaxed);
        }
        found
    }

    fn insert(&self, key: LoweringCacheKey, value: LoweredOutcome) {
        #[cfg(test)]
        self.misses.fetch_add(1, Ordering::Relaxed);
        let mut entries = self
            .entries
            .write()
            .unwrap_or_else(|poisoned| poisoned.into_inner());
        entries.insert(key, value);
    }

    #[cfg(test)]
    pub(crate) fn hit_count(&self) -> usize {
        self.hits.load(Ordering::Relaxed)
    }

    #[cfg(test)]
    pub(crate) fn miss_count(&self) -> usize {
        self.misses.load(Ordering::Relaxed)
    }
}

pub(super) struct CollectedPluginModels {
    pub(super) models: Vec<CodeModel>,
    pub(super) type_only_imports: Vec<Vec<(RepoPath, language::ImportEdge)>>,
    pub(super) file_line_counts: BTreeMap<RepoPath, usize>,
    pub(super) file_dialects: Vec<BTreeMap<RepoPath, Option<String>>>,
    pub(super) file_diagnostics: Vec<FileDiagnosticEntry>,
}

#[derive(Clone)]
pub(super) struct LoweredOutcome {
    file: LoweredFile,
    exports: Option<FileExports>,
    line_count: Option<(RepoPath, usize)>,
    dialect: Option<String>,
    suppressions: Vec<InlineSuppression>,
}

#[derive(Clone)]
enum LoweredFile {
    Measured {
        file: Box<SourceFile>,
        function_token_spans: Vec<Option<TokenRange>>,
        type_only_imports: Vec<language::ImportEdge>,
        script_binaries: Vec<ScriptBinaryInvocation>,
    },
    DeclarationOnly(RepoPath),
    Skipped(SkippedFile),
    Omitted,
}

pub(super) fn assign_files_to_plugins<'tree>(
    tree: &'tree Snapshot,
    plugins: &[NamedLanguagePlugin<'_>],
    coverage: &[LanguageCoverage<'_>],
    config_file: ConfigFileKind,
) -> Result<Vec<(&'tree RepoPath, usize)>, CheckError> {
    let mut plugins_by_extension: BTreeMap<String, Vec<usize>> = BTreeMap::new();
    for (index, named) in plugins.iter().enumerate() {
        for extension in named.plugin.extensions() {
            let claimants = plugins_by_extension
                .entry(extension.to_ascii_lowercase())
                .or_default();
            if !claimants.contains(&index) {
                claimants.push(index);
            }
        }
    }
    for (extension, claimants) in &plugins_by_extension {
        if claimants.len() < 2 {
            continue;
        }
        let unrestricted: Vec<usize> = claimants
            .iter()
            .copied()
            .filter(|&index| coverage[index].covers_all())
            .collect();
        if unrestricted.len() >= 2 {
            let (first, second) = first_two_plugin_names(plugins, &unrestricted);
            return Err(CheckError::ExtensionConflict {
                config_file,
                first,
                second,
                extension: extension.clone(),
                path: None,
            });
        }
    }
    let mut covered_files = Vec::new();
    for path in tree.files() {
        let Some(extension) = path.extension() else {
            continue;
        };
        let normalized_extension = extension.to_ascii_lowercase();
        let Some(claimants) = plugins_by_extension.get(&normalized_extension) else {
            continue;
        };
        let matching: Vec<usize> = claimants
            .iter()
            .copied()
            .filter(|&index| coverage[index].covers(path))
            .collect();
        match matching.as_slice() {
            [] => {}
            [index] => covered_files.push((path, *index)),
            many => {
                let (first, second) = first_two_plugin_names(plugins, many);
                return Err(CheckError::ExtensionConflict {
                    config_file,
                    first,
                    second,
                    extension: normalized_extension,
                    path: Some(path.clone()),
                });
            }
        }
    }
    Ok(covered_files)
}

pub(super) fn append_embedded_style_files<'tree>(
    tree: &'tree Snapshot,
    plugins: &[NamedLanguagePlugin<'_>],
    coverage: &[LanguageCoverage<'_>],
    mut covered_files: Vec<(&'tree RepoPath, usize)>,
) -> Vec<(&'tree RepoPath, usize)> {
    let Some(css_index) = plugins
        .iter()
        .position(|plugin| plugin.name == CSS_PLUGIN_NAME)
    else {
        return covered_files;
    };
    for path in tree.files() {
        let normalized_path = path.with_lowercase_extension();
        if is_embedded_style_host(normalized_path.as_ref()) && coverage[css_index].covers(path) {
            covered_files.push((path, css_index));
        }
    }
    covered_files
}

fn first_two_plugin_names(
    plugins: &[NamedLanguagePlugin<'_>],
    indices: &[usize],
) -> (String, String) {
    let mut names: Vec<&str> = indices.iter().map(|&index| plugins[index].name).collect();
    names.sort_unstable();
    (names[0].to_owned(), names[1].to_owned())
}

fn listed_hazard_rules_by_plugin(plugins: &[VersionedLanguagePlugin<'_>]) -> Vec<HashSet<String>> {
    plugins
        .iter()
        .map(|entry| {
            if entry.named.plugin.has_hazard_rules() {
                entry.named.plugin.hazard_rules().into_iter().collect()
            } else {
                HashSet::new()
            }
        })
        .collect()
}

pub(super) fn lower_covered_files(
    tree: &Snapshot,
    plugins: &[VersionedLanguagePlugin<'_>],
    covered_files: &[(&RepoPath, usize)],
    file_dialects: &[Option<String>],
    config_file: ConfigFileKind,
    lowering_cache: Option<&LoweringCache>,
) -> Result<Vec<(usize, LoweredOutcome)>, CheckError> {
    let listed_hazard_rules = listed_hazard_rules_by_plugin(plugins);
    let reader = tree.parallel_reader();
    covered_files
        .par_iter()
        .zip(file_dialects.par_iter())
        .map_init(
            || reader.thread_local(),
            |local_reader, (&(path, index), dialect)| {
                let plugin = plugins[index];
                let blob_key = lowering_cache.and_then(|_| {
                    local_reader.blob_id(path).map(|blob_id| LoweringCacheKey {
                        path: path.clone(),
                        content: ContentIdentity::Blob(blob_id),
                        plugin_name: plugin.named.name.to_owned(),
                        plugin_version: plugin.version.to_owned(),
                        dialect: dialect.clone(),
                    })
                });
                if let (Some(cache), Some(key)) = (lowering_cache, blob_key.as_ref())
                    && let Some(cached) = cache.get(key)
                {
                    return Ok((index, cached));
                }
                let bytes = local_reader.read(path)?;
                let cache_key = match (lowering_cache, blob_key) {
                    (Some(_), Some(key)) => Some(key),
                    (Some(_), None) => {
                        let key = LoweringCacheKey {
                            path: path.clone(),
                            content: ContentIdentity::Sha256(sha256(&bytes)),
                            plugin_name: plugin.named.name.to_owned(),
                            plugin_version: plugin.version.to_owned(),
                            dialect: dialect.clone(),
                        };
                        if let Some(cached) = lowering_cache.and_then(|cache| cache.get(&key)) {
                            return Ok((index, cached));
                        }
                        Some(key)
                    }
                    (None, _) => None,
                };
                let lowered = lower_bytes(
                    bytes,
                    path,
                    &plugin.named,
                    dialect.as_deref(),
                    &listed_hazard_rules[index],
                    config_file,
                )?;
                if let (Some(cache), Some(key)) = (lowering_cache, cache_key) {
                    cache.insert(key, lowered.clone());
                }
                Ok((index, lowered))
            },
        )
        .collect()
}

pub(super) fn collect_plugin_models(
    plugin_count: usize,
    workspace: Workspace,
    outcomes: Vec<(usize, LoweredOutcome)>,
) -> CollectedPluginModels {
    let mut collected = CollectedPluginModels {
        models: (0..plugin_count)
            .map(|_| CodeModel {
                workspace: workspace.clone(),
                ..CodeModel::default()
            })
            .collect(),
        type_only_imports: vec![Vec::new(); plugin_count],
        file_line_counts: BTreeMap::new(),
        file_dialects: vec![BTreeMap::new(); plugin_count],
        file_diagnostics: Vec::new(),
    };
    for (index, outcome) in outcomes {
        if let Some((path, lines)) = outcome.line_count {
            collected.file_line_counts.insert(path, lines);
        }
        match outcome.file {
            LoweredFile::Measured {
                file,
                function_token_spans,
                type_only_imports,
                script_binaries,
            } => {
                collected.models[index]
                    .script_binaries
                    .extend(script_binaries);
                record_measured_file(
                    &mut collected,
                    index,
                    MeasuredFileInput {
                        file: *file,
                        function_token_spans,
                        type_only_imports,
                        dialect: outcome.dialect,
                        exports: outcome.exports,
                        suppressions: outcome.suppressions,
                    },
                );
            }
            LoweredFile::DeclarationOnly(path) => {
                collected.models[index].declaration_only.push(path);
            }
            LoweredFile::Skipped(skipped) => collected.models[index].skipped.push(skipped),
            LoweredFile::Omitted => {}
        }
    }
    sort_and_dedup_file_diagnostics(&mut collected.file_diagnostics);
    collected
}

struct MeasuredFileInput {
    file: SourceFile,
    function_token_spans: Vec<Option<TokenRange>>,
    type_only_imports: Vec<language::ImportEdge>,
    dialect: Option<String>,
    exports: Option<FileExports>,
    suppressions: Vec<InlineSuppression>,
}

fn record_measured_file(
    collected: &mut CollectedPluginModels,
    index: usize,
    input: MeasuredFileInput,
) {
    let MeasuredFileInput {
        file,
        function_token_spans,
        type_only_imports: file_type_only_imports,
        dialect,
        exports,
        suppressions,
    } = input;
    let model = &mut collected.models[index];
    for diagnostic in &file.model.diagnostics {
        collected.file_diagnostics.push(FileDiagnosticEntry {
            path: file.path.to_string(),
            line: diagnostic.line,
            kind: diagnostic.kind.clone(),
            message: diagnostic.message.clone(),
        });
    }
    collected.file_dialects[index].insert(file.path.clone(), dialect);
    if let Some(exports) = exports {
        model.file_exports.insert(file.path.clone(), exports);
    }
    if !suppressions.is_empty() {
        model.suppressions.insert(file.path.clone(), suppressions);
    }
    if !function_token_spans.is_empty() {
        model
            .function_token_spans
            .insert(file.path.clone(), function_token_spans);
    }
    for edge in file_type_only_imports {
        collected.type_only_imports[index].push((file.path.clone(), edge));
    }
    model.files.push(file);
}

pub(super) fn sort_and_dedup_file_diagnostics(diagnostics: &mut Vec<FileDiagnosticEntry>) {
    diagnostics.sort_by(|left, right| {
        (
            left.path.as_str(),
            left.line,
            left.kind.as_str(),
            left.message.as_str(),
        )
            .cmp(&(
                right.path.as_str(),
                right.line,
                right.kind.as_str(),
                right.message.as_str(),
            ))
    });
    diagnostics.dedup();
}

fn lower_bytes(
    bytes: Vec<u8>,
    path: &RepoPath,
    named: &NamedLanguagePlugin<'_>,
    dialect: Option<&str>,
    listed_hazard_rules: &HashSet<String>,
    config_file: ConfigFileKind,
) -> Result<LoweredOutcome, CheckError> {
    let text = match String::from_utf8(bytes) {
        Ok(text) => text,
        Err(error) => {
            return Ok(LoweredOutcome {
                file: LoweredFile::Skipped(not_utf8(path.clone(), &error)),
                exports: None,
                line_count: None,
                dialect: dialect.map(str::to_owned),
                suppressions: Vec::new(),
            });
        }
    };
    let line_count = text.lines().count();
    let recorded_lines = Some((path.clone(), line_count));
    let Some(lowered_result) = lower_text_for_plugin(named, path, &text, dialect) else {
        return Ok(LoweredOutcome {
            file: LoweredFile::Omitted,
            exports: None,
            line_count: None,
            dialect: dialect.map(str::to_owned),
            suppressions: Vec::new(),
        });
    };
    match lowered_result {
        Ok((lowered, type_only_imports)) => finalize_measured_file(
            lowered,
            type_only_imports,
            MeasuredFileContext {
                path,
                text: &text,
                line_count,
                named,
                dialect,
                listed_hazard_rules,
                config_file,
            },
        ),
        Err(LowerError::DeclarationOnly) => Ok(LoweredOutcome {
            file: LoweredFile::DeclarationOnly(path.clone()),
            exports: None,
            line_count: recorded_lines,
            dialect: dialect.map(str::to_owned),
            suppressions: Vec::new(),
        }),
        Err(LowerError::Contract(error)) => Err(CheckError::language_plugin(config_file, error)),
        Err(reason) => Ok(LoweredOutcome {
            file: LoweredFile::Skipped(SkippedFile {
                path: path.clone(),
                reason: reason.to_string(),
            }),
            exports: None,
            line_count: recorded_lines,
            dialect: dialect.map(str::to_owned),
            suppressions: Vec::new(),
        }),
    }
}

struct MeasuredFileContext<'a> {
    path: &'a RepoPath,
    text: &'a str,
    line_count: usize,
    named: &'a NamedLanguagePlugin<'a>,
    dialect: Option<&'a str>,
    listed_hazard_rules: &'a HashSet<String>,
    config_file: ConfigFileKind,
}

type LoweredPluginResult = Result<(LoweredFileModel, Vec<language::ImportEdge>), LowerError>;

fn lower_text_for_plugin(
    named: &NamedLanguagePlugin<'_>,
    path: &RepoPath,
    text: &str,
    dialect: Option<&str>,
) -> Option<LoweredPluginResult> {
    let normalized_path = path.with_lowercase_extension();
    if named.name == CSS_PLUGIN_NAME && is_embedded_style_host(normalized_path.as_ref()) {
        return match lower_embedded_styles(normalized_path.as_ref(), text) {
            Ok(Some(model)) => Some(Ok((
                LoweredFileModel {
                    model,
                    function_token_spans: Vec::new(),
                },
                Vec::new(),
            ))),
            Ok(None) => None,
            Err(error) => Some(Err(error)),
        };
    }
    Some(lower_with_spans_and_type_only_imports(
        named,
        normalized_path.as_ref(),
        text,
        dialect,
    ))
}

fn finalize_measured_file(
    lowered: LoweredFileModel,
    type_only_imports: Vec<language::ImportEdge>,
    context: MeasuredFileContext<'_>,
) -> Result<LoweredOutcome, CheckError> {
    let mut file = lowered.model;
    validate_hazard_lines(
        context.named.name,
        context.path,
        context.line_count,
        &file.hazard_lines,
        context.listed_hazard_rules,
    )
    .map_err(|error| CheckError::language_plugin(context.config_file, error))?;
    validate_file_diagnostics(
        context.named.name,
        context.path,
        context.line_count,
        &file.diagnostics,
    )
    .map_err(|error| CheckError::language_plugin(context.config_file, error))?;
    for function in &mut file.functions {
        function.coverage = None;
    }
    if !context.named.plugin.has_imports() {
        file.program_start = false;
    }
    file.source_set = settle_source_set(context.path, context.text, file.source_set);
    let normalized_path = context.path.with_lowercase_extension();
    let exports = context.named.project_policy.and_then(|policy| {
        policy
            .extract_exports(normalized_path.as_ref(), context.text)
            .ok()
            .flatten()
    });
    let script_binaries = context
        .named
        .project_policy
        .map(|policy| policy.file_script_binaries(context.path, context.text))
        .unwrap_or_default();
    Ok(LoweredOutcome {
        file: LoweredFile::Measured {
            file: Box::new(SourceFile {
                path: context.path.clone(),
                model: file,
            }),
            function_token_spans: lowered.function_token_spans,
            type_only_imports,
            script_binaries,
        },
        exports,
        line_count: Some((context.path.clone(), context.line_count)),
        dialect: context.dialect.map(str::to_owned),
        suppressions: scan_suppressions_for_path(context.path, context.text),
    })
}

fn not_utf8(path: RepoPath, error: &FromUtf8Error) -> SkippedFile {
    SkippedFile {
        path,
        reason: format!("not valid UTF-8: {}", error.utf8_error()),
    }
}
