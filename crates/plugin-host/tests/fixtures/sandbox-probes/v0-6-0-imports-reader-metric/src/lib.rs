#![no_std]

extern crate alloc;
extern crate probe_runtime;

use alloc::format;
use alloc::vec::Vec;

wit_bindgen::generate!({
    world: "metric-plugin",
    path: "../../../../wit-legacy-v0-6-0",
});

use self::codeint::plugin::language::Resolution;
use exports::codeint::plugin::metric::{CodeModel, Finding, Guest, Measurement};

fn declares(imports: &[codeint::plugin::language::ImportEdge], specifier: &str) -> bool {
    imports.iter().any(|edge| edge.specifier == specifier)
}

include!("../../imports-reader-metric/src/plugin.rs");
