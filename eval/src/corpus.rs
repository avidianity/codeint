use std::collections::BTreeSet;
use std::path::Path;

use codeint_model::RepoPath;
use codeint_plugin_host::{built_in_language_names, built_in_language_plugin};
use serde::{Deserialize, Serialize};

use crate::error::{EvaluationError, io_error};
use crate::facts::FactSet;
use crate::lowering::has_extension;

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Corpus {
    pub measured_on: String,
    pub repositories: Vec<CorpusEntry>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub case_studies: Vec<CaseStudy>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub fact_cases: Vec<FactCase>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct FactCase {
    pub language: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub dialect: Option<String>,
    pub name: String,
    pub path: String,
    pub source: Vec<String>,
    pub facts: FactSet,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct CaseStudy {
    pub name: String,
    pub url: String,
    pub before: String,
    pub after: String,
    pub change: String,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct CorpusEntry {
    pub name: String,
    pub language: String,
    pub bucket: SizeBucket,
    pub url: String,
    pub commit: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub panel: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub dialect: Option<String>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum SizeBucket {
    Small,
    Medium,
    Large,
}

impl SizeBucket {
    pub fn for_production_lines(lines: u64) -> Option<SizeBucket> {
        match lines {
            0..2_000 => None,
            2_000..10_000 => Some(SizeBucket::Small),
            10_000..50_000 => Some(SizeBucket::Medium),
            _ => Some(SizeBucket::Large),
        }
    }
}

pub fn load_corpus(path: &Path) -> Result<Corpus, EvaluationError> {
    let text = std::fs::read_to_string(path).map_err(io_error(path))?;
    let corpus: Corpus =
        serde_json::from_str(&text).map_err(|error| manifest_error(path, error.to_string()))?;
    let mut names = BTreeSet::new();
    for entry in &corpus.repositories {
        validate_entry(entry).map_err(|message| manifest_error(path, message))?;
        if !names.insert((
            entry.name.as_str(),
            entry.language.as_str(),
            entry.panel.as_deref(),
            entry.dialect.as_deref(),
        )) {
            return Err(manifest_error(
                path,
                format!("repository {} is listed twice", entry.label()),
            ));
        }
    }
    for study in &corpus.case_studies {
        validate_case_study(study).map_err(|message| manifest_error(path, message))?;
    }
    validate_fact_cases(&corpus).map_err(|message| manifest_error(path, message))?;
    Ok(corpus)
}

fn manifest_error(path: &Path, message: String) -> EvaluationError {
    EvaluationError::Manifest {
        path: path.to_path_buf(),
        message,
    }
}

impl CorpusEntry {
    pub fn label(&self) -> String {
        let scope = self.panel.as_deref().unwrap_or(self.language.as_str());
        match &self.dialect {
            Some(dialect) => format!("{} ({scope}:{dialect})", self.name),
            None => format!("{} ({scope})", self.name),
        }
    }
}

fn is_full_sha(commit: &str) -> bool {
    commit.len() == 40
        && commit
            .bytes()
            .all(|byte| matches!(byte, b'0'..=b'9' | b'a'..=b'f'))
}

fn is_safe_url(url: &str) -> bool {
    !url.is_empty()
        && !url.starts_with('-')
        && !url.chars().any(|ch| ch.is_whitespace() || ch == '\0')
}

fn validate_case_study(study: &CaseStudy) -> Result<(), String> {
    if study.name.is_empty() || !is_safe_url(&study.url) {
        return Err("every case study needs a name and a safe non-option url".to_owned());
    }
    for commit in [&study.before, &study.after] {
        if !is_full_sha(commit) {
            return Err(format!(
                "case study {} must pin both commits to 40 lowercase hexadecimal digits",
                study.name
            ));
        }
    }
    Ok(())
}

fn validate_fact_cases(corpus: &Corpus) -> Result<(), String> {
    let groups: BTreeSet<(&str, Option<&str>)> = corpus
        .repositories
        .iter()
        .map(|entry| (entry.language.as_str(), entry.dialect.as_deref()))
        .collect();
    let mut names = BTreeSet::new();
    for case in &corpus.fact_cases {
        let group = (case.language.as_str(), case.dialect.as_deref());
        if !groups.contains(&group) {
            return Err(format!(
                "fact case {:?} is for {}, which no repository in the manifest covers",
                case.name,
                language_title(&case.language, case.dialect.as_deref())
            ));
        }
        validate_fact_case(case)?;
        if !names.insert((group, case.name.as_str())) {
            return Err(format!("fact case {:?} is listed twice", case.name));
        }
    }
    Ok(())
}

fn validate_fact_case(case: &FactCase) -> Result<(), String> {
    if case.name.is_empty() {
        return Err("every fact case needs a name".to_owned());
    }
    let extensions = built_in_language_plugin(&case.language)
        .map(|named| named.plugin.extensions())
        .unwrap_or_default();
    if RepoPath::new(&case.path).is_err() || !has_extension(&case.path, &extensions) {
        return Err(format!(
            "fact case {:?} needs a relative path with an extension of {}",
            case.name, case.language
        ));
    }
    if case.facts == FactSet::default() {
        return Err(format!("fact case {:?} states no fact", case.name));
    }
    Ok(())
}

pub(crate) fn language_title(language: &str, dialect: Option<&str>) -> String {
    match dialect {
        Some(dialect) => format!("{language} ({dialect} Dialect)"),
        None => language.to_owned(),
    }
}

fn validate_entry(entry: &CorpusEntry) -> Result<(), String> {
    if entry.name.is_empty() || !is_safe_url(&entry.url) {
        return Err("every repository needs a name and a safe non-option url".to_owned());
    }
    if !built_in_language_names().contains(&entry.language.as_str()) {
        return Err(format!(
            "repository {} names {}, which is not a built-in Language plugin",
            entry.name, entry.language
        ));
    }
    if !is_full_sha(&entry.commit) {
        return Err(format!(
            "repository {} must pin commit to 40 lowercase hexadecimal digits",
            entry.name
        ));
    }
    if let Some(dialect) = &entry.dialect {
        let known = built_in_language_plugin(&entry.language)
            .map(|named| named.plugin.known_dialects())
            .unwrap_or_default();
        if !known.iter().any(|candidate| candidate == dialect) {
            return Err(format!(
                "repository {} names dialect {dialect} for {}, which supports {:?}",
                entry.name, entry.language, known
            ));
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests;
