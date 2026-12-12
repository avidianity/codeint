macro_rules! legacy_file_model {
    ($name:ident, $guest:ident, $import:ty) => {
        #[derive(
            wasmtime::component::ComponentType,
            wasmtime::component::Lift,
            wasmtime::component::Lower,
        )]
        #[component(record)]
        struct $name {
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
            runtime_imports: Vec<$import>,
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

macro_rules! v0_6_0_import_edge {
    ($guest:ident) => {
        #[derive(
            wasmtime::component::ComponentType,
            wasmtime::component::Lift,
            wasmtime::component::Lower,
        )]
        #[component(record)]
        struct V060ImportEdge {
            specifier: String,
            kind: $guest::ImportKind,
        }
    };
}

macro_rules! versioned_component {
    ($pre:ident, $bindings:ident, $plugin_pre:ident, $plugin:ident) => {
        type $pre = Versioned<
            bindings::$plugin_pre<PluginStoreState>,
            v0_6_0_bindings::$plugin_pre<PluginStoreState>,
            v0_5_0_bindings::$plugin_pre<PluginStoreState>,
        >;
        type $bindings =
            Versioned<bindings::$plugin, v0_6_0_bindings::$plugin, v0_5_0_bindings::$plugin>;

        fn bind_versioned_component(
            pre: wasmtime::component::InstancePre<PluginStoreState>,
            interface: PluginInterface,
        ) -> wasmtime::Result<$pre> {
            match interface {
                PluginInterface::Current => bindings::$plugin_pre::new(pre).map(Versioned::Current),
                PluginInterface::V0_6_0 => {
                    v0_6_0_bindings::$plugin_pre::new(pre).map(Versioned::V0_6_0)
                }
                PluginInterface::V0_5_0 => {
                    v0_5_0_bindings::$plugin_pre::new(pre).map(Versioned::V0_5_0)
                }
            }
        }

        fn instantiate_versioned_component(
            pre: &$pre,
            store: &mut Store<PluginStoreState>,
        ) -> wasmtime::Result<$bindings> {
            match pre {
                Versioned::Current(pre) => pre.instantiate(store).map(Versioned::Current),
                Versioned::V0_6_0(pre) => pre.instantiate(store).map(Versioned::V0_6_0),
                Versioned::V0_5_0(pre) => pre.instantiate(store).map(Versioned::V0_5_0),
            }
        }
    };
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum PluginInterface {
    Current,
    V0_6_0,
    V0_5_0,
}

pub(crate) enum Versioned<Current, V060, V050> {
    Current(Current),
    V0_6_0(V060),
    V0_5_0(V050),
}
