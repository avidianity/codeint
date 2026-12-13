use std::collections::{BTreeMap, BTreeSet};

use codeint_lang_csharp::CSharp;
pub use codeint_lang_csharp::{CSharpProjectOwnership, CSharpWithTestFiles};
use codeint_lang_dart::Dart;
use codeint_lang_go::Go;
use codeint_lang_php::Php;
use codeint_lang_python::Python;
use codeint_lang_rust::Rust;
use codeint_lang_shell::Shell;
use codeint_lang_sql::Sql;
use codeint_lang_ts::TypeScriptAndJavaScript;
use codeint_model::{FileModel, LanguagePlugin, LowerError, RepoPath, language};

pub const TYPESCRIPT_JAVASCRIPT_PLUGIN_NAME: &str = "typescript-javascript";
pub const PYTHON_PLUGIN_NAME: &str = "python";
pub const CSHARP_PLUGIN_NAME: &str = "csharp";

const BUILT_IN_SQL: Sql = Sql::new();

#[derive(Clone, Copy)]
pub struct NamedLanguagePlugin<'plugin> {
    pub name: &'plugin str,
    pub plugin: &'plugin dyn LanguagePlugin,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct BuiltInLanguageDescriptor {
    pub name: String,
    pub extensions: Vec<String>,
}

const BUILT_IN_LANGUAGE_PLUGINS: [NamedLanguagePlugin<'static>; 9] = [
    NamedLanguagePlugin {
        name: TYPESCRIPT_JAVASCRIPT_PLUGIN_NAME,
        plugin: &TypeScriptAndJavaScript,
    },
    NamedLanguagePlugin {
        name: "rust",
        plugin: &Rust,
    },
    NamedLanguagePlugin {
        name: "php",
        plugin: &Php,
    },
    NamedLanguagePlugin {
        name: "dart",
        plugin: &Dart,
    },
    NamedLanguagePlugin {
        name: PYTHON_PLUGIN_NAME,
        plugin: &Python,
    },
    NamedLanguagePlugin {
        name: "go",
        plugin: &Go,
    },
    NamedLanguagePlugin {
        name: "sql",
        plugin: &BUILT_IN_SQL,
    },
    NamedLanguagePlugin {
        name: "shell",
        plugin: &Shell,
    },
    NamedLanguagePlugin {
        name: CSHARP_PLUGIN_NAME,
        plugin: &CSharp,
    },
];

pub fn csharp_project_ownership(manifests: &[codeint_model::Manifest]) -> CSharpProjectOwnership {
    codeint_lang_csharp::project_ownership(manifests)
}

pub fn csharp_plugin_with_test_files(test_files: BTreeSet<String>) -> CSharpWithTestFiles {
    codeint_lang_csharp::with_test_files(test_files)
}

pub fn lower_with_type_only_imports(
    named: &NamedLanguagePlugin<'_>,
    path: &RepoPath,
    text: &str,
    dialect: Option<&str>,
) -> Result<(FileModel, Vec<language::ImportEdge>), LowerError> {
    match named.name {
        TYPESCRIPT_JAVASCRIPT_PLUGIN_NAME => {
            codeint_lang_ts::lower_with_type_only_imports(path, text)
        }
        PYTHON_PLUGIN_NAME => codeint_lang_python::lower_with_type_only_imports(path, text),
        _ => named
            .plugin
            .lower(path, text, dialect)
            .map(|model| (model, Vec::new())),
    }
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
