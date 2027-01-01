use std::collections::BTreeMap;

use codeint_lang_batch::Batch;
use codeint_lang_csharp::CSharp;
use codeint_lang_css::Css;
use codeint_lang_dart::Dart;
use codeint_lang_go::Go;
use codeint_lang_php::Php;
use codeint_lang_powershell::PowerShell;
use codeint_lang_python::Python;
use codeint_lang_rust::Rust;
use codeint_lang_shell::Shell;
use codeint_lang_sql::Sql;
use codeint_lang_ts::TypeScriptAndJavaScript;
use codeint_model::{
    FileModel, LanguagePlugin, LowerError, LoweredFileModel, ProjectPolicy, RepoPath, language,
};

pub const TYPESCRIPT_JAVASCRIPT_PLUGIN_NAME: &str = "typescript-javascript";
pub const PYTHON_PLUGIN_NAME: &str = "python";
pub const CSS_PLUGIN_NAME: &str = "css";

const BUILT_IN_SQL: Sql = Sql::new();

#[derive(Clone, Copy)]
pub struct NamedLanguagePlugin<'plugin> {
    pub name: &'plugin str,
    pub plugin: &'plugin dyn LanguagePlugin,
    pub project_policy: Option<&'plugin dyn ProjectPolicy>,
}

impl<'plugin> NamedLanguagePlugin<'plugin> {
    pub const fn new(name: &'plugin str, plugin: &'plugin dyn LanguagePlugin) -> Self {
        Self {
            name,
            plugin,
            project_policy: None,
        }
    }

    pub const fn with_project_policy(mut self, project_policy: &'plugin dyn ProjectPolicy) -> Self {
        self.project_policy = Some(project_policy);
        self
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct BuiltInLanguageDescriptor {
    pub name: String,
    pub extensions: Vec<String>,
}

const BUILT_IN_LANGUAGE_PLUGINS: [NamedLanguagePlugin<'static>; 12] = [
    NamedLanguagePlugin::new(TYPESCRIPT_JAVASCRIPT_PLUGIN_NAME, &TypeScriptAndJavaScript)
        .with_project_policy(&TypeScriptAndJavaScript),
    NamedLanguagePlugin::new("rust", &Rust).with_project_policy(&Rust),
    NamedLanguagePlugin::new("php", &Php),
    NamedLanguagePlugin::new("dart", &Dart).with_project_policy(&Dart),
    NamedLanguagePlugin::new(PYTHON_PLUGIN_NAME, &Python),
    NamedLanguagePlugin::new("go", &Go).with_project_policy(&Go),
    NamedLanguagePlugin::new("sql", &BUILT_IN_SQL),
    NamedLanguagePlugin::new("shell", &Shell).with_project_policy(&Shell),
    NamedLanguagePlugin::new("csharp", &CSharp).with_project_policy(&CSharp),
    NamedLanguagePlugin::new(CSS_PLUGIN_NAME, &Css),
    NamedLanguagePlugin::new("batch", &Batch).with_project_policy(&Batch),
    NamedLanguagePlugin::new("powershell", &PowerShell).with_project_policy(&PowerShell),
];

pub fn is_embedded_style_host(path: &RepoPath) -> bool {
    codeint_lang_css::is_embedded_style_host(path)
}

pub fn lower_embedded_styles(path: &RepoPath, text: &str) -> Result<Option<FileModel>, LowerError> {
    codeint_lang_css::lower_embedded_styles(path, text)
}

pub fn lower_with_spans_and_type_only_imports(
    named: &NamedLanguagePlugin<'_>,
    path: &RepoPath,
    text: &str,
    dialect: Option<&str>,
) -> Result<(LoweredFileModel, Vec<language::ImportEdge>), LowerError> {
    match named.name {
        TYPESCRIPT_JAVASCRIPT_PLUGIN_NAME => {
            codeint_lang_ts::lower_with_spans_and_type_only_imports(path, text)
        }
        PYTHON_PLUGIN_NAME => {
            codeint_lang_python::lower_with_spans_and_type_only_imports(path, text)
        }
        _ => codeint_model::lower_with_spans(named.plugin, path, text, dialect)
            .map(|lowered| (lowered, Vec::new())),
    }
}

pub fn lower_with_type_only_imports(
    named: &NamedLanguagePlugin<'_>,
    path: &RepoPath,
    text: &str,
    dialect: Option<&str>,
) -> Result<(FileModel, Vec<language::ImportEdge>), LowerError> {
    lower_with_spans_and_type_only_imports(named, path, text, dialect)
        .map(|(lowered, type_only)| (lowered.model, type_only))
}
pub fn built_in_language_plugins() -> &'static [NamedLanguagePlugin<'static>] {
    &BUILT_IN_LANGUAGE_PLUGINS
}

pub fn built_in_language_plugin(name: &str) -> Option<NamedLanguagePlugin<'static>> {
    BUILT_IN_LANGUAGE_PLUGINS
        .iter()
        .copied()
        .find(|named| named.name == name)
}

pub fn built_in_language_names() -> Vec<&'static str> {
    BUILT_IN_LANGUAGE_PLUGINS
        .iter()
        .map(|named| named.name)
        .collect()
}

pub fn built_in_language_descriptors() -> Vec<BuiltInLanguageDescriptor> {
    BUILT_IN_LANGUAGE_PLUGINS
        .iter()
        .map(|named| BuiltInLanguageDescriptor {
            name: named.name.to_owned(),
            extensions: named.plugin.extensions(),
        })
        .collect()
}

pub fn built_in_language_hazard_rules() -> BTreeMap<String, Vec<String>> {
    BUILT_IN_LANGUAGE_PLUGINS
        .iter()
        .filter(|named| named.plugin.has_hazard_rules())
        .map(|named| (named.name.to_owned(), named.plugin.hazard_rules()))
        .collect()
}

pub fn built_in_language_flagged_line_rules() -> BTreeMap<String, Vec<String>> {
    BUILT_IN_LANGUAGE_PLUGINS
        .iter()
        .map(|named| (named.name.to_owned(), named.plugin.flagged_line_rules()))
        .collect()
}

pub fn built_in_language_framework_profiles() -> BTreeMap<String, Vec<String>> {
    BUILT_IN_LANGUAGE_PLUGINS
        .iter()
        .filter_map(|named| {
            let profiles = named.plugin.known_framework_profiles();
            (!profiles.is_empty()).then(|| (named.name.to_owned(), profiles))
        })
        .collect()
}

pub fn built_in_language_dialects() -> BTreeMap<String, Vec<String>> {
    BUILT_IN_LANGUAGE_PLUGINS
        .iter()
        .map(|named| (named.name.to_owned(), named.plugin.known_dialects()))
        .collect()
}
