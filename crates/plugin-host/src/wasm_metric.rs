use std::path::Path;

use codeint_config::PluginLimits;
use codeint_model::{
    CodeModel, ExternalFinding, ExternalMetricMeasurement, FileModel, ImportResolution,
    MetricPluginError, RepoPath, SourceSet, TokenKind, is_reserved_report_key,
};
use wasmtime::Store;
use wasmtime::component::{ComponentType, InstancePre, Lower};

use crate::PluginHostError;
use crate::limits::{
    LiftedBudget, LiftedSize, LimitTrap, PluginStoreState, classify_trap, enforce_lifted_budget,
    slice_budget,
};
use crate::wasm::{
    ContractSpec, PluginInterface, SandboxedComponent, VerifiedBytes, VerifiedComponent, call_wire,
    instantiate_sandboxed_component, legacy_file_model, prepare_sandboxed_component,
};

const METRIC_CONTRACT: ContractSpec = ContractSpec {
    interface_prefix: "codeint:plugin/metric@",
    expected_interface: "codeint:plugin/metric@0.6.0",
    legacy_interface: "codeint:plugin/metric@0.5.0",
};

pub(crate) fn verify_metric_component(
    verified: &VerifiedBytes<'_>,
    compiled_plugin_cache: Option<&Path>,
) -> Result<(), PluginHostError> {
    prepare_sandboxed_component(
        verified,
        compiled_plugin_cache,
        METRIC_CONTRACT,
        MetricPre::new,
    )?;
    Ok(())
}

mod bindings {
    wasmtime::component::bindgen!({
        world: "metric-plugin",
        path: "wit",
    });
}

mod legacy_bindings {
    wasmtime::component::bindgen!({
        world: "metric-plugin",
        path: "wit-legacy",
    });
}

enum MetricPre {
    Current(bindings::MetricPluginPre<PluginStoreState>),
    Legacy(legacy_bindings::MetricPluginPre<PluginStoreState>),
}

enum MetricBindings {
    Current(bindings::MetricPlugin),
    Legacy(legacy_bindings::MetricPlugin),
}

impl MetricPre {
    fn new(
        pre: InstancePre<PluginStoreState>,
        interface: PluginInterface,
    ) -> wasmtime::Result<Self> {
        match interface {
            PluginInterface::Current => bindings::MetricPluginPre::new(pre).map(Self::Current),
            PluginInterface::Legacy => legacy_bindings::MetricPluginPre::new(pre).map(Self::Legacy),
        }
    }

    fn instantiate(&self, store: &mut Store<PluginStoreState>) -> wasmtime::Result<MetricBindings> {
        match self {
            Self::Current(pre) => pre.instantiate(store).map(MetricBindings::Current),
            Self::Legacy(pre) => pre.instantiate(store).map(MetricBindings::Legacy),
        }
    }
}

macro_rules! metric_metadata {
    ($bindings:expr, $store:expr, $call:ident) => {
        match $bindings {
            MetricBindings::Current(bindings) => bindings.codeint_plugin_metric().$call($store),
            MetricBindings::Legacy(bindings) => bindings.codeint_plugin_metric().$call($store),
        }
    };
}
use bindings::codeint::plugin::language as guest_language;
use bindings::exports::codeint::plugin::metric as guest_metric;

const RESERVED_TREND_AND_CONFIG_KEYS: [&str; 3] = ["commit", "committed_on", "dependencies"];

#[cfg(test)]
mod tests;

pub struct WasmMetricPlugin {
    plugin_name: String,
    key: String,
    display_name: String,
    description: String,
    version: u32,
    declared_name_is_blank: bool,
    component: SandboxedComponent<MetricPre>,
}

impl WasmMetricPlugin {
    pub(crate) fn from_verified_bytes(
        plugin_name: String,
        path: &Path,
        bytes: &[u8],
        limits: PluginLimits,
        compiled_plugin_cache: Option<&Path>,
    ) -> Result<WasmMetricPlugin, PluginHostError> {
        let verified = VerifiedComponent {
            name: &plugin_name,
            path,
            bytes,
            limits,
            compiled_plugin_cache,
        };
        let mut component = instantiate_sandboxed_component(
            verified,
            METRIC_CONTRACT,
            MetricPre::new,
            |pre, store| pre.instantiate(store),
        )?;
        let (key, display_name, description, version, declared_name_is_blank) =
            read_metric_metadata(&mut component, &plugin_name, path, limits)?;
        Ok(WasmMetricPlugin {
            plugin_name,
            key,
            display_name,
            description,
            version,
            declared_name_is_blank,
            component: SandboxedComponent::from_init(component, limits),
        })
    }

    pub fn peak_memory_bytes(&self) -> usize {
        self.component.peak_memory_bytes()
    }

    pub fn declared_name_is_blank(&self) -> bool {
        self.declared_name_is_blank
    }

    pub(crate) fn key_impl(&self) -> &str {
        &self.key
    }

    pub(crate) fn name_impl(&self) -> &str {
        &self.display_name
    }

    pub(crate) fn description_impl(&self) -> &str {
        &self.description
    }

    pub(crate) fn version_impl(&self) -> u32 {
        self.version
    }

    pub(crate) fn measure_impl(
        &self,
        model: &CodeModel,
    ) -> Result<ExternalMetricMeasurement, MetricPluginError> {
        let guest_model = to_guest_code_model(model);
        let limits = self.component.limits();
        let measurement = self.component.call_fresh(
            |pre, store| pre.instantiate(store),
            |bindings, store| match bindings {
                MetricBindings::Current(bindings) => bindings
                    .codeint_plugin_metric()
                    .call_measure(store, &guest_model),
                MetricBindings::Legacy(bindings) => {
                    let legacy = LegacyCodeModel::from(guest_model);
                    call_wire(
                        &bindings.codeint_plugin_metric().func_measure(),
                        store,
                        (&legacy,),
                    )
                }
            },
            |store, error| map_metric_trap(&self.plugin_name, limits, store, error),
            |store, error| map_metric_trap(&self.plugin_name, limits, store, error),
        )?;
        enforce_metric_lifted_budget(&self.plugin_name, limits, &measurement)?;
        convert_measurement(&self.plugin_name, measurement)
    }
}

impl LiftedSize for guest_metric::Measurement {
    fn lifted_budget(&self) -> LiftedBudget {
        slice_budget(&self.findings, |finding| {
            finding
                .id
                .len()
                .saturating_add(finding.path.len())
                .saturating_add(finding.message.len())
        })
    }
}

pub(crate) fn enforce_metric_lifted_budget(
    plugin_name: &str,
    limits: PluginLimits,
    measurement: &guest_metric::Measurement,
) -> Result<(), MetricPluginError> {
    enforce_lifted_budget(plugin_name, limits, measurement.lifted_budget()).map_err(|error| {
        match error {
            PluginHostError::MemoryLimitExceeded { name, memory_mb } => {
                MetricPluginError::MemoryLimitExceeded {
                    plugin: name,
                    memory_mb,
                }
            }
            other => MetricPluginError::Call {
                plugin: plugin_name.to_owned(),
                reason: other.to_string(),
            },
        }
    })
}

fn read_metric_metadata(
    component: &mut crate::wasm::InstantiatedComponent<MetricPre, MetricBindings>,
    plugin_name: &str,
    path: &Path,
    limits: PluginLimits,
) -> Result<(String, String, String, u32, bool), PluginHostError> {
    let mut init = component.init_session(plugin_name, path, limits);
    let key = init.call_lifted("key", |b, s| metric_metadata!(b, s, call_key))?;
    validate_metric_key(plugin_name, &key)?;
    let raw_name = init.call_lifted("name", |b, s| metric_metadata!(b, s, call_name))?;
    let description = init.call_lifted("description", |b, s| {
        metric_metadata!(b, s, call_description)
    })?;
    let version = init.call("version", |b, s| metric_metadata!(b, s, call_version))?;
    validate_metric_version(plugin_name, version)?;
    let name_is_blank = raw_name.trim().is_empty();
    let display_name = if name_is_blank { key.clone() } else { raw_name };
    Ok((key, display_name, description, version, name_is_blank))
}

fn map_metric_trap(
    plugin: &str,
    limits: PluginLimits,
    store: &Store<PluginStoreState>,
    error: wasmtime::Error,
) -> MetricPluginError {
    match classify_trap(store, &error) {
        LimitTrap::Memory => MetricPluginError::MemoryLimitExceeded {
            plugin: plugin.to_owned(),
            memory_mb: limits.memory_mb,
        },
        LimitTrap::Time => MetricPluginError::TimeLimitExceeded {
            plugin: plugin.to_owned(),
            timeout_ms: limits.timeout_ms,
        },
        LimitTrap::Other => MetricPluginError::Call {
            plugin: plugin.to_owned(),
            reason: error.to_string(),
        },
    }
}

pub fn validate_metric_version(plugin_name: &str, version: u32) -> Result<(), PluginHostError> {
    if version == 0 {
        return Err(PluginHostError::InvalidMetricVersion {
            name: plugin_name.to_owned(),
            version,
        });
    }
    Ok(())
}

pub fn validate_metric_key(plugin_name: &str, key: &str) -> Result<(), PluginHostError> {
    let invalid = |reason: &'static str| PluginHostError::InvalidMetricKey {
        name: plugin_name.to_owned(),
        key: key.to_owned(),
        reason,
    };
    if key.is_empty() {
        return Err(invalid("the Metric key must not be empty"));
    }
    let valid_chars = key.as_bytes()[0].is_ascii_lowercase()
        && key.bytes().all(|byte| {
            byte.is_ascii_lowercase() || byte.is_ascii_digit() || byte == b'_' || byte == b'-'
        });
    if !valid_chars {
        return Err(invalid(
            "the Metric key must start with a lowercase ASCII letter and contain only lowercase ASCII letters, digits, underscores, or hyphens",
        ));
    }
    if is_reserved_metric_key(key) {
        return Err(invalid(
            "the Metric key collides with a built-in report key",
        ));
    }
    Ok(())
}

fn is_reserved_metric_key(key: &str) -> bool {
    is_reserved_report_key(key)
        || SourceSet::ALL
            .iter()
            .any(|source_set| source_set.key() == key)
        || RESERVED_TREND_AND_CONFIG_KEYS.contains(&key)
}

fn to_guest_code_model(model: &CodeModel) -> guest_metric::CodeModel {
    guest_metric::CodeModel {
        files: model
            .files
            .iter()
            .map(|file| guest_metric::SourceFile {
                path: file.path.as_str().to_owned(),
                model: to_guest_file_model(&file.model),
            })
            .collect(),
        runtime_imports: model
            .runtime_imports
            .iter()
            .map(|import| guest_metric::RuntimeImport {
                importer: import.importer.as_str().to_owned(),
                specifier: import.specifier.clone(),
                resolution: match &import.resolution {
                    ImportResolution::Resolved(paths) => guest_language::Resolution::Resolved(
                        paths.iter().map(|path| path.as_str().to_owned()).collect(),
                    ),
                    ImportResolution::External(package) => {
                        guest_language::Resolution::External(package.clone())
                    }
                    ImportResolution::Builtin => guest_language::Resolution::Builtin,
                    ImportResolution::Unresolved { reason } => {
                        guest_language::Resolution::Unresolved(reason.clone())
                    }
                },
            })
            .collect(),
        workspace_packages: model
            .workspace
            .member_roots()
            .map(|root| root.as_str().to_owned())
            .collect(),
        languages: model
            .languages
            .iter()
            .map(|facts| guest_metric::LanguageFacts {
                language: facts.language.clone(),
                has_coverage: facts.has_coverage,
                has_hazard_rules: facts.has_hazard_rules,
                has_imports: facts.has_imports,
            })
            .collect(),
    }
}

legacy_file_model!(guest_language);

impl From<guest_language::FileModel> for LegacyFileModel {
    fn from(model: guest_language::FileModel) -> Self {
        Self {
            source_set: model.source_set,
            source_lines: model.source_lines,
            functions: model.functions,
            tokens: model.tokens,
            flagged_lines: model.flagged_lines,
            hazard_lines: model.hazard_lines,
            runtime_imports: model
                .runtime_imports
                .into_iter()
                .map(|edge| edge.specifier)
                .collect(),
            program_start: model.program_start,
            is_tooling_file: model.is_tooling_file,
            diagnostics: model.diagnostics,
            scope_artifact: model.scope_artifact,
        }
    }
}

#[derive(ComponentType, Lower)]
#[component(record)]
struct LegacySourceFile {
    path: String,
    model: LegacyFileModel,
}

#[derive(ComponentType, Lower)]
#[component(record)]
struct LegacyCodeModel {
    files: Vec<LegacySourceFile>,
    #[component(name = "runtime-imports")]
    runtime_imports: Vec<guest_metric::RuntimeImport>,
    #[component(name = "workspace-packages")]
    workspace_packages: Vec<String>,
    languages: Vec<guest_metric::LanguageFacts>,
}

impl From<guest_metric::CodeModel> for LegacyCodeModel {
    fn from(model: guest_metric::CodeModel) -> Self {
        Self {
            files: model
                .files
                .into_iter()
                .map(|file| LegacySourceFile {
                    path: file.path,
                    model: file.model.into(),
                })
                .collect(),
            runtime_imports: model.runtime_imports,
            workspace_packages: model.workspace_packages,
            languages: model.languages,
        }
    }
}

fn to_guest_file_model(model: &FileModel) -> guest_language::FileModel {
    guest_language::FileModel {
        source_set: match model.source_set {
            SourceSet::Production => guest_language::SourceSet::Production,
            SourceSet::Test => guest_language::SourceSet::Test,
            SourceSet::Generated => guest_language::SourceSet::Generated,
            SourceSet::Vendored => guest_language::SourceSet::Vendored,
        },
        source_lines: model.source_lines,
        functions: model
            .functions
            .iter()
            .map(|function| guest_language::Function {
                line: function.line,
                end_line: function.end_line,
                decision_points: function.decision_points,
                source_lines: function.source_lines,
                name: function.name.clone(),
                cognitive_complexity: function.cognitive_complexity,
                coverage: function.coverage.as_ref().map(|coverage| {
                    guest_language::FunctionCoverage {
                        listed_lines: coverage.listed_lines,
                        executed_lines: coverage.executed_lines,
                    }
                }),
            })
            .collect(),
        tokens: model
            .tokens
            .iter()
            .map(|token| guest_language::Token {
                kind: match token.kind {
                    TokenKind::Identifier => guest_language::TokenKind::Identifier,
                    TokenKind::Literal => guest_language::TokenKind::Literal,
                    TokenKind::Other => guest_language::TokenKind::Other,
                    TokenKind::ImportOrExport => guest_language::TokenKind::ImportOrExport,
                },
                text_hash: token.text_hash,
                line: token.line,
            })
            .collect(),
        flagged_lines: model
            .flagged_lines
            .iter()
            .map(|flagged| guest_language::FlaggedLine {
                line: flagged.line,
                rule: flagged.rule.clone(),
            })
            .collect(),
        hazard_lines: model
            .hazard_lines
            .iter()
            .map(|hazard| guest_language::HazardLine {
                line: hazard.line,
                rule: hazard.rule.clone(),
            })
            .collect(),
        runtime_imports: model
            .runtime_imports
            .iter()
            .map(|edge| guest_language::ImportEdge {
                specifier: edge.specifier.clone(),
                kind: match edge.kind {
                    codeint_model::language::ImportKind::Unknown => {
                        guest_language::ImportKind::Unknown
                    }
                    codeint_model::language::ImportKind::Import => {
                        guest_language::ImportKind::Import
                    }
                    codeint_model::language::ImportKind::Require => {
                        guest_language::ImportKind::Require
                    }
                },
            })
            .collect(),
        program_start: model.program_start,
        is_tooling_file: model.is_tooling_file,
        diagnostics: model
            .diagnostics
            .iter()
            .map(|diagnostic| guest_language::FileDiagnostic {
                line: diagnostic.line,
                kind: diagnostic.kind.clone(),
                message: diagnostic.message.clone(),
            })
            .collect(),
        scope_artifact: model.scope_artifact.clone(),
    }
}

fn convert_measurement(
    plugin: &str,
    measurement: guest_metric::Measurement,
) -> Result<ExternalMetricMeasurement, MetricPluginError> {
    if !measurement.ratio.is_finite() || !(0.0..=1.0).contains(&measurement.ratio) {
        return Err(MetricPluginError::InvalidRatio {
            plugin: plugin.to_owned(),
            ratio: measurement.ratio,
        });
    }
    if !measurement.numerator.is_finite() || measurement.numerator < 0.0 {
        return Err(MetricPluginError::InvalidNumber {
            plugin: plugin.to_owned(),
            field: "numerator",
            value: measurement.numerator,
        });
    }
    if !measurement.denominator.is_finite() || measurement.denominator < 0.0 {
        return Err(MetricPluginError::InvalidNumber {
            plugin: plugin.to_owned(),
            field: "denominator",
            value: measurement.denominator,
        });
    }
    let findings = measurement
        .findings
        .into_iter()
        .map(|finding| {
            if finding.id.trim().is_empty() {
                return Err(MetricPluginError::EmptyFindingId {
                    plugin: plugin.to_owned(),
                });
            }
            if finding.line == 0 {
                return Err(MetricPluginError::InvalidFindingLine {
                    plugin: plugin.to_owned(),
                });
            }
            let path = RepoPath::new(finding.path.clone()).map_err(|_| {
                MetricPluginError::InvalidFindingPath {
                    plugin: plugin.to_owned(),
                    path: finding.path,
                }
            })?;
            Ok(ExternalFinding {
                id: finding.id,
                path,
                line: finding.line,
                end_line: finding.end_line,
                message: finding.message,
            })
        })
        .collect::<Result<Vec<_>, MetricPluginError>>()?;
    Ok(ExternalMetricMeasurement {
        ratio: measurement.ratio,
        numerator: measurement.numerator,
        denominator: measurement.denominator,
        findings,
    })
}
