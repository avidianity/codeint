use std::collections::{BTreeMap, HashSet, VecDeque};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Mutex, OnceLock};

use codeint_config::PluginLimits;
use codeint_model::{
    DeclaredDep, DepKind, DependencyManifestOwner, FileDiagnostic, FileHazards, FileModel,
    FileScopeArtifact, FrameworkProfileResult, FrameworkProfileSelection, LanguagePluginError,
    LowerError, Manifest, ManifestAnalysis, PackageDependency, PackageFrameworkProfiles,
    ReferenceRange, ReferenceRanges, RepoPath, ScopeAnalysis, ScopeSummary, SourceSet,
    SummaryField, Token, TokenKind, language, validate_entry_points, validate_file_diagnostics,
    validate_flagged_lines, validate_framework_profile_result, validate_manifest_analysis,
    validate_scope_analysis,
};
use wasmtime::component::{
    Component, ComponentNamedList, InstancePre, Lift, Linker, Lower, TypedFunc,
};
use wasmtime::{Cache, CacheConfig, Config, Engine, Store};

use crate::PluginHostError;
use crate::compatibility::{PluginInterface, Versioned};
use crate::limits::{
    EpochTicker, LiftedBudget, LiftedSize, LimitTrap, PluginStoreState, arm_call_deadline,
    classify_trap, enforce_lifted_budget, new_limited_store, slice_budget,
};

#[cfg(test)]
mod tests;

const MAX_CACHED_COMPONENTS: usize = 64;

static ENGINES: OnceLock<Mutex<BTreeMap<Option<PathBuf>, EngineSlot>>> = OnceLock::new();

struct EngineSlot {
    engine: Result<Engine, String>,
    components: ComponentCache,
}

struct ComponentCache {
    order: VecDeque<[u8; 32]>,
    entries: BTreeMap<[u8; 32], Component>,
}

impl ComponentCache {
    fn new() -> ComponentCache {
        ComponentCache {
            order: VecDeque::new(),
            entries: BTreeMap::new(),
        }
    }

    fn get(&self, digest: &[u8; 32]) -> Option<Component> {
        self.entries.get(digest).cloned()
    }

    fn insert(&mut self, digest: [u8; 32], component: Component, capacity: usize) {
        if capacity == 0 || self.entries.contains_key(&digest) {
            return;
        }
        while self.order.len() >= capacity {
            if let Some(oldest) = self.order.pop_front() {
                self.entries.remove(&oldest);
            }
        }
        self.order.push_back(digest);
        self.entries.insert(digest, component);
    }
}

fn new_engine(compiled_plugin_cache: Option<&Path>) -> Result<Engine, String> {
    let mut config = Config::new();
    config.wasm_component_model(true);
    config.epoch_interruption(true);
    if let Some(folder) = compiled_plugin_cache {
        let mut cache_config = CacheConfig::new();
        cache_config.with_directory(folder);
        if let Ok(cache) = Cache::new(cache_config) {
            config.cache(Some(cache));
        }
    }
    Engine::new(&config).map_err(|error| error.to_string())
}

fn engines() -> std::sync::MutexGuard<'static, BTreeMap<Option<PathBuf>, EngineSlot>> {
    ENGINES
        .get_or_init(|| Mutex::new(BTreeMap::new()))
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner)
}

fn with_engine_slot<T>(
    compiled_plugin_cache: Option<&Path>,
    read: impl FnOnce(&EngineSlot) -> T,
) -> T {
    let mut engines = engines();
    let slot = engines
        .entry(compiled_plugin_cache.map(Path::to_path_buf))
        .or_insert_with(|| EngineSlot {
            engine: new_engine(compiled_plugin_cache),
            components: ComponentCache::new(),
        });
    read(slot)
}

fn shared_engine(compiled_plugin_cache: Option<&Path>) -> Result<Engine, String> {
    with_engine_slot(compiled_plugin_cache, |slot| slot.engine.clone())
}

fn cached_component(compiled_plugin_cache: Option<&Path>, digest: &[u8; 32]) -> Option<Component> {
    with_engine_slot(compiled_plugin_cache, |slot| slot.components.get(digest))
}

fn remember_component(
    compiled_plugin_cache: Option<&Path>,
    digest: [u8; 32],
    component: &Component,
) {
    if let Some(slot) = engines().get_mut(&compiled_plugin_cache.map(Path::to_path_buf)) {
        slot.components
            .insert(digest, component.clone(), MAX_CACHED_COMPONENTS);
    }
}

mod bindings {
    wasmtime::component::bindgen!({
        world: "language-plugin",
        path: "wit",
    });
}

use bindings::exports::codeint::plugin::language as guest;

mod v0_6_0_bindings {
    wasmtime::component::bindgen!({
        world: "language-plugin",
        path: "wit-legacy-v0-6-0",
    });
}

mod v0_5_0_bindings {
    wasmtime::component::bindgen!({
        world: "language-plugin",
        path: "wit-legacy",
    });
}

use v0_5_0_bindings::exports::codeint::plugin::language as v0_5_0_guest;

versioned_component!(
    LanguagePre,
    LanguageBindings,
    LanguagePluginPre,
    LanguagePlugin
);

pub(crate) fn call_wire<P, R, WireP, WireR>(
    func: &TypedFunc<WireP, WireR>,
    store: &mut Store<PluginStoreState>,
    params: P,
) -> wasmtime::Result<R>
where
    P: ComponentNamedList + Lower,
    R: Lift,
    WireP: ComponentNamedList + Lower,
    WireR: ComponentNamedList + Lift,
{
    let result: (R,) = func.func().typed(&*store)?.call(store, params)?;
    Ok(result.0)
}

macro_rules! language_call {
    ($bindings:expr, $store:expr, $func:ident $(, $arg:expr)* $(,)?) => {
        match $bindings {
            LanguageBindings::Current(bindings) => {
                bindings.codeint_plugin_language().$func().call($store, ($($arg,)*)).map(|(value,)| value)
            }
            LanguageBindings::V0_6_0(bindings) => {
                call_wire(&bindings.codeint_plugin_language().$func(), $store, ($($arg,)*))
            }
            LanguageBindings::V0_5_0(bindings) => {
                call_wire(&bindings.codeint_plugin_language().$func(), $store, ($($arg,)*))
            }
        }
    };
}

pub(crate) struct ContractSpec {
    pub(crate) interface_prefix: &'static str,
    pub(crate) expected_interface: &'static str,
    pub(crate) legacy_interfaces: [(&'static str, PluginInterface); 2],
}

const LANGUAGE_CONTRACT: ContractSpec = ContractSpec {
    interface_prefix: "codeint:plugin/language@",
    expected_interface: "codeint:plugin/language@0.7.0",
    legacy_interfaces: [
        ("codeint:plugin/language@0.6.0", PluginInterface::V0_6_0),
        ("codeint:plugin/language@0.5.0", PluginInterface::V0_5_0),
    ],
};

pub(crate) fn check_contract_version(
    name: &str,
    path: &Path,
    engine: &Engine,
    component: &Component,
    spec: ContractSpec,
) -> Result<PluginInterface, PluginHostError> {
    let component_type = component.component_type();
    let exports: Vec<&str> = component_type
        .exports(engine)
        .map(|(export_name, _)| export_name)
        .collect();
    select_interface(&exports, &spec).map_err(|found| {
        PluginHostError::IncompatibleContractVersion {
            name: name.to_owned(),
            path: path.to_path_buf(),
            expected: spec.expected_interface,
            found,
        }
    })
}

pub(crate) fn select_interface(
    exports: &[&str],
    spec: &ContractSpec,
) -> Result<PluginInterface, String> {
    if exports.contains(&spec.expected_interface) {
        return Ok(PluginInterface::Current);
    }
    if let Some((_, interface)) = spec
        .legacy_interfaces
        .iter()
        .find(|(legacy_name, _)| exports.contains(legacy_name))
    {
        return Ok(*interface);
    }
    match exports
        .iter()
        .find(|export_name| export_name.starts_with(spec.interface_prefix))
    {
        Some(found) => Err((*found).to_owned()),
        None => Ok(PluginInterface::Current),
    }
}

pub(crate) struct SandboxedComponent<Pre> {
    limits: PluginLimits,
    engine: Engine,
    _ticker: EpochTicker,
    pre: Pre,
    peak_memory_bytes: AtomicUsize,
}

impl<Pre> SandboxedComponent<Pre> {
    pub(crate) fn from_init<Bindings>(
        component: InstantiatedComponent<Pre, Bindings>,
        limits: PluginLimits,
    ) -> SandboxedComponent<Pre> {
        let peak_memory_bytes = AtomicUsize::new(component.store.data().peak_memory_bytes());
        SandboxedComponent {
            limits,
            engine: component.engine,
            _ticker: component.ticker,
            pre: component.pre,
            peak_memory_bytes,
        }
    }

    pub(crate) fn limits(&self) -> PluginLimits {
        self.limits
    }

    pub(crate) fn peak_memory_bytes(&self) -> usize {
        self.peak_memory_bytes.load(Ordering::Relaxed)
    }

    fn record_peak_memory(&self, store: &Store<PluginStoreState>) {
        self.peak_memory_bytes
            .fetch_max(store.data().peak_memory_bytes(), Ordering::Relaxed);
    }

    pub(crate) fn call_fresh<Bindings, T, E>(
        &self,
        instantiate: impl FnOnce(
            &Pre,
            &mut Store<PluginStoreState>,
        ) -> Result<Bindings, wasmtime::Error>,
        invoke: impl FnOnce(&Bindings, &mut Store<PluginStoreState>) -> Result<T, wasmtime::Error>,
        map_instantiate_error: impl FnOnce(&Store<PluginStoreState>, wasmtime::Error) -> E,
        map_call_error: impl FnOnce(&Store<PluginStoreState>, wasmtime::Error) -> E,
    ) -> Result<T, E> {
        let mut store = new_limited_store(&self.engine, self.limits);
        let bindings = match instantiate(&self.pre, &mut store) {
            Ok(bindings) => bindings,
            Err(error) => {
                self.record_peak_memory(&store);
                return Err(map_instantiate_error(&store, error));
            }
        };
        arm_call_deadline(&mut store, self.limits);
        let result = invoke(&bindings, &mut store);
        self.record_peak_memory(&store);
        result.map_err(|error| map_call_error(&store, error))
    }
}

pub struct WasmLanguagePlugin {
    name: String,
    extensions: Vec<String>,
    known_dialects: Vec<String>,
    flagged_line_rules: Vec<String>,
    flagged_line_rules_set: HashSet<String>,
    known_framework_profiles: Vec<String>,
    has_hazard_rules: bool,
    hazard_rules: Vec<String>,
    hazard_rules_set: HashSet<String>,
    has_imports: bool,
    has_scope_analysis: bool,
    component: SandboxedComponent<LanguagePre>,
}

fn compile_component(
    verified: &VerifiedBytes<'_>,
    compiled_plugin_cache: Option<&Path>,
) -> Result<(Engine, Component), PluginHostError> {
    let compile_error = |reason: String| PluginHostError::Compile {
        name: verified.name.to_owned(),
        path: verified.path.to_path_buf(),
        reason,
    };
    let digest = crate::sha256::sha256(verified.bytes);
    let engine = shared_engine(compiled_plugin_cache).map_err(compile_error)?;
    if let Some(component) = cached_component(compiled_plugin_cache, &digest) {
        return Ok((engine, component));
    }
    let component = Component::from_binary(&engine, verified.bytes)
        .map_err(|error| compile_error(error.to_string()))?;
    remember_component(compiled_plugin_cache, digest, &component);
    Ok((engine, component))
}

pub(crate) struct VerifiedBytes<'a> {
    pub(crate) name: &'a str,
    pub(crate) path: &'a Path,
    pub(crate) bytes: &'a [u8],
}

pub(crate) fn prepare_sandboxed_component<Pre>(
    verified: &VerifiedBytes<'_>,
    compiled_plugin_cache: Option<&Path>,
    spec: ContractSpec,
    bind: impl FnOnce(InstancePre<PluginStoreState>, PluginInterface) -> Result<Pre, wasmtime::Error>,
) -> Result<(Engine, Pre), PluginHostError> {
    let (name, path) = (verified.name, verified.path);
    let (engine, component) = compile_component(verified, compiled_plugin_cache)?;
    let interface = check_contract_version(name, path, &engine, &component, spec)?;
    let linker: Linker<PluginStoreState> = Linker::new(&engine);
    let instance_pre =
        linker
            .instantiate_pre(&component)
            .map_err(|error| PluginHostError::Instantiate {
                name: name.to_owned(),
                path: path.to_path_buf(),
                reason: error.to_string(),
            })?;
    let pre = bind(instance_pre, interface).map_err(|error| PluginHostError::Instantiate {
        name: name.to_owned(),
        path: path.to_path_buf(),
        reason: error.to_string(),
    })?;
    Ok((engine, pre))
}

pub(crate) fn verify_language_component(
    verified: &VerifiedBytes<'_>,
    compiled_plugin_cache: Option<&Path>,
) -> Result<(), PluginHostError> {
    prepare_sandboxed_component(
        verified,
        compiled_plugin_cache,
        LANGUAGE_CONTRACT,
        bind_versioned_component,
    )?;
    Ok(())
}

pub(crate) struct InstantiatedComponent<Pre, Bindings> {
    pub(crate) engine: Engine,
    pub(crate) ticker: EpochTicker,
    pub(crate) pre: Pre,
    pub(crate) store: Store<PluginStoreState>,
    pub(crate) bindings: Bindings,
}

pub(crate) struct VerifiedComponent<'a> {
    pub(crate) name: &'a str,
    pub(crate) path: &'a Path,
    pub(crate) bytes: &'a [u8],
    pub(crate) limits: PluginLimits,
    pub(crate) compiled_plugin_cache: Option<&'a Path>,
}

pub(crate) fn instantiate_sandboxed_component<Pre, Bindings>(
    verified: VerifiedComponent<'_>,
    spec: ContractSpec,
    bind: impl FnOnce(InstancePre<PluginStoreState>, PluginInterface) -> Result<Pre, wasmtime::Error>,
    instantiate: impl FnOnce(&Pre, &mut Store<PluginStoreState>) -> Result<Bindings, wasmtime::Error>,
) -> Result<InstantiatedComponent<Pre, Bindings>, PluginHostError> {
    let (engine, pre) = prepare_sandboxed_component(
        &VerifiedBytes {
            name: verified.name,
            path: verified.path,
            bytes: verified.bytes,
        },
        verified.compiled_plugin_cache,
        spec,
        bind,
    )?;
    let ticker = EpochTicker::acquire(&engine);
    let mut store = new_limited_store(&engine, verified.limits);
    let bindings = instantiate(&pre, &mut store).map_err(|error| {
        map_host_trap(
            verified.name,
            verified.path,
            None,
            verified.limits,
            &store,
            error,
        )
    })?;
    Ok(InstantiatedComponent {
        engine,
        ticker,
        pre,
        store,
        bindings,
    })
}

pub(crate) struct InitSession<'a, Pre, Bindings> {
    component: &'a mut InstantiatedComponent<Pre, Bindings>,
    name: &'a str,
    path: &'a Path,
    limits: PluginLimits,
}

impl<Pre, Bindings> InstantiatedComponent<Pre, Bindings> {
    pub(crate) fn init_session<'a>(
        &'a mut self,
        name: &'a str,
        path: &'a Path,
        limits: PluginLimits,
    ) -> InitSession<'a, Pre, Bindings> {
        InitSession {
            component: self,
            name,
            path,
            limits,
        }
    }
}

impl<Pre, Bindings> InitSession<'_, Pre, Bindings> {
    pub(crate) fn call<T>(
        &mut self,
        call: &'static str,
        invoke: impl FnOnce(&Bindings, &mut Store<PluginStoreState>) -> Result<T, wasmtime::Error>,
    ) -> Result<T, PluginHostError> {
        arm_call_deadline(&mut self.component.store, self.limits);
        invoke(&self.component.bindings, &mut self.component.store).map_err(|error| {
            map_host_trap(
                self.name,
                self.path,
                Some(call),
                self.limits,
                &self.component.store,
                error,
            )
        })
    }

    pub(crate) fn call_lifted<T: LiftedSize>(
        &mut self,
        call: &'static str,
        invoke: impl FnOnce(&Bindings, &mut Store<PluginStoreState>) -> Result<T, wasmtime::Error>,
    ) -> Result<T, PluginHostError> {
        let value = self.call(call, invoke)?;
        enforce_lifted_budget(self.name, self.limits, value.lifted_budget())?;
        Ok(value)
    }
}

impl WasmLanguagePlugin {
    pub(crate) fn from_verified_bytes(
        name: String,
        path: &Path,
        bytes: &[u8],
        limits: PluginLimits,
        compiled_plugin_cache: Option<&Path>,
    ) -> Result<WasmLanguagePlugin, PluginHostError> {
        let mut component = instantiate_sandboxed_component(
            VerifiedComponent {
                name: &name,
                path,
                bytes,
                limits,
                compiled_plugin_cache,
            },
            LANGUAGE_CONTRACT,
            bind_versioned_component,
            instantiate_versioned_component,
        )?;
        let mut init = component.init_session(&name, path, limits);
        macro_rules! metadata {
            ($method:ident, $name:literal, $func:ident) => {
                init.$method($name, |bindings, store| {
                    language_call!(bindings, store, $func)
                })
            };
        }
        let extensions = metadata!(call_lifted, "extensions", func_extensions)?;
        let known_dialects = metadata!(call_lifted, "known-dialects", func_known_dialects)?;
        let flagged_line_rules =
            metadata!(call_lifted, "flagged-line-rules", func_flagged_line_rules)?;
        let known_framework_profiles = metadata!(
            call_lifted,
            "known-framework-profiles",
            func_known_framework_profiles
        )?;
        let has_hazard_rules = metadata!(call, "has-hazard-rules", func_has_hazard_rules)?;
        let hazard_rules = metadata!(call_lifted, "hazard-rules", func_hazard_rules)?;
        let has_imports = metadata!(call, "has-imports", func_has_imports)?;
        let has_scope_analysis = metadata!(call, "has-scope-analysis", func_has_scope_analysis)?;
        let flagged_line_rules_set: HashSet<String> = flagged_line_rules.iter().cloned().collect();
        let hazard_rules_set: HashSet<String> = hazard_rules.iter().cloned().collect();
        Ok(WasmLanguagePlugin {
            name,
            extensions,
            known_dialects,
            flagged_line_rules,
            flagged_line_rules_set,
            known_framework_profiles,
            has_hazard_rules,
            hazard_rules,
            hazard_rules_set,
            has_imports,
            has_scope_analysis,
            component: SandboxedComponent::from_init(component, limits),
        })
    }

    pub fn peak_memory_bytes(&self) -> usize {
        self.component.peak_memory_bytes()
    }

    fn call_checked<T: LiftedSize>(
        &self,
        call: &'static str,
        operation: impl FnOnce(
            &LanguageBindings,
            &mut Store<PluginStoreState>,
        ) -> Result<T, wasmtime::Error>,
    ) -> Result<T, PluginHostError> {
        let limits = self.component.limits();
        let value = self.component.call_fresh(
            instantiate_versioned_component,
            operation,
            |store, error| map_call_trap(&self.name, "instantiate", limits, store, error),
            |store, error| map_call_trap(&self.name, call, limits, store, error),
        )?;
        enforce_lifted_budget(&self.name, limits, value.lifted_budget())?;
        Ok(value)
    }

    pub(crate) fn extensions_impl(&self) -> Vec<String> {
        self.extensions.clone()
    }

    pub(crate) fn known_dialects_impl(&self) -> Vec<String> {
        self.known_dialects.clone()
    }

    pub(crate) fn flagged_line_rules_impl(&self) -> Vec<String> {
        self.flagged_line_rules.clone()
    }

    pub(crate) fn known_framework_profiles_impl(&self) -> Vec<String> {
        self.known_framework_profiles.clone()
    }

    pub(crate) fn has_hazard_rules_impl(&self) -> bool {
        self.has_hazard_rules
    }

    pub(crate) fn hazard_rules_impl(&self) -> Vec<String> {
        self.hazard_rules.clone()
    }

    pub(crate) fn has_imports_impl(&self) -> bool {
        self.has_imports
    }

    pub(crate) fn has_scope_analysis_impl(&self) -> bool {
        self.has_scope_analysis
    }

    fn call_lower_wire(
        &self,
        path: &RepoPath,
        text: &str,
        dialect: Option<&str>,
    ) -> Result<Result<guest::FileModel, guest::LowerError>, LowerError> {
        self.call_checked("lower", |api, store| match api {
            LanguageBindings::Current(bindings) => {
                bindings
                    .codeint_plugin_language()
                    .call_lower(store, path.as_str(), text, dialect)
            }
            LanguageBindings::V0_6_0(bindings) => {
                let lowered: Result<V060FileModel, guest::LowerError> = call_wire(
                    &bindings.codeint_plugin_language().func_lower(),
                    store,
                    (path.as_str(), text, dialect),
                )?;
                Ok(lowered.map(Into::into))
            }
            LanguageBindings::V0_5_0(bindings) => {
                let lowered: Result<V050FileModel, guest::LowerError> = call_wire(
                    &bindings.codeint_plugin_language().func_lower(),
                    store,
                    (path.as_str(), text, dialect),
                )?;
                Ok(lowered.map(Into::into))
            }
        })
        .map_err(lower_error_from_host)
    }

    fn validate_lowered_model(
        &self,
        path: &RepoPath,
        line_count: usize,
        model: &FileModel,
    ) -> Result<(), LowerError> {
        validate_flagged_lines(
            &self.name,
            path,
            line_count,
            &model.flagged_lines,
            &self.flagged_line_rules_set,
        )
        .map_err(LowerError::Contract)?;
        validate_file_diagnostics(&self.name, path, line_count, &model.diagnostics)
            .map_err(LowerError::Contract)?;
        validate_lowered_tokens(&self.name, path, line_count, &model.tokens)
            .map_err(LowerError::Contract)?;
        validate_lowered_functions(&self.name, path, line_count, &model.functions)
            .map_err(LowerError::Contract)
    }

    pub(crate) fn lower_impl(
        &self,
        path: &RepoPath,
        text: &str,
        dialect: Option<&str>,
    ) -> Result<FileModel, LowerError> {
        let lowered = self.call_lower_wire(path, text, dialect)?;
        let model = lowered
            .map(convert_file_model)
            .map_err(convert_lower_error)?;
        self.validate_lowered_model(path, text.lines().count(), &model)?;
        Ok(model)
    }

    pub(crate) fn manifest_paths_impl(
        &self,
        repository_paths: &[RepoPath],
    ) -> Result<Vec<String>, LanguagePluginError> {
        self.manifest_paths_checked(repository_paths)
            .map_err(map_language_plugin_error)
    }

    pub fn manifest_paths_checked(
        &self,
        repository_paths: &[RepoPath],
    ) -> Result<Vec<String>, PluginHostError> {
        let paths = owned_paths(repository_paths);
        self.call_checked("manifest-paths", |api, store| {
            language_call!(api, store, func_manifest_paths, paths.as_slice())
        })
    }

    pub(crate) fn analyze_manifests_impl(
        &self,
        manifests: Vec<Manifest>,
    ) -> Result<ManifestAnalysis, LanguagePluginError> {
        let analysis = self
            .analyze_manifests_checked(&manifests)
            .map_err(map_language_plugin_error)?;
        validate_manifest_analysis(&manifests, analysis)
    }

    pub fn analyze_manifests_checked(
        &self,
        manifests: &[Manifest],
    ) -> Result<ManifestAnalysis, PluginHostError> {
        let host_manifests = to_guest_manifests(manifests);
        let analysis = self.call_checked("analyze-manifests", |api, store| {
            language_call!(
                api,
                store,
                func_analyze_manifests,
                host_manifests.as_slice()
            )
        })?;
        Ok(convert_manifest_analysis(analysis))
    }

    pub(crate) fn resolve_imports_impl(
        &self,
        repository_paths: &[RepoPath],
        manifests: Vec<Manifest>,
        requests: Vec<language::ImportRequest>,
        package_profiles: &[PackageFrameworkProfiles],
    ) -> Result<Vec<language::Resolution>, LanguagePluginError> {
        let paths = owned_paths(repository_paths);
        let host_manifests = to_guest_manifests(&manifests);
        let host_requests: Vec<guest::ImportRequest> = requests
            .into_iter()
            .map(|request| guest::ImportRequest {
                importer: request.importer,
                specifier: request.specifier,
                kind: to_guest_import_kind(request.kind),
            })
            .collect();
        let host_profiles: Vec<guest::PackageFrameworkProfiles> = package_profiles
            .iter()
            .map(|entry| guest::PackageFrameworkProfiles {
                package_root: entry.package_root.clone(),
                active_profiles: entry.active_profiles.clone(),
            })
            .collect();
        let resolutions = self
            .call_checked("resolve-imports", |api, store| match api {
                LanguageBindings::Current(bindings) => {
                    bindings.codeint_plugin_language().call_resolve_imports(
                        store,
                        paths.as_slice(),
                        host_manifests.as_slice(),
                        &host_requests,
                        &host_profiles,
                    )
                }
                LanguageBindings::V0_6_0(bindings) => call_wire(
                    &bindings.codeint_plugin_language().func_resolve_imports(),
                    store,
                    (
                        paths.as_slice(),
                        host_manifests.as_slice(),
                        host_requests.as_slice(),
                        host_profiles.as_slice(),
                    ),
                ),
                LanguageBindings::V0_5_0(bindings) => {
                    let requests: Vec<v0_5_0_guest::ImportRequest> = host_requests
                        .iter()
                        .map(|request| v0_5_0_guest::ImportRequest {
                            importer: request.importer.clone(),
                            specifier: request.specifier.clone(),
                        })
                        .collect();
                    call_wire(
                        &bindings.codeint_plugin_language().func_resolve_imports(),
                        store,
                        (
                            paths.as_slice(),
                            host_manifests.as_slice(),
                            requests.as_slice(),
                            host_profiles.as_slice(),
                        ),
                    )
                }
            })
            .map_err(map_language_plugin_error)?;
        Ok(resolutions.into_iter().map(convert_resolution).collect())
    }

    pub(crate) fn entry_points_impl(
        &self,
        repository_paths: &[RepoPath],
        manifests: Vec<Manifest>,
    ) -> Result<Vec<RepoPath>, LanguagePluginError> {
        let paths = owned_paths(repository_paths);
        let host_manifests = to_guest_manifests(&manifests);
        let entries = self
            .call_checked("entry-points", |api, store| {
                language_call!(
                    api,
                    store,
                    func_entry_points,
                    paths.as_slice(),
                    host_manifests.as_slice()
                )
            })
            .map_err(map_language_plugin_error)?;
        validate_entry_points(repository_paths, entries)
    }

    pub(crate) fn reference_ranges_impl(&self) -> Result<ReferenceRanges, LanguagePluginError> {
        let ranges = self
            .call_checked("reference-ranges", |api, store| {
                language_call!(api, store, func_reference_ranges)
            })
            .map_err(map_language_plugin_error)?
            .into_iter()
            .map(convert_reference_range)
            .collect();
        ReferenceRanges::new(ranges).map_err(LanguagePluginError::InvalidReferenceRange)
    }

    pub(crate) fn resolve_framework_profiles_impl(
        &self,
        package_root: &str,
        files: &[RepoPath],
        manifests: Vec<Manifest>,
        selection: FrameworkProfileSelection,
    ) -> Result<FrameworkProfileResult, LanguagePluginError> {
        let file_paths = owned_paths(files);
        let host_manifests = to_guest_manifests(&manifests);
        let guest_selection = to_guest_framework_profile_selection(selection);
        let resolved = self
            .call_checked("resolve-framework-profiles", |api, store| {
                language_call!(
                    api,
                    store,
                    func_resolve_framework_profiles,
                    package_root,
                    file_paths.as_slice(),
                    host_manifests.as_slice(),
                    &guest_selection,
                )
            })
            .map_err(map_language_plugin_error)?
            .map_err(|message| LanguagePluginError::FrameworkProfile { message })?;
        validate_framework_profile_result(
            &self.known_framework_profiles,
            files,
            convert_framework_profile_result(resolved),
        )
    }

    pub(crate) fn analyze_scope_impl(
        &self,
        package_root: &str,
        dialect: Option<&str>,
        artifacts: Vec<FileScopeArtifact>,
    ) -> Result<ScopeAnalysis, LanguagePluginError> {
        let analysis = self
            .analyze_scope_checked(package_root, dialect, &artifacts)
            .map_err(map_language_plugin_error)?;
        let artifact_paths: Vec<&str> = artifacts.iter().map(|item| item.path.as_str()).collect();
        validate_scope_analysis(
            &self.name,
            &artifact_paths,
            &self.hazard_rules_set,
            None,
            analysis,
        )
    }

    pub fn analyze_scope_checked(
        &self,
        package_root: &str,
        dialect: Option<&str>,
        artifacts: &[FileScopeArtifact],
    ) -> Result<ScopeAnalysis, PluginHostError> {
        let guest_artifacts: Vec<guest::FileScopeArtifact> = artifacts
            .iter()
            .map(|item| guest::FileScopeArtifact {
                path: item.path.clone(),
                source_set: to_guest_source_set(item.source_set),
                artifact: item.artifact.clone(),
            })
            .collect();
        let analysis = self.call_checked("analyze-scope", |api, store| {
            language_call!(
                api,
                store,
                func_analyze_scope,
                package_root,
                dialect,
                guest_artifacts.as_slice()
            )
        })?;
        Ok(convert_scope_analysis(analysis))
    }
}

impl LiftedSize for guest::ManifestAnalysis {
    fn lifted_budget(&self) -> LiftedBudget {
        let invalid = slice_budget(&self.invalid_manifests, |error| {
            error.path.len().saturating_add(error.message.len())
        });
        let owners = slice_budget(&self.dependency_manifests, |owner| {
            owner.package_root.len().saturating_add(owner.path.len())
        });
        let used = slice_budget(&self.manifest_used_dependencies, |dep| {
            dep.package_root.len().saturating_add(dep.name.len())
        });
        self.workspace_packages
            .lifted_budget()
            .saturating_add(invalid)
            .saturating_add(owners)
            .saturating_add(self.declared_dependencies.lifted_budget())
            .saturating_add(used)
            .saturating_add(self.root_dependency_inheritance.lifted_budget())
    }
}

impl LiftedSize for guest::ScopeAnalysis {
    fn lifted_budget(&self) -> LiftedBudget {
        let hazards = self
            .extra_hazards
            .iter()
            .fold(LiftedBudget::default(), |acc, file| {
                let lines = slice_budget(&file.hazard_lines, |hazard| hazard.rule.len());
                acc.saturating_add(LiftedBudget::new(
                    1,
                    size_of::<guest::FileHazards>().saturating_add(file.path.len()),
                ))
                .saturating_add(lines)
            });
        let summaries = self
            .summaries
            .iter()
            .fold(LiftedBudget::default(), |acc, summary| {
                let fields = slice_budget(&summary.fields, |field| {
                    field.key.len().saturating_add(field.value.len())
                });
                acc.saturating_add(LiftedBudget::new(
                    1,
                    size_of::<guest::ScopeSummary>().saturating_add(summary.kind.len()),
                ))
                .saturating_add(fields)
            });
        hazards.saturating_add(summaries)
    }
}

impl LiftedSize for Vec<guest::DeclaredDep> {
    fn lifted_budget(&self) -> LiftedBudget {
        slice_budget(self, |dep| {
            dep.package_root.len().saturating_add(dep.name.len())
        })
    }
}

impl LiftedSize for Vec<guest::Resolution> {
    fn lifted_budget(&self) -> LiftedBudget {
        let base_bytes = self.len().saturating_mul(size_of::<guest::Resolution>());
        self.iter().fold(
            LiftedBudget::new(self.len(), base_bytes),
            |acc, resolution| {
                let extra = match resolution {
                    guest::Resolution::Resolved(targets) => targets.lifted_budget(),
                    guest::Resolution::External(text) | guest::Resolution::Unresolved(text) => {
                        LiftedBudget::new(0, text.len())
                    }
                    guest::Resolution::Builtin => LiftedBudget::default(),
                };
                acc.saturating_add(extra)
            },
        )
    }
}

impl LiftedSize for Vec<guest::ReferenceRange> {
    fn lifted_budget(&self) -> LiftedBudget {
        slice_budget(self, |range| {
            range.metric.len().saturating_add(range.source.len())
        })
    }
}

impl LiftedSize for Result<guest::FrameworkProfileResult, String> {
    fn lifted_budget(&self) -> LiftedBudget {
        match self {
            Ok(result) => {
                let note = result
                    .reference_range_note
                    .as_ref()
                    .map_or(LiftedBudget::default(), |note| {
                        LiftedBudget::new(1, note.len())
                    });
                result
                    .active_profiles
                    .lifted_budget()
                    .saturating_add(result.entry_points.lifted_budget())
                    .saturating_add(result.generated_paths.lifted_budget())
                    .saturating_add(result.reference_ranges.lifted_budget())
                    .saturating_add(note)
            }
            Err(message) => LiftedBudget::new(1, message.len()),
        }
    }
}

impl LiftedSize for Result<guest::FileModel, guest::LowerError> {
    fn lifted_budget(&self) -> LiftedBudget {
        match self {
            Ok(model) => {
                let functions = slice_budget(&model.functions, |function| {
                    function.name.as_ref().map_or(0, String::len)
                });
                let tokens = slice_budget(&model.tokens, |_| 0);
                let flagged = slice_budget(&model.flagged_lines, |flagged| flagged.rule.len());
                let hazards = slice_budget(&model.hazard_lines, |hazard| hazard.rule.len());
                let diagnostics = slice_budget(&model.diagnostics, |diagnostic| {
                    diagnostic
                        .kind
                        .len()
                        .saturating_add(diagnostic.message.len())
                });
                let artifact = model
                    .scope_artifact
                    .as_ref()
                    .map_or(LiftedBudget::default(), |bytes| {
                        LiftedBudget::new(1, bytes.len())
                    });
                functions
                    .saturating_add(tokens)
                    .saturating_add(flagged)
                    .saturating_add(hazards)
                    .saturating_add(slice_budget(&model.runtime_imports, |edge| {
                        edge.specifier.len()
                    }))
                    .saturating_add(diagnostics)
                    .saturating_add(artifact)
            }
            Err(
                guest::LowerError::Unparsable(message)
                | guest::LowerError::UnsupportedFile(message),
            ) => LiftedBudget::new(1, message.len()),
            Err(guest::LowerError::TooLarge | guest::LowerError::DeclarationOnly) => {
                LiftedBudget::default()
            }
        }
    }
}

fn to_guest_manifests(manifests: &[Manifest]) -> Vec<guest::Manifest> {
    manifests
        .iter()
        .map(|manifest| guest::Manifest {
            path: manifest.path.clone(),
            text: manifest.text.clone(),
        })
        .collect()
}

fn map_language_plugin_error(error: PluginHostError) -> LanguagePluginError {
    match error {
        PluginHostError::MemoryLimitExceeded { name, memory_mb } => {
            LanguagePluginError::MemoryLimitExceeded {
                plugin: name,
                memory_mb,
            }
        }
        PluginHostError::TimeLimitExceeded { name, timeout_ms } => {
            LanguagePluginError::TimeLimitExceeded {
                plugin: name,
                timeout_ms,
            }
        }
        PluginHostError::Call { name, call, reason } => LanguagePluginError::Call {
            plugin: name,
            call,
            reason,
        },
        other => LanguagePluginError::Call {
            plugin: String::new(),
            call: "plugin",
            reason: other.to_string(),
        },
    }
}

fn owned_paths(repository_paths: &[RepoPath]) -> Vec<String> {
    repository_paths
        .iter()
        .map(|path| path.as_str().to_owned())
        .collect()
}

fn to_guest_import_kind(kind: language::ImportKind) -> guest::ImportKind {
    match kind {
        language::ImportKind::Unknown => guest::ImportKind::Unknown,
        language::ImportKind::Import => guest::ImportKind::Import,
        language::ImportKind::Require => guest::ImportKind::Require,
    }
}

fn lower_error_from_host(error: PluginHostError) -> LowerError {
    match error {
        PluginHostError::MemoryLimitExceeded { name, memory_mb } => {
            LowerError::MemoryLimitExceeded {
                plugin: name,
                memory_mb,
            }
        }
        PluginHostError::TimeLimitExceeded { name, timeout_ms } => LowerError::TimeLimitExceeded {
            plugin: name,
            timeout_ms,
        },
        other => LowerError::Unparsable {
            message: other.to_string(),
        },
    }
}

legacy_file_model!(V050FileModel, guest, String);
v0_6_0_import_edge!(guest);
legacy_file_model!(V060FileModel, guest, V060ImportEdge);

macro_rules! upgrade_file_model {
    ($legacy:ident, $edge:expr) => {
        impl From<$legacy> for guest::FileModel {
            fn from(model: $legacy) -> Self {
                Self {
                    source_set: model.source_set,
                    source_lines: model.source_lines,
                    functions: model.functions,
                    tokens: model.tokens,
                    flagged_lines: model.flagged_lines,
                    hazard_lines: model.hazard_lines,
                    runtime_imports: model.runtime_imports.into_iter().map($edge).collect(),
                    program_start: model.program_start,
                    is_tooling_file: model.is_tooling_file,
                    diagnostics: model.diagnostics,
                    scope_artifact: model.scope_artifact,
                }
            }
        }
    };
}

upgrade_file_model!(V060FileModel, |edge: V060ImportEdge| guest::ImportEdge {
    specifier: edge.specifier,
    kind: edge.kind,
    scope: guest::ImportScope::File,
});
upgrade_file_model!(V050FileModel, |specifier| guest::ImportEdge {
    specifier,
    kind: guest::ImportKind::Unknown,
    scope: guest::ImportScope::File,
});

fn validate_lowered_tokens(
    plugin: &str,
    path: &RepoPath,
    line_count: usize,
    tokens: &[Token],
) -> Result<(), LanguagePluginError> {
    let mut previous_line = 0u32;
    for token in tokens {
        let line_number = usize::try_from(token.line).unwrap_or(usize::MAX);
        if line_number < 1 || line_number > line_count {
            return Err(LanguagePluginError::Call {
                plugin: plugin.to_owned(),
                call: "lower",
                reason: format!(
                    "token in {path} has invalid line {} (file has {line_count} lines)",
                    token.line
                ),
            });
        }
        if token.line < previous_line {
            return Err(LanguagePluginError::Call {
                plugin: plugin.to_owned(),
                call: "lower",
                reason: format!(
                    "tokens in {path} are out of order: line {} follows line {previous_line}",
                    token.line
                ),
            });
        }
        previous_line = token.line;
    }
    Ok(())
}

fn validate_lowered_functions(
    plugin: &str,
    path: &RepoPath,
    line_count: usize,
    functions: &[language::Function],
) -> Result<(), LanguagePluginError> {
    for function in functions {
        let end_line = usize::try_from(function.end_line).unwrap_or(usize::MAX);
        if function.line < 1 || function.end_line < function.line || end_line > line_count {
            return Err(LanguagePluginError::Call {
                plugin: plugin.to_owned(),
                call: "lower",
                reason: format!(
                    "function in {path} has invalid span {}-{} (file has {line_count} lines)",
                    function.line, function.end_line
                ),
            });
        }
    }
    Ok(())
}

fn convert_file_model(model: guest::FileModel) -> FileModel {
    FileModel {
        source_set: convert_source_set(model.source_set),
        source_lines: model.source_lines,
        functions: model
            .functions
            .into_iter()
            .map(|function| language::Function {
                line: function.line,
                end_line: function.end_line,
                decision_points: function.decision_points,
                source_lines: function.source_lines,
                name: function.name,
                cognitive_complexity: function.cognitive_complexity,
                coverage: function
                    .coverage
                    .map(|coverage| language::FunctionCoverage {
                        listed_lines: coverage.listed_lines,
                        executed_lines: coverage.executed_lines,
                    }),
            })
            .collect(),
        tokens: model
            .tokens
            .into_iter()
            .map(|token| Token {
                kind: convert_token_kind(token.kind),
                text_hash: token.text_hash,
                line: token.line,
            })
            .collect(),
        flagged_lines: model
            .flagged_lines
            .into_iter()
            .map(|flagged| language::FlaggedLine {
                line: flagged.line,
                rule: flagged.rule,
            })
            .collect(),
        hazard_lines: model
            .hazard_lines
            .into_iter()
            .map(convert_hazard_line)
            .collect(),
        runtime_imports: model
            .runtime_imports
            .into_iter()
            .map(|edge| language::ImportEdge {
                specifier: edge.specifier,
                kind: match edge.kind {
                    guest::ImportKind::Unknown => language::ImportKind::Unknown,
                    guest::ImportKind::Import => language::ImportKind::Import,
                    guest::ImportKind::Require => language::ImportKind::Require,
                },
                scope: match edge.scope {
                    guest::ImportScope::File => language::ImportScope::File,
                    guest::ImportScope::Package => language::ImportScope::Package,
                },
            })
            .collect(),
        program_start: model.program_start,
        is_tooling_file: model.is_tooling_file,
        diagnostics: model
            .diagnostics
            .into_iter()
            .map(|diagnostic| FileDiagnostic {
                line: diagnostic.line,
                kind: diagnostic.kind,
                message: diagnostic.message,
            })
            .collect(),
        scope_artifact: model.scope_artifact,
    }
}

fn to_guest_source_set(source_set: SourceSet) -> guest::SourceSet {
    match source_set {
        SourceSet::Production => guest::SourceSet::Production,
        SourceSet::Test => guest::SourceSet::Test,
        SourceSet::Generated => guest::SourceSet::Generated,
        SourceSet::Vendored => guest::SourceSet::Vendored,
    }
}

fn convert_manifest_analysis(analysis: guest::ManifestAnalysis) -> ManifestAnalysis {
    ManifestAnalysis {
        workspace_packages: analysis.workspace_packages,
        invalid_manifests: analysis
            .invalid_manifests
            .into_iter()
            .map(|error| language::WorkspaceError {
                path: error.path,
                message: error.message,
            })
            .collect(),
        dependency_manifests: analysis
            .dependency_manifests
            .into_iter()
            .map(|owner| DependencyManifestOwner {
                package_root: owner.package_root,
                path: owner.path,
            })
            .collect(),
        declared_dependencies: analysis
            .declared_dependencies
            .into_iter()
            .map(convert_declared_dep)
            .collect(),
        manifest_used_dependencies: analysis
            .manifest_used_dependencies
            .into_iter()
            .map(|dep| PackageDependency {
                package_root: dep.package_root,
                name: dep.name,
            })
            .collect(),
        root_dependency_inheritance: analysis.root_dependency_inheritance,
    }
}

fn convert_hazard_line(hazard: guest::HazardLine) -> language::HazardLine {
    language::HazardLine {
        line: hazard.line,
        rule: hazard.rule,
    }
}

fn convert_scope_analysis(analysis: guest::ScopeAnalysis) -> ScopeAnalysis {
    ScopeAnalysis {
        extra_hazards: analysis
            .extra_hazards
            .into_iter()
            .map(|entry| FileHazards {
                path: entry.path,
                hazard_lines: entry
                    .hazard_lines
                    .into_iter()
                    .map(convert_hazard_line)
                    .collect(),
            })
            .collect(),
        summaries: analysis
            .summaries
            .into_iter()
            .map(|summary| ScopeSummary {
                kind: summary.kind,
                fields: summary
                    .fields
                    .into_iter()
                    .map(|field| SummaryField {
                        key: field.key,
                        value: field.value,
                    })
                    .collect(),
            })
            .collect(),
    }
}

fn convert_source_set(source_set: guest::SourceSet) -> SourceSet {
    match source_set {
        guest::SourceSet::Production => SourceSet::Production,
        guest::SourceSet::Test => SourceSet::Test,
        guest::SourceSet::Generated => SourceSet::Generated,
        guest::SourceSet::Vendored => SourceSet::Vendored,
    }
}

fn convert_token_kind(kind: guest::TokenKind) -> TokenKind {
    match kind {
        guest::TokenKind::Identifier => TokenKind::Identifier,
        guest::TokenKind::Literal => TokenKind::Literal,
        guest::TokenKind::Other => TokenKind::Other,
        guest::TokenKind::ImportOrExport => TokenKind::ImportOrExport,
    }
}

fn convert_lower_error(error: guest::LowerError) -> LowerError {
    match error {
        guest::LowerError::Unparsable(message) => LowerError::Unparsable { message },
        guest::LowerError::UnsupportedFile(message) => LowerError::UnsupportedFile { message },
        guest::LowerError::TooLarge => LowerError::TooLarge,
        guest::LowerError::DeclarationOnly => LowerError::DeclarationOnly,
    }
}

fn convert_resolution(resolution: guest::Resolution) -> language::Resolution {
    match resolution {
        guest::Resolution::Resolved(paths) => language::Resolution::Resolved(paths),
        guest::Resolution::External(package) => language::Resolution::External(package),
        guest::Resolution::Builtin => language::Resolution::Builtin,
        guest::Resolution::Unresolved(reason) => language::Resolution::Unresolved(reason),
    }
}

fn convert_declared_dep(dep: guest::DeclaredDep) -> DeclaredDep {
    DeclaredDep {
        package_root: dep.package_root,
        name: dep.name,
        kind: match dep.kind {
            guest::DepKind::Runtime => DepKind::Runtime,
            guest::DepKind::Dev => DepKind::Dev,
            guest::DepKind::Optional => DepKind::Optional,
        },
    }
}

fn convert_reference_range(range: guest::ReferenceRange) -> ReferenceRange {
    ReferenceRange {
        metric: range.metric,
        metric_version: range.metric_version,
        low: range.low,
        high: range.high,
        source: range.source,
    }
}

fn to_guest_framework_profile_selection(
    selection: FrameworkProfileSelection,
) -> guest::FrameworkProfileSelection {
    match selection {
        FrameworkProfileSelection::Auto => guest::FrameworkProfileSelection::Auto,
        FrameworkProfileSelection::Disabled => guest::FrameworkProfileSelection::Disabled,
        FrameworkProfileSelection::Exclude(names) => {
            guest::FrameworkProfileSelection::Exclude(names)
        }
        FrameworkProfileSelection::Only(names) => guest::FrameworkProfileSelection::Only(names),
    }
}

fn convert_framework_profile_result(
    result: guest::FrameworkProfileResult,
) -> FrameworkProfileResult {
    FrameworkProfileResult {
        active_profiles: result.active_profiles,
        entry_points: result.entry_points,
        generated_paths: result.generated_paths,
        reference_ranges: result
            .reference_ranges
            .into_iter()
            .map(convert_reference_range)
            .collect(),
        reference_range_note: result.reference_range_note,
    }
}

pub(crate) fn map_host_trap(
    name: &str,
    path: &Path,
    call: Option<&'static str>,
    limits: PluginLimits,
    store: &Store<PluginStoreState>,
    error: wasmtime::Error,
) -> PluginHostError {
    match classify_trap(store, &error) {
        LimitTrap::Memory => PluginHostError::MemoryLimitExceeded {
            name: name.to_owned(),
            memory_mb: limits.memory_mb,
        },
        LimitTrap::Time => PluginHostError::TimeLimitExceeded {
            name: name.to_owned(),
            timeout_ms: limits.timeout_ms,
        },
        LimitTrap::Other => match call {
            Some(call) => PluginHostError::Call {
                name: name.to_owned(),
                call,
                reason: error.to_string(),
            },
            None => PluginHostError::Instantiate {
                name: name.to_owned(),
                path: path.to_path_buf(),
                reason: error.to_string(),
            },
        },
    }
}

fn map_call_trap(
    name: &str,
    call: &'static str,
    limits: PluginLimits,
    store: &Store<PluginStoreState>,
    error: wasmtime::Error,
) -> PluginHostError {
    match classify_trap(store, &error) {
        LimitTrap::Memory => PluginHostError::MemoryLimitExceeded {
            name: name.to_owned(),
            memory_mb: limits.memory_mb,
        },
        LimitTrap::Time => PluginHostError::TimeLimitExceeded {
            name: name.to_owned(),
            timeout_ms: limits.timeout_ms,
        },
        LimitTrap::Other => PluginHostError::Call {
            name: name.to_owned(),
            call,
            reason: error.to_string(),
        },
    }
}
