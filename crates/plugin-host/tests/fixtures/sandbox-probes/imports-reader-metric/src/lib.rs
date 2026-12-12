#![no_std]

extern crate alloc;
extern crate probe_runtime;

use alloc::format;
use alloc::vec::Vec;

wit_bindgen::generate!({
    world: "metric-plugin",
    path: "../../../../wit-legacy",
});

use self::codeint::plugin::language::Resolution;
use exports::codeint::plugin::metric::{CodeModel, Finding, Guest, Measurement};

fn declares(imports: &[alloc::string::String], specifier: &str) -> bool {
    imports.iter().any(|declared| declared == specifier)
}

include!("plugin.rs");
