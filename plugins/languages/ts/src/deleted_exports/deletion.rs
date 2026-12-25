use std::cell::{OnceCell, RefCell};
use std::collections::{BTreeMap, BTreeSet};
use std::rc::Rc;

use codeint_model::{DeletedExport, ImportTarget, RepoPath, SourceChange};

use super::Proof;
use super::arrivals::{Arrivals, count_code};
use super::reach::{Reach, Reference};
use super::script::{Exported, Imported, Script, Selected};

const PURE_GLOBALS: [&str; 28] = [
    "Array",
    "BigInt",
    "Boolean",
    "Date",
    "Error",
    "Infinity",
    "JSON",
    "Map",
    "Math",
    "NaN",
    "Number",
    "Object",
    "Promise",
    "RangeError",
    "RegExp",
    "Set",
    "String",
    "Symbol",
    "SyntaxError",
    "TypeError",
    "URIError",
    "Uint8Array",
    "WeakMap",
    "WeakSet",
    "isNaN",
    "parseFloat",
    "parseInt",
    "undefined",
];

#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub(super) enum Used {
    Export(RepoPath, String),
    Declaration(RepoPath, String),
}

type Next = Vec<Used>;

#[derive(Clone, Copy)]
enum Side {
    Base,
    Head,
}

pub(super) struct Deletions<'change> {
    change: &'change dyn SourceChange,
    arrivals: OnceCell<Proof<Arrivals>>,
    base: RefCell<BTreeMap<RepoPath, Option<Rc<Script>>>>,
    head: RefCell<BTreeMap<RepoPath, Option<Rc<Script>>>>,
    proven: RefCell<BTreeMap<Used, Proof<Next>>>,
}

impl<'change> Deletions<'change> {
    pub(super) fn new(change: &'change dyn SourceChange) -> Deletions<'change> {
        Deletions {
            change,
            arrivals: OnceCell::new(),
            base: RefCell::default(),
            head: RefCell::default(),
            proven: RefCell::default(),
        }
    }

    pub(super) fn prove_all(&self, uses: Vec<Used>) -> Proof<BTreeSet<DeletedExport>> {
        let mut pending = uses;
        let mut seen = BTreeSet::new();
        let mut deleted = BTreeSet::new();
        while let Some(used) = pending.pop() {
            if !seen.insert(used.clone()) {
                continue;
            }
            let next = self.prove(&used)?;
            if let (Used::Export(path, name), [Used::Declaration(..)]) = (&used, next.as_slice()) {
                deleted.insert(DeletedExport {
                    path: path.clone(),
                    name: name.clone(),
                });
            }
            pending.extend(next);
        }
        Ok(deleted)
    }

    fn prove(&self, used: &Used) -> Proof<Next> {
        if let Some(known) = self.proven.borrow().get(used) {
            return known.clone();
        }
        let proof = match used {
            Used::Export(path, name) => self.prove_export(path, name),
            Used::Declaration(path, name) => self.prove_declaration(path, name),
        };
        self.proven.borrow_mut().insert(used.clone(), proof.clone());
        proof
    }

    fn prove_export(&self, path: &RepoPath, name: &str) -> Proof<Next> {
        let base = self.base_module(path)?;
        self.only_lost_code(path, &base)?;
        if self.provides(Side::Head, path, name, &mut BTreeSet::new())? {
            return Err(format!("`{path}` still exports `{name}`"));
        }
        self.source_of(path, name, &base).map(|next| vec![next])
    }

    fn base_module(&self, path: &RepoPath) -> Proof<Rc<Script>> {
        let base = self
            .script(Side::Base, path)?
            .ok_or_else(|| missing(path))?;
        if base.runs_code {
            return Err(runs_code(path));
        }
        Ok(base)
    }

    fn source_of(&self, path: &RepoPath, name: &str, base: &Script) -> Proof<Used> {
        match base.exports.get(name) {
            Some(Exported::Local(local)) => match base.imports.get(local) {
                Some(imported) => self.follow(path, local, imported, None),
                None => Ok(Used::Declaration(path.clone(), local.clone())),
            },
            Some(Exported::From(imported)) => self.follow(path, name, imported, None),
            None => self.follow_star(path, name, base),
        }
    }

    fn only_lost_code(&self, path: &RepoPath, base: &Script) -> Proof<()> {
        let Some(head) = self.script(Side::Head, path)? else {
            return Ok(());
        };
        let mut remaining = base.words.iter();
        if head
            .words
            .iter()
            .all(|word| remaining.any(|other| other == word))
        {
            Ok(())
        } else {
            Err(format!("the change also adds code to `{path}`"))
        }
    }

    fn follow_star(&self, path: &RepoPath, name: &str, base: &Script) -> Proof<Used> {
        let mut providers = Vec::new();
        for specifier in &base.star_exports {
            let file = self.file_of(path, specifier)?;
            if self.provides(Side::Base, &file, name, &mut BTreeSet::new())? {
                providers.push(file);
            }
        }
        match <[RepoPath; 1]>::try_from(providers) {
            Ok([file]) => Ok(Used::Export(file, name.to_owned())),
            Err(_) => Err(format!("codeint cannot find where `{path}` gets `{name}`")),
        }
    }

    fn provides(
        &self,
        side: Side,
        path: &RepoPath,
        name: &str,
        seen: &mut BTreeSet<RepoPath>,
    ) -> Proof<bool> {
        if !seen.insert(path.clone()) {
            return Ok(false);
        }
        let Some(script) = self.script(side, path)? else {
            return Ok(false);
        };
        if script.exports.contains_key(name) {
            return Ok(true);
        }
        if script.runs_code {
            return Err(runs_code(path));
        }
        if name == "default" {
            return Ok(false);
        }
        for specifier in &script.star_exports {
            let file = self.file_of(path, specifier)?;
            if self.provides(side, &file, name, seen)? {
                return Ok(true);
            }
        }
        Ok(false)
    }

    fn prove_declaration(&self, path: &RepoPath, name: &str) -> Proof<Next> {
        let base = self.base_module(path)?;
        let declared = match base.declared.get(name).map(Vec::as_slice) {
            Some([declared]) => declared,
            _ => return Err(format!("`{path}` does not declare `{name}` exactly once")),
        };
        self.is_absent_from_head(path, name, &declared.code)?;
        self.is_absent_from_additions(name, &declared.code)?;
        self.uses_of(path, &base, &declared.reach, |name| {
            if base.declared.contains_key(name) {
                Ok(Some(Used::Declaration(path.clone(), name.to_owned())))
            } else {
                Err(not_deleted(name))
            }
        })
        .map_err(|reason| format!("`{path}#{name}` was deleted, but {reason}"))
    }

    fn is_absent_from_head(&self, path: &RepoPath, name: &str, code: &[u64]) -> Proof<()> {
        let Some(head) = self.script(Side::Head, path)? else {
            return Ok(());
        };
        if head.declared.contains_key(name) {
            return Err(format!("`{path}` still declares `{name}`"));
        }
        if count_code(&head.shape, code) > 0 {
            return Err(format!("`{path}` still has the same code as `{name}`"));
        }
        Ok(())
    }

    fn is_absent_from_additions(&self, name: &str, code: &[u64]) -> Proof<()> {
        let arrivals = self
            .arrivals
            .get_or_init(|| Arrivals::collect(self.change))
            .as_ref()
            .map_err(Clone::clone)?;
        if let Some(path) = arrivals.file_that_adds_name(name) {
            return Err(format!("the change adds another `{name}` in `{path}`"));
        }
        if let Some(path) = arrivals.file_that_adds_code(code) {
            return Err(format!("the change adds the code of `{name}` to `{path}`"));
        }
        Ok(())
    }

    pub(super) fn uses_of(
        &self,
        path: &RepoPath,
        script: &Script,
        reach: &Reach,
        own_name: impl Fn(&str) -> Proof<Option<Used>>,
    ) -> Proof<Next> {
        if let Some(reason) = reach.unproven {
            return Err(reason.to_owned());
        }
        let mut uses = Vec::new();
        for Reference { name, member } in &reach.references {
            let used = match script.imports.get(name) {
                Some(imported) if !self.is_test_primitive(path, imported) => {
                    Some(self.follow(path, name, imported, member.as_deref())?)
                }
                Some(_) => None,
                None if is_pure_global(script, name) => None,
                None => own_name(name)?,
            };
            uses.extend(used);
        }
        Ok(uses)
    }

    fn is_test_primitive(&self, path: &RepoPath, imported: &Imported) -> bool {
        matches!(&imported.selected, Selected::Name(name) if super::test_file::is_test_primitive(name))
            && super::test_file::RUNNERS.contains(&imported.specifier.as_str())
            && self.change.base_import(path, &imported.specifier) == ImportTarget::OutsideRepository
    }

    fn follow(
        &self,
        importer: &RepoPath,
        local: &str,
        imported: &Imported,
        member: Option<&str>,
    ) -> Proof<Used> {
        let specifier = &imported.specifier;
        if self.change.base_import(importer, specifier) == ImportTarget::OutsideRepository {
            return Err(format!("it uses `{local}` from `{specifier}`"));
        }
        let file = self.file_of(importer, specifier)?;
        let name = match (&imported.selected, member) {
            (Selected::Name(name), _) => name.as_str(),
            (Selected::Namespace, Some(member)) => member,
            (Selected::Namespace, None) => {
                return Err(format!("it uses every export of `{file}`"));
            }
        };
        Ok(Used::Export(file, name.to_owned()))
    }

    fn file_of(&self, importer: &RepoPath, specifier: &str) -> Proof<RepoPath> {
        match self.change.base_import(importer, specifier) {
            ImportTarget::Files(files) if files.len() == 1 => Ok(files[0].clone()),
            _ => Err(format!(
                "codeint cannot find the file that `{specifier}` loads in `{importer}`"
            )),
        }
    }

    pub(super) fn is_production(&self, used: &Used) -> bool {
        let (Used::Export(path, _) | Used::Declaration(path, _)) = used;
        !self.change.is_test_file(path)
    }

    fn script(&self, side: Side, path: &RepoPath) -> Proof<Option<Rc<Script>>> {
        let (scripts, text) = match side {
            Side::Base => (&self.base, self.change.base_text(path)),
            Side::Head => match self.change.head_path(path) {
                Some(head) if head != *path => {
                    return Err(format!("`{path}` was renamed to `{head}`"));
                }
                _ => (&self.head, self.change.head_text(path)),
            },
        };
        let Some(text) = text else {
            return Ok(None);
        };
        scripts
            .borrow_mut()
            .entry(path.clone())
            .or_insert_with(|| Script::read_module(path, &text).map(Rc::new))
            .clone()
            .map(Some)
            .ok_or_else(|| format!("codeint cannot read the exports of `{path}`"))
    }
}

fn is_pure_global(script: &Script, name: &str) -> bool {
    !script.declared.contains_key(name) && PURE_GLOBALS.contains(&name)
}

fn missing(path: &RepoPath) -> String {
    format!("codeint cannot read `{path}`")
}

fn runs_code(path: &RepoPath) -> String {
    format!("`{path}` runs code when it loads")
}

pub(super) fn not_deleted(name: &str) -> String {
    format!("it uses `{name}`, and codeint cannot prove that the change deleted it")
}
