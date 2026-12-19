#![forbid(unsafe_code)]

mod declarations;
mod entry_points;
mod frameworks;
mod functions;
mod imports;
mod lexer;
mod manifests;
mod namespace_facts;
mod preprocessor;
mod resolution;
mod rules;
mod source_set;
mod structural;

use std::collections::{BTreeSet, HashMap};

use codeint_model::scan::CoreReferenceRanges;
use codeint_model::{
    FileModel, FileScopeArtifact, FrameworkProfileResult, FrameworkProfileSelection,
    LanguagePlugin, LanguagePluginError, LowerError, Manifest, ManifestAnalysis,
    PackageFrameworkProfiles, ProjectOwnership, ProjectPolicy, ReferenceRanges, RepoPath,
    ScopeAnalysis, SourceFile, SourceSet, Token, TokenKind, language, token_text_hash,
};

use crate::lexer::CSharpKind;
use crate::namespace_facts::NamespaceFacts;

pub use manifests::CSharpProjectOwnership;
pub use resolution::resolve_imports_with_test_files;
pub use rules::flagged_line_rules;

pub fn project_ownership(manifests: &[codeint_model::Manifest]) -> CSharpProjectOwnership {
    CSharpProjectOwnership::from_manifests(manifests)
}

pub struct CSharpWithTestFiles {
    test_files: BTreeSet<String>,
    namespaces: HashMap<String, String>,
}

pub fn with_test_files(test_files: BTreeSet<String>) -> CSharpWithTestFiles {
    CSharpWithTestFiles {
        test_files,
        namespaces: HashMap::new(),
    }
}

impl CSharpWithTestFiles {
    pub fn with_namespaces(mut self, files: &[codeint_model::SourceFile]) -> Self {
        for file in files {
            if let Some(bytes) = &file.model.scope_artifact
                && let Ok(names) = std::str::from_utf8(bytes)
            {
                self.namespaces
                    .insert(file.path.as_str().to_owned(), names.to_owned());
            }
        }
        self
    }
}

impl LanguagePlugin for CSharpWithTestFiles {
    fn extensions(&self) -> Vec<String> {
        CSharp.extensions()
    }

    fn known_dialects(&self) -> Vec<String> {
        CSharp.known_dialects()
    }

    fn lower(
        &self,
        path: &RepoPath,
        text: &str,
        dialect: Option<&str>,
    ) -> Result<FileModel, LowerError> {
        CSharp.lower(path, text, dialect)
    }

    fn flagged_line_rules(&self) -> Vec<String> {
        CSharp.flagged_line_rules()
    }

    fn manifest_paths(
        &self,
        repository_paths: &[RepoPath],
    ) -> Result<Vec<String>, LanguagePluginError> {
        CSharp.manifest_paths(repository_paths)
    }

    fn analyze_manifests(
        &self,
        manifests: Vec<Manifest>,
    ) -> Result<ManifestAnalysis, LanguagePluginError> {
        CSharp.analyze_manifests(manifests)
    }

    fn resolve_imports(
        &self,
        repository_paths: &[RepoPath],
        manifests: Vec<Manifest>,
        requests: Vec<language::ImportRequest>,
        _package_profiles: &[PackageFrameworkProfiles],
    ) -> Result<Vec<language::Resolution>, LanguagePluginError> {
        Ok(resolution::resolve_indexed(
            repository_paths,
            &manifests,
            &requests,
            Some(&self.test_files),
            &self.namespaces,
        ))
    }

    fn entry_points(
        &self,
        repository_paths: &[RepoPath],
        manifests: Vec<Manifest>,
    ) -> Result<Vec<RepoPath>, LanguagePluginError> {
        CSharp.entry_points(repository_paths, manifests)
    }

    fn reference_ranges(&self) -> Result<ReferenceRanges, LanguagePluginError> {
        CSharp.reference_ranges()
    }

    fn known_framework_profiles(&self) -> Vec<String> {
        CSharp.known_framework_profiles()
    }

    fn resolve_framework_profiles(
        &self,
        package_root: &str,
        files: &[RepoPath],
        manifests: Vec<Manifest>,
        selection: FrameworkProfileSelection,
    ) -> Result<FrameworkProfileResult, LanguagePluginError> {
        CSharp.resolve_framework_profiles(package_root, files, manifests, selection)
    }

    fn has_hazard_rules(&self) -> bool {
        CSharp.has_hazard_rules()
    }

    fn hazard_rules(&self) -> Vec<String> {
        CSharp.hazard_rules()
    }

    fn has_imports(&self) -> bool {
        CSharp.has_imports()
    }

    fn has_scope_analysis(&self) -> bool {
        CSharp.has_scope_analysis()
    }

    fn analyze_scope(
        &self,
        package_root: &str,
        dialect: Option<&str>,
        artifacts: Vec<FileScopeArtifact>,
    ) -> Result<ScopeAnalysis, LanguagePluginError> {
        CSharp.analyze_scope(package_root, dialect, artifacts)
    }
}

pub struct CSharp;

impl ProjectPolicy for CSharp {
    fn project_ownership(&self, manifests: &[Manifest]) -> Option<Box<dyn ProjectOwnership>> {
        Some(Box::new(project_ownership(manifests)))
    }

    fn manifest_applies_to_package(&self, package_root: &str, manifest_path: &str) -> bool {
        manifests::is_ancestor_build_props(package_root, manifest_path)
    }

    fn import_resolver_for_files(&self, files: &[SourceFile]) -> Option<Box<dyn LanguagePlugin>> {
        let test_files: BTreeSet<String> = files
            .iter()
            .filter(|file| file.model.source_set == SourceSet::Test)
            .map(|file| file.path.as_str().to_owned())
            .collect();
        Some(Box::new(with_test_files(test_files).with_namespaces(files)))
    }

    fn catalog_override_facts(
        &self,
        manifests: &[Manifest],
    ) -> codeint_model::CatalogOverrideFacts {
        manifests::extract_catalog_override_facts(manifests)
    }
}

fn lower_csharp_with_spans(
    path: &str,
    text: &str,
) -> Result<codeint_model::LoweredFileModel, codeint_model::LowerError> {
    let lexed = lexer::scan(text).map_err(codeint_model::LowerError::from)?;
    let source_lines =
        u32::try_from(lexed.code_lines.len()).map_err(|_| codeint_model::LowerError::TooLarge)?;
    let using_scan = imports::scan(&lexed.tokens);
    let source_set = source_set::classify(path, &lexed.header_comments, &lexed.tokens);
    let extracted = functions::extract(&lexed.tokens, &lexed.code_lines)?;
    let mut model = codeint_model::empty_file_model(source_set);
    model.source_lines = source_lines;
    let declared = declarations::declared_names(&lexed.tokens);
    model.scope_artifact = Some(
        NamespaceFacts {
            declared_namespaces: declared.namespaces,
            declared_types: declared.types,
            top_level: declared.top_level,
            relative_usings: using_scan.relative_usings,
        }
        .encode(),
    );
    model.program_start = extracted.program_start;
    model.flagged_lines =
        rules::evaluate(&lexed.tokens, &lexed.code_lines, &extracted.block_bodies);
    model.functions = extracted.functions;
    model.is_tooling_file = source_set::is_tooling_file(path);
    model.runtime_imports = using_scan.imports;
    model.tokens = lexed
        .tokens
        .iter()
        .enumerate()
        .map(|(idx, tok)| {
            let kind = match tok.kind {
                _ if using_scan.import_token_indices.contains(&idx) => TokenKind::ImportOrExport,
                CSharpKind::Ident => TokenKind::Identifier,
                CSharpKind::StringLit | CSharpKind::CharLit | CSharpKind::NumberLit => {
                    TokenKind::Literal
                }
                CSharpKind::Keyword | CSharpKind::Punct => TokenKind::Other,
            };
            Token {
                kind,
                text_hash: token_text_hash(&tok.text),
                line: tok.line,
            }
        })
        .collect();
    Ok(codeint_model::LoweredFileModel {
        model,
        function_token_spans: extracted.function_token_spans,
    })
}

const CSHARP_CALIBRATION_SOURCE: &str = "codeint stratified panel of 100 C# repositories, ADR 0048, eval/panels.json, 2026-12-16, commit fa0fa001c651";

const CSHARP_RANGES: CoreReferenceRanges = CoreReferenceRanges::new(
    (0.122, 0.704),
    (0.116, 0.578),
    (0.001, 0.012),
    (0.035, 0.272),
    Some((0.000, 0.384)),
);

codeint_model::impl_builtin_language_plugin!(
    CSharp,
    ["cs"],
    lower_ext_spans(lower_csharp_with_spans, ".cs", "C#"),
    CSHARP_RANGES.build(CSHARP_CALIBRATION_SOURCE),
    flagged_lines(flagged_line_rules()),
    imports(
        manifests::manifest_paths,
        manifests::analyze_manifests,
        resolution::resolve_imports,
        entry_points::discover,
    ),
    frameworks(frameworks),
    hazards(none),
);
