mod common;
mod history_support;
#[path = "../wasm_fixtures/mod.rs"]
mod wasm_fixtures;

#[cfg(unix)]
mod action;
mod agent;
mod baseline;
mod boundaries;
mod cache_isolation;
mod check;
mod check_run;
mod churn;
mod codeowners;
mod config;
mod config_formats;
mod coupling;
mod dependencies;
mod diff;
mod diff_per_file;
mod doctor;
#[cfg(unix)]
mod evaluation_runner;
mod file_size;
mod file_size_diff;
mod finding_id_stability;
mod format_config_and_text;
mod framework_profiles;
mod framework_profiles_php;
mod framework_profiles_python_dart;
mod framework_profiles_ts;
mod git_fixture;
mod go;
mod guard;
mod hazards;
mod impact;
mod init;
mod init_adopt;
#[cfg(unix)]
mod install;
mod install_windows;
mod invalid_manifest;
mod mcp;
mod mcp_cache;
mod npm_packages;
mod orphan_files;
mod package_filter;
mod planted_defects;
mod plugin_test;
mod plugins;
mod ratchet;
mod reference;
#[cfg(unix)]
mod release_verify;
mod rename_diff;
mod report;
mod report_schemas;
mod schema;
mod sdk;
mod sdk_diff_and_state_check;
mod shell;
mod sql;
mod state_check;
mod test_gap;
mod trace;
mod trend;
mod update;
