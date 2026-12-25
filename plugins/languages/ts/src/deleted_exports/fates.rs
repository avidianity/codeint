use std::cell::{OnceCell, RefCell};
use std::collections::{BTreeSet, HashMap, HashSet};
use std::rc::Rc;

use codeint_model::{DeletedExport, ExportFate, ImportTarget, RepoPath, SourceChange};

use super::arrivals::Arrivals;
use super::module_facts::{Alias, Declared, ExportSource, ImportedBinding, ModuleFacts, Selection};
use super::outside_packages::OutsidePackages;
use super::test_file::ModuleUse;
use super::{is_script_path, relative_candidates};

type SharedFacts = Option<Rc<ModuleFacts>>;

pub(super) struct ExportFates<'change> {
    change: &'change dyn SourceChange,
    base_files: HashSet<&'change RepoPath>,
    base_facts: RefCell<HashMap<RepoPath, SharedFacts>>,
    head_facts: RefCell<HashMap<RepoPath, SharedFacts>>,
    arrivals: OnceCell<Option<Arrivals>>,
    outside: OnceCell<OutsidePackages>,
    fates: RefCell<HashMap<(RepoPath, Selection), ExportFate>>,
}

fn nothing_deleted() -> ExportFate {
    ExportFate::Deleted(BTreeSet::new())
}

fn all_of(fates: impl IntoIterator<Item = ExportFate>) -> ExportFate {
    fates
        .into_iter()
        .fold(nothing_deleted(), |total, fate| total.and(fate))
}

fn deleted(path: &RepoPath, name: &str) -> ExportFate {
    ExportFate::Deleted(BTreeSet::from([DeletedExport {
        path: path.clone(),
        name: name.to_owned(),
    }]))
}

impl<'change> ExportFates<'change> {
    pub(super) fn new(change: &'change dyn SourceChange) -> ExportFates<'change> {
        ExportFates {
            change,
            base_files: change.base_files().iter().collect(),
            base_facts: RefCell::default(),
            head_facts: RefCell::default(),
            arrivals: OnceCell::new(),
            outside: OnceCell::new(),
            fates: RefCell::default(),
        }
    }

    pub(super) fn of_uses(&self, importer: &RepoPath, uses: &BTreeSet<ModuleUse>) -> ExportFate {
        all_of(uses.iter().map(|used| self.of_use(importer, used)))
    }

    pub(super) fn of_use(&self, importer: &RepoPath, used: &ModuleUse) -> ExportFate {
        match used {
            ModuleUse::Unknown => ExportFate::Unknown,
            ModuleUse::Binding(binding) => self.of_binding(importer, binding),
            ModuleUse::RelativePath(text) => self
                .relative_file(importer, text)
                .map_or_else(nothing_deleted, |path| self.of_file(&path, &Selection::All)),
        }
    }

    pub(super) fn files_of_use(&self, importer: &RepoPath, used: &ModuleUse) -> Vec<RepoPath> {
        match used {
            ModuleUse::Unknown => Vec::new(),
            ModuleUse::Binding(binding) => match self.target(importer, &binding.specifier) {
                ImportTarget::Files(files) => files,
                _ => Vec::new(),
            },
            ModuleUse::RelativePath(text) => {
                self.relative_file(importer, text).into_iter().collect()
            }
        }
    }

    fn relative_file(&self, importer: &RepoPath, text: &str) -> Option<RepoPath> {
        relative_candidates(importer, text)
            .into_iter()
            .find(|candidate| self.base_files.contains(candidate))
    }

    fn target(&self, importer: &RepoPath, specifier: &str) -> ImportTarget {
        match self.change.base_import(importer, specifier) {
            ImportTarget::Unknown => self
                .relative_file(importer, specifier)
                .map_or(ImportTarget::Unknown, |path| {
                    ImportTarget::Files(vec![path])
                }),
            ImportTarget::OutsideRepository
                if !self
                    .outside
                    .get_or_init(|| OutsidePackages::read(self.change))
                    .provides(specifier) =>
            {
                ImportTarget::Unknown
            }
            target => target,
        }
    }

    fn of_binding(&self, importer: &RepoPath, binding: &ImportedBinding) -> ExportFate {
        match self.target(importer, &binding.specifier) {
            ImportTarget::Files(files) => all_of(
                files
                    .iter()
                    .map(|file| self.of_file(file, &binding.selection)),
            ),
            ImportTarget::OutsideRepository => nothing_deleted(),
            ImportTarget::Unknown => ExportFate::Unknown,
        }
    }

    pub(super) fn of_file(&self, path: &RepoPath, selection: &Selection) -> ExportFate {
        let key = (path.clone(), selection.clone());
        if let Some(known) = self.fates.borrow().get(&key) {
            return known.clone();
        }
        self.fates
            .borrow_mut()
            .insert(key.clone(), ExportFate::Unknown);
        let fate = self.trace(path, selection);
        self.fates.borrow_mut().insert(key, fate.clone());
        fate
    }

    fn trace(&self, path: &RepoPath, selection: &Selection) -> ExportFate {
        let head_path = self.change.head_path(path);
        if !is_script_path(path) {
            return head_path.map_or_else(nothing_deleted, |_| ExportFate::Kept);
        }
        let Some(facts) = self.base(path) else {
            return ExportFate::Unknown;
        };
        if facts.hides_export_names() {
            return match head_path {
                Some(_) => ExportFate::Kept,
                None => self.of_whole_file(path, &facts),
            };
        }
        match selection {
            Selection::Named(name) => self.of_name(path, &facts, name),
            Selection::All => match self.export_names(path, &facts, &mut HashSet::new()) {
                Some(names) if !names.is_empty() => all_of(
                    names
                        .into_iter()
                        .map(|name| self.of_file(path, &Selection::Named(name))),
                ),
                _ => ExportFate::Unknown,
            },
        }
    }

    fn of_whole_file(&self, path: &RepoPath, facts: &ModuleFacts) -> ExportFate {
        let Some(arrivals) = self.arrivals() else {
            return ExportFate::Unknown;
        };
        let reappears = arrivals.introduces_file_like(path)
            || facts
                .whole
                .as_ref()
                .is_some_and(|whole| arrivals.introduces_whole_file_like(whole));
        if reappears {
            ExportFate::Kept
        } else {
            deleted(path, "default")
        }
    }

    fn of_name(&self, path: &RepoPath, facts: &ModuleFacts, name: &str) -> ExportFate {
        let source = facts.exports.get(name);
        let local = match source {
            Some(ExportSource::Local(local)) => local,
            _ => name,
        };
        let head = match self.change.head_path(path) {
            None => None,
            Some(head_path) => match self.head(&head_path) {
                Some(head) => Some(head),
                None => return ExportFate::Unknown,
            },
        };
        if head
            .as_ref()
            .is_some_and(|head| still_provides(facts, head, name, local))
        {
            return ExportFate::Kept;
        }
        match source {
            Some(ExportSource::Forwarded(binding)) => self.through(path, name, binding),
            Some(ExportSource::Local(_)) => match facts.imports.get(local) {
                Some(binding) => self.through(path, name, binding),
                None => self.of_declaration(path, facts, head.as_deref(), (name, local)),
            },
            None => self.through_stars(path, facts, name),
        }
    }

    fn through(&self, path: &RepoPath, name: &str, binding: &ImportedBinding) -> ExportFate {
        match self.target(path, &binding.specifier) {
            ImportTarget::OutsideRepository => deleted(path, name),
            _ => self.of_binding(path, binding),
        }
    }

    fn through_stars(&self, path: &RepoPath, facts: &ModuleFacts, name: &str) -> ExportFate {
        for specifier in &facts.star_specifiers {
            let ImportTarget::Files(files) = self.target(path, specifier) else {
                continue;
            };
            for file in files {
                let provides = self
                    .base(&file)
                    .and_then(|source| self.export_names(&file, &source, &mut HashSet::new()))
                    .is_some_and(|names| names.contains(name));
                if provides {
                    return self.of_file(&file, &Selection::Named(name.to_owned()));
                }
            }
        }
        ExportFate::Unknown
    }

    fn of_declaration(
        &self,
        path: &RepoPath,
        facts: &ModuleFacts,
        head: Option<&ModuleFacts>,
        (name, local): (&str, &str),
    ) -> ExportFate {
        let gains_exports = head.is_some_and(|head| {
            head.exports
                .keys()
                .any(|exported| !facts.exports.contains_key(exported))
        });
        if gains_exports {
            return ExportFate::Kept;
        }
        let (Some(declared), Some(arrivals)) = (facts.declared.get(local), self.arrivals()) else {
            return ExportFate::Unknown;
        };
        let renamed_default = name == "default" && arrivals.introduces_file_like(path);
        if renamed_default || arrivals.introduces_name(name) || arrivals.introduces_name(local) {
            return ExportFate::Kept;
        }
        let own = match &declared.alias {
            Some(alias) => self.of_alias(path, facts, head, alias),
            None => arrived_or_deleted(arrivals, declared),
        };
        own.and(self.of_test_helper(path, facts))
            .and(deleted(path, name))
    }

    fn of_alias(
        &self,
        path: &RepoPath,
        facts: &ModuleFacts,
        head: Option<&ModuleFacts>,
        alias: &Alias,
    ) -> ExportFate {
        let binding = match alias {
            Alias::Name(name) => facts.imports.get(name).cloned(),
            Alias::Member { object, property } => {
                facts.imports.get(object).map(|import| ImportedBinding {
                    specifier: import.specifier.clone(),
                    selection: match import.selection {
                        Selection::All => Selection::Named(property.clone()),
                        Selection::Named(_) => import.selection.clone(),
                    },
                })
            }
        };
        if let Some(binding) = binding {
            return self.of_binding(path, &binding);
        }
        let (Alias::Name(target) | Alias::Member { object: target, .. }) = alias;
        if head.is_some_and(|head| head.declared.contains_key(target)) {
            return ExportFate::Kept;
        }
        match (facts.declared.get(target), self.arrivals()) {
            (Some(declared), Some(arrivals)) if declared.alias.is_none() => {
                if arrivals.introduces_name(target) {
                    ExportFate::Kept
                } else {
                    arrived_or_deleted(arrivals, declared)
                }
            }
            _ => ExportFate::Unknown,
        }
    }

    fn of_test_helper(&self, path: &RepoPath, facts: &ModuleFacts) -> ExportFate {
        if !self.change.is_test_file(path) {
            return nothing_deleted();
        }
        if facts.loads_modules_at_runtime {
            return ExportFate::Unknown;
        }
        all_of(
            facts
                .imports
                .values()
                .map(|binding| self.of_binding(path, binding)),
        )
    }

    fn export_names(
        &self,
        path: &RepoPath,
        facts: &ModuleFacts,
        seen: &mut HashSet<RepoPath>,
    ) -> Option<BTreeSet<String>> {
        let mut names: BTreeSet<String> = facts.exports.keys().cloned().collect();
        if !seen.insert(path.clone()) {
            return Some(names);
        }
        for specifier in &facts.star_specifiers {
            let ImportTarget::Files(files) = self.target(path, specifier) else {
                return None;
            };
            for file in files {
                let source = self.base(&file)?;
                let mut forwarded = self.export_names(&file, &source, seen)?;
                forwarded.remove("default");
                names.extend(forwarded);
            }
        }
        Some(names)
    }

    fn arrivals(&self) -> Option<&Arrivals> {
        self.arrivals
            .get_or_init(|| Arrivals::collect(self.change))
            .as_ref()
    }

    fn base(&self, path: &RepoPath) -> SharedFacts {
        cached(&self.base_facts, path, || self.change.base_text(path))
    }

    fn head(&self, path: &RepoPath) -> SharedFacts {
        cached(&self.head_facts, path, || self.change.head_text(path))
    }
}

fn cached(
    cache: &RefCell<HashMap<RepoPath, SharedFacts>>,
    path: &RepoPath,
    text: impl FnOnce() -> Option<String>,
) -> SharedFacts {
    if let Some(known) = cache.borrow().get(path) {
        return known.clone();
    }
    let facts = text()
        .and_then(|text| ModuleFacts::read(path, &text))
        .map(Rc::new);
    cache.borrow_mut().insert(path.clone(), facts.clone());
    facts
}

fn arrived_or_deleted(arrivals: &Arrivals, declared: &Declared) -> ExportFate {
    if arrivals.introduces_unit_like(&declared.value) {
        ExportFate::Kept
    } else {
        nothing_deleted()
    }
}

fn still_provides(base: &ModuleFacts, head: &ModuleFacts, name: &str, local: &str) -> bool {
    head.exports.contains_key(name)
        || [name, local]
            .iter()
            .any(|kept| head.declared.contains_key(*kept) || head.imports.contains_key(*kept))
        || head
            .star_specifiers
            .iter()
            .any(|specifier| !base.star_specifiers.contains(specifier))
        || head.hides_export_names()
}
