use codeint_model::ExportHygieneRules;
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

pub type ExportHygieneConfig = ExportHygieneRules;

macro_rules! export_hygiene_file {
    ($($field:ident => $description:literal,)+) => {
        #[derive(Debug, Clone, Default, Deserialize, Serialize, JsonSchema)]
        #[serde(deny_unknown_fields)]
        pub(crate) struct ExportHygieneFile {
            $(
                #[serde(default, skip_serializing_if = "Option::is_none")]
                #[schemars(description = $description)]
                $field: Option<bool>,
            )+
        }

        impl ExportHygieneFile {
            pub(crate) fn is_unset(&self) -> bool {
                $(self.$field.is_none())&&+
            }

            pub(crate) fn into_config(self) -> ExportHygieneConfig {
                let defaults = ExportHygieneRules::default();
                ExportHygieneRules {
                    $($field: self.$field.unwrap_or(defaults.$field),)+
                }
            }
        }
    };
}

export_hygiene_file! {
    duplicate_exports => "Report export names defined in more than one Production module within the same package. Defaults to true.",
    duplicate_export_aliases => "Report a module exporting the same binding under more than one name. Defaults to true.",
    private_type_leaks => "Report an exported signature that references a type declared in the same module without exporting it. Defaults to false.",
    test_only_exports => "Report a Production export that is only imported by Test Source set files. Defaults to false.",
}
