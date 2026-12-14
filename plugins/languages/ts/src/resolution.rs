mod snapshot;
#[cfg(test)]
mod tests;

use std::collections::HashMap;

use codeint_model::is_valid_external_package_name;
use codeint_model::language::{ImportKind, ImportRequest, Manifest, Resolution};
use oxc_resolver::{ResolveError, ResolveOptions, ResolverGeneric, TsconfigDiscovery};

use crate::EXTENSIONS;
use crate::package_links::{self, PACKAGE_MANIFEST, links_for_members, name_from_text};
use crate::resolution::snapshot::Snapshot;
use crate::workspaces::{PNPM_WORKSPACE_MANIFEST, workspace_packages};

const TYPESCRIPT_SOURCES_OF_JAVASCRIPT_OUTPUT: [(&str, &[&str]); 4] = [
    (".js", &[".js", ".ts", ".tsx"]),
    (".jsx", &[".jsx", ".tsx"]),
    (".mjs", &[".mjs", ".mts"]),
    (".cjs", &[".cjs", ".cts"]),
];

fn resolve_options(kind: ImportKind, include_types: bool) -> ResolveOptions {
    let runtime: &[&str] = match kind {
        ImportKind::Import => &["bun", "import", "node", "default"],
        ImportKind::Require => &["bun", "require", "node", "default"],
        ImportKind::Unknown => &["bun", "import", "require", "node", "default"],
    };
    ResolveOptions {
        cwd: Some(snapshot::root()),
        tsconfig: Some(TsconfigDiscovery::Auto),
        condition_names: include_types
            .then_some("types")
            .into_iter()
            .chain(runtime.iter().copied())
            .map(str::to_owned)
            .collect(),
        extensions: EXTENSIONS
            .iter()
            .map(|extension| format!(".{extension}"))
            .collect(),
        extension_alias: TYPESCRIPT_SOURCES_OF_JAVASCRIPT_OUTPUT
            .iter()
            .map(|(output, sources)| {
                (
                    (*output).to_owned(),
                    sources.iter().map(ToString::to_string).collect(),
                )
            })
            .collect(),
        builtin_modules: true,
        node_path: false,
        ..ResolveOptions::default()
    }
}

pub(crate) fn manifest_paths<P: AsRef<str>>(repository_paths: &[P]) -> Vec<String> {
    repository_paths
        .iter()
        .map(AsRef::as_ref)
        .filter(|path| {
            *path == PNPM_WORKSPACE_MANIFEST
                || crate::catalogs_overrides::LOCKFILE_PATHS.contains(path)
                || is_manifest(file_name(path))
                || crate::tool_configs::is_tool_config_path(path)
        })
        .map(str::to_owned)
        .collect()
}

fn is_manifest(file_name: &str) -> bool {
    file_name == PACKAGE_MANIFEST
        || (file_name.starts_with("tsconfig") && file_name.ends_with(".json"))
}

fn file_name(path: &str) -> &str {
    path.rsplit_once('/').map_or(path, |(_, name)| name)
}

struct ResolutionConditions {
    runtime: ResolverGeneric<Snapshot>,
    types: ResolverGeneric<Snapshot>,
}

impl ResolutionConditions {
    fn new(resolver: &ResolverGeneric<Snapshot>, kind: ImportKind) -> Self {
        Self {
            runtime: resolver.clone_with_options(resolve_options(kind, false)),
            types: resolver.clone_with_options(resolve_options(kind, true)),
        }
    }
}

pub(crate) struct ProjectResolver {
    unknown: ResolutionConditions,
    import: ResolutionConditions,
    require: ResolutionConditions,
    package_folders: HashMap<String, String>,
    manifest_package_roots: Vec<String>,
}

impl ProjectResolver {
    pub(crate) fn new<P: AsRef<str>>(
        repository_paths: &[P],
        manifests: Vec<Manifest>,
    ) -> ProjectResolver {
        let mut manifest_package_roots: Vec<String> = manifests
            .iter()
            .filter_map(|manifest| {
                if manifest.path.split('/').any(|seg| seg == "node_modules") {
                    return None;
                }
                if manifest.path == PACKAGE_MANIFEST {
                    Some(String::new())
                } else {
                    manifest
                        .path
                        .strip_suffix(&format!("/{PACKAGE_MANIFEST}"))
                        .map(str::to_owned)
                }
            })
            .collect();
        manifest_package_roots
            .sort_by(|left, right| right.len().cmp(&left.len()).then_with(|| left.cmp(right)));
        manifest_package_roots.dedup();
        let members = workspace_packages(&manifests).unwrap_or_default();
        let links = links_for_members(
            manifests
                .iter()
                .map(|manifest| (manifest.path.as_str(), manifest.text.as_str())),
            &members,
            name_from_text,
        );
        let package_folders = links
            .iter()
            .map(|link| (link.name.clone(), link.folder.clone()))
            .collect();
        let file_system = Snapshot::new(repository_paths, manifests, links);
        let resolver = ResolverGeneric::new_with_file_system(
            file_system,
            resolve_options(ImportKind::Unknown, false),
        );
        ProjectResolver {
            import: ResolutionConditions::new(&resolver, ImportKind::Import),
            require: ResolutionConditions::new(&resolver, ImportKind::Require),
            unknown: ResolutionConditions {
                types: resolver.clone_with_options(resolve_options(ImportKind::Unknown, true)),
                runtime: resolver,
            },
            package_folders,
            manifest_package_roots,
        }
    }

    pub(crate) fn resolve(
        &self,
        request: &ImportRequest,
        active_profiles: &[String],
    ) -> Resolution {
        let specifier = request.specifier.as_str();
        if let Some(early) = precheck_specifier(&request.importer, specifier) {
            return early;
        }
        let importer = snapshot::absolute(&request.importer);
        let conditions = match request.kind {
            ImportKind::Unknown => &self.unknown,
            ImportKind::Import => &self.import,
            ImportKind::Require => &self.require,
        };
        let resolved = resolve_runtime(conditions, &importer, specifier);
        self.classify_resolution(
            &request.importer,
            &importer,
            specifier,
            resolved,
            active_profiles,
        )
    }

    fn classify_resolution(
        &self,
        importer_path: &str,
        importer: &std::path::Path,
        specifier: &str,
        resolved: Result<oxc_resolver::Resolution, ResolveError>,
        active_profiles: &[String],
    ) -> Resolution {
        match resolved {
            Ok(resolution) => snapshot::repository_path(resolution.path()).map_or_else(
                || {
                    Resolution::Unresolved(format!(
                        "{specifier:?} leads to {}, outside the repository",
                        resolution.path().display()
                    ))
                },
                |path| Resolution::Resolved(vec![path]),
            ),
            Err(error) => {
                self.classify_error(importer_path, importer, specifier, error, active_profiles)
            }
        }
    }

    fn classify_error(
        &self,
        importer_path: &str,
        importer: &std::path::Path,
        specifier: &str,
        error: ResolveError,
        active_profiles: &[String],
    ) -> Resolution {
        if matches!(error, ResolveError::Builtin { .. })
            || is_framework_virtual_module(specifier)
            || crate::frameworks::is_profile_virtual_module(active_profiles, specifier)
        {
            return Resolution::Builtin;
        }
        if (matches!(error, ResolveError::NotFound(_)) || specifier.starts_with('#'))
            && let Some(resolution) =
                self.resolve_not_found_fallback(importer_path, specifier, active_profiles)
        {
            return resolution;
        }
        if self.names_an_outside_module(importer, specifier) {
            return Resolution::External(package_name(specifier).to_owned());
        }
        match error {
            ResolveError::NotFound(_) => {
                Resolution::Unresolved(format!("no file of the repository matches {specifier:?}"))
            }
            other => Resolution::Unresolved(format!("{specifier:?}: {other}")),
        }
    }

    fn resolve_not_found_fallback(
        &self,
        importer_path: &str,
        specifier: &str,
        active_profiles: &[String],
    ) -> Option<Resolution> {
        if !is_relative(specifier)
            && !specifier.starts_with('#')
            && let Some(resolution) = self.resolve_workspace_fallback(specifier)
        {
            return Some(resolution);
        }
        if !active_profiles.is_empty() {
            return self.resolve_framework_fallback(importer_path, specifier, active_profiles);
        }
        None
    }

    fn importer_package_root(&self, importer_path: &str) -> &str {
        self.manifest_package_roots
            .iter()
            .find(|root| is_within_package(root, importer_path))
            .map_or("", String::as_str)
    }

    fn resolve_framework_fallback(
        &self,
        importer_path: &str,
        specifier: &str,
        active_profiles: &[String],
    ) -> Option<Resolution> {
        let candidates = crate::frameworks::fallback_import_candidates(active_profiles, specifier);
        if candidates.is_empty() {
            return None;
        }
        let pkg_root = self.importer_package_root(importer_path);
        self.resolve_first_candidate(pkg_root, &candidates)
    }

    fn resolve_workspace_fallback(&self, specifier: &str) -> Option<Resolution> {
        let pkg = package_name(specifier);
        let folder = self.package_folders.get(pkg)?;
        let subpath = package_subpath(specifier, pkg);
        if subpath.split('/').any(|segment| segment == "..") {
            return None;
        }
        let candidates = if subpath.is_empty() {
            vec!["./src/index".to_owned(), "./index".to_owned()]
        } else {
            vec![format!("./src/{subpath}"), format!("./{subpath}")]
        };
        Some(
            self.resolve_first_candidate(folder, &candidates)
                .unwrap_or(Resolution::Builtin),
        )
    }

    fn resolve_first_candidate(
        &self,
        package_root: &str,
        candidates: &[String],
    ) -> Option<Resolution> {
        let pkg_dir = snapshot::absolute(package_root);
        for candidate in candidates {
            if let Ok(resolution) = self.unknown.runtime.resolve(&pkg_dir, candidate)
                && let Some(repo_path) = snapshot::repository_path(resolution.path())
                && is_within_package(package_root, &repo_path)
                && !crate::is_declaration_file(&repo_path)
            {
                return Some(Resolution::Resolved(vec![repo_path]));
            }
        }
        None
    }

    fn names_an_outside_module(&self, importer: &std::path::Path, specifier: &str) -> bool {
        if is_relative(specifier) || specifier.starts_with('#') {
            return false;
        }
        let name = package_name(specifier);
        if !is_valid_external_package_name(name) || self.package_folders.contains_key(name) {
            return false;
        }
        if specifier.starts_with("npm:") || specifier.starts_with("jsr:") {
            return true;
        }
        let matches_path_alias = self
            .unknown
            .runtime
            .find_tsconfig(importer)
            .ok()
            .flatten()
            .and_then(|tsconfig| tsconfig.compiler_options.paths.clone())
            .is_some_and(|paths| paths.keys().any(|key| alias_matches(key, specifier)));
        !matches_path_alias
    }
}

fn resolve_runtime(
    conditions: &ResolutionConditions,
    importer: &std::path::Path,
    specifier: &str,
) -> Result<oxc_resolver::Resolution, ResolveError> {
    match resolve_ignoring_tsconfig_errors(&conditions.runtime, importer, specifier) {
        Ok(resolution) => Ok(resolution),
        Err(error) => {
            if !is_relative(specifier)
                && matches!(
                    error,
                    ResolveError::NotFound(_)
                        | ResolveError::PackagePathNotExported { .. }
                        | ResolveError::PackageImportNotDefined(..)
                )
                && let Ok(fallback) =
                    resolve_ignoring_tsconfig_errors(&conditions.types, importer, specifier)
                && !is_declaration_resolution(&fallback)
            {
                return Ok(fallback);
            }
            Err(error)
        }
    }
}

fn resolve_ignoring_tsconfig_errors(
    resolver: &ResolverGeneric<Snapshot>,
    importer: &std::path::Path,
    specifier: &str,
) -> Result<oxc_resolver::Resolution, ResolveError> {
    match resolver.resolve_file(importer, specifier) {
        Err(error) if is_project_configuration_error(&error) => importer
            .parent()
            .map_or(Err(error), |folder| resolver.resolve(folder, specifier)),
        result => result,
    }
}

fn is_declaration_resolution(resolution: &oxc_resolver::Resolution) -> bool {
    snapshot::repository_path(resolution.path())
        .is_some_and(|path| crate::is_declaration_file(&path))
}

fn precheck_specifier(importer: &str, specifier: &str) -> Option<Resolution> {
    if !is_valid_external_package_name(specifier) {
        return Some(Resolution::Unresolved(
            "import specifier is empty".to_owned(),
        ));
    }
    if specifier.starts_with('/') {
        return Some(Resolution::Unresolved(format!(
            "{specifier:?} is an absolute path, which depends on the machine"
        )));
    }
    if is_relative(specifier) && leaves_the_repository(importer, specifier) {
        return Some(Resolution::Unresolved(format!(
            "{specifier:?} leads outside the repository"
        )));
    }
    if is_runtime_builtin(specifier) {
        return Some(Resolution::Builtin);
    }
    None
}

fn is_project_configuration_error(error: &ResolveError) -> bool {
    matches!(
        error,
        ResolveError::TsconfigNotFound(_)
            | ResolveError::TsconfigSelfReference(_)
            | ResolveError::TsconfigCircularExtend(_)
            | ResolveError::TsconfigLoadFailed { .. }
    )
}

fn is_runtime_builtin(specifier: &str) -> bool {
    specifier == "bun"
        || ["bun:", "node:", "cloudflare:", "deno:"]
            .iter()
            .any(|prefix| {
                specifier
                    .strip_prefix(prefix)
                    .is_some_and(|rest| !rest.is_empty())
            })
}

fn is_framework_virtual_module(specifier: &str) -> bool {
    let clean = specifier
        .split_once(['?', '#'])
        .map_or(specifier, |(head, _)| head);
    matches!(clean, "$app" | "$service-worker")
        || ["virtual:", "$app/", "$env/"].iter().any(|prefix| {
            clean
                .strip_prefix(prefix)
                .is_some_and(|rest| !rest.is_empty())
        })
}

fn is_relative(specifier: &str) -> bool {
    matches!(specifier, "." | "..") || specifier.starts_with("./") || specifier.starts_with("../")
}

fn leaves_the_repository(importer: &str, specifier: &str) -> bool {
    let mut depth = importer.matches('/').count();
    for segment in specifier.split('/') {
        match segment {
            "" | "." => {}
            ".." if depth == 0 => return true,
            ".." => depth -= 1,
            _ => depth += 1,
        }
    }
    false
}

fn is_within_package(folder: &str, repo_path: &str) -> bool {
    folder.is_empty()
        || repo_path
            .strip_prefix(folder)
            .is_some_and(|rest| rest.starts_with('/'))
}

fn strip_registry_version(candidate: &str) -> &str {
    let search_start = if candidate.starts_with('@') {
        match candidate.find('/') {
            Some(slash) => slash + 1,
            None => return candidate,
        }
    } else {
        0
    };
    match candidate[search_start..].find('@') {
        Some(0) => "",
        Some(offset) => &candidate[..search_start + offset],
        None => candidate,
    }
}

fn package_name(specifier: &str) -> &str {
    let clean = specifier
        .split_once(['?', '#'])
        .map_or(specifier, |(head, _)| head);
    let (body, has_registry_prefix) = clean
        .strip_prefix("npm:")
        .or_else(|| clean.strip_prefix("jsr:"))
        .map_or((clean, false), |rest| (rest, true));
    if !is_valid_external_package_name(body) {
        return "";
    }
    let segments = if body.starts_with('@') { 2 } else { 1 };
    let end = body
        .match_indices('/')
        .nth(segments - 1)
        .map_or(body.len(), |(index, _)| index);
    let candidate = &body[..end];
    let resolved = if has_registry_prefix {
        let stripped = strip_registry_version(candidate);
        if package_links::is_package_name(stripped) {
            stripped
        } else {
            ""
        }
    } else {
        candidate
    };
    if !is_valid_external_package_name(resolved) || has_invalid_package_char(resolved) {
        ""
    } else {
        resolved
    }
}

fn has_invalid_package_char(name: &str) -> bool {
    name.chars().any(|ch| {
        ch.is_whitespace() || ch.is_control() || matches!(ch, '\u{200B}'..='\u{200D}' | '\u{FEFF}')
    })
}

fn package_subpath<'a>(specifier: &'a str, pkg: &str) -> &'a str {
    let clean = specifier
        .split_once(['?', '#'])
        .map_or(specifier, |(head, _)| head);
    let body = clean
        .strip_prefix("npm:")
        .or_else(|| clean.strip_prefix("jsr:"))
        .unwrap_or(clean);
    let Some(after_pkg) = body.strip_prefix(pkg) else {
        return "";
    };
    let after_version = if after_pkg.starts_with('@') {
        after_pkg.find('/').map_or("", |slash| &after_pkg[slash..])
    } else {
        after_pkg
    };
    after_version.strip_prefix('/').unwrap_or("")
}

fn alias_matches(key: &str, specifier: &str) -> bool {
    match key.split_once('*') {
        Some((prefix, suffix)) => {
            specifier.len() >= prefix.len() + suffix.len()
                && specifier.starts_with(prefix)
                && specifier.ends_with(suffix)
        }
        None => key == specifier,
    }
}
