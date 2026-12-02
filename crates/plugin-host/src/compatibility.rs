use wasmtime::Store;
use wasmtime::component::InstancePre;

use crate::limits::PluginStoreState;

macro_rules! legacy_file_model {
    ($guest:ident) => {
        #[derive(
            wasmtime::component::ComponentType,
            wasmtime::component::Lift,
            wasmtime::component::Lower,
        )]
        #[component(record)]
        struct LegacyFileModel {
            #[component(name = "source-set")]
            source_set: $guest::SourceSet,
            #[component(name = "source-lines")]
            source_lines: u32,
            functions: Vec<$guest::Function>,
            tokens: Vec<$guest::Token>,
            #[component(name = "flagged-lines")]
            flagged_lines: Vec<$guest::FlaggedLine>,
            #[component(name = "hazard-lines")]
            hazard_lines: Vec<$guest::HazardLine>,
            #[component(name = "runtime-imports")]
            runtime_imports: Vec<String>,
            #[component(name = "program-start")]
            program_start: bool,
            #[component(name = "is-tooling-file")]
            is_tooling_file: bool,
            diagnostics: Vec<$guest::FileDiagnostic>,
            #[component(name = "scope-artifact")]
            scope_artifact: Option<Vec<u8>>,
        }
    };
}

macro_rules! versioned_component {
    ($pre:ident, $bindings:ident, $plugin_pre:ident, $plugin:ident) => {
        type $pre = Versioned<
            bindings::$plugin_pre<PluginStoreState>,
            legacy_bindings::$plugin_pre<PluginStoreState>,
        >;
        type $bindings = Versioned<bindings::$plugin, legacy_bindings::$plugin>;

        fn bind_versioned_component(
            pre: wasmtime::component::InstancePre<PluginStoreState>,
            interface: PluginInterface,
        ) -> wasmtime::Result<$pre> {
            interface.bind(
                pre,
                bindings::$plugin_pre::new,
                legacy_bindings::$plugin_pre::new,
            )
        }

        fn instantiate_versioned_component(
            pre: &$pre,
            store: &mut Store<PluginStoreState>,
        ) -> wasmtime::Result<$bindings> {
            pre.instantiate(
                store,
                |pre, store| pre.instantiate(store),
                |pre, store| pre.instantiate(store),
            )
        }
    };
}

pub(crate) enum PluginInterface {
    Current,
    Legacy,
}

pub(crate) enum Versioned<Current, Legacy> {
    Current(Current),
    Legacy(Legacy),
}

impl PluginInterface {
    pub(crate) fn bind<C, L>(
        self,
        pre: InstancePre<PluginStoreState>,
        bind_current: impl FnOnce(InstancePre<PluginStoreState>) -> wasmtime::Result<C>,
        bind_legacy: impl FnOnce(InstancePre<PluginStoreState>) -> wasmtime::Result<L>,
    ) -> wasmtime::Result<Versioned<C, L>> {
        match self {
            Self::Current => bind_current(pre).map(Versioned::Current),
            Self::Legacy => bind_legacy(pre).map(Versioned::Legacy),
        }
    }
}

impl<C, L> Versioned<C, L> {
    pub(crate) fn instantiate<Current, Legacy>(
        &self,
        store: &mut Store<PluginStoreState>,
        current: impl FnOnce(&C, &mut Store<PluginStoreState>) -> wasmtime::Result<Current>,
        legacy: impl FnOnce(&L, &mut Store<PluginStoreState>) -> wasmtime::Result<Legacy>,
    ) -> wasmtime::Result<Versioned<Current, Legacy>> {
        match self {
            Self::Current(pre) => current(pre, store).map(Versioned::Current),
            Self::Legacy(pre) => legacy(pre, store).map(Versioned::Legacy),
        }
    }
}
