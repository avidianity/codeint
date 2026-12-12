#![no_std]

extern crate alloc;
extern crate probe_runtime;

use alloc::format;
use alloc::string::{String, ToString};
use alloc::vec;
use alloc::vec::Vec;

wit_bindgen::generate!({
    world: "language-plugin",
    path: "../../../../../../wit",
});

use exports::codeint::plugin::language::{
    DeclaredDep, FileModel, FrameworkProfileResult, FrameworkProfileSelection, Function, Guest,
    ImportEdge, ImportKind, ImportRequest, ImportScope, LowerError, Manifest, ReferenceRange,
    Resolution, SourceSet, Token, TokenKind, WorkspaceError,
};

fn import_edge(specifier: String, package_wide: bool) -> ImportEdge {
    let scope = if package_wide {
        ImportScope::Package
    } else {
        ImportScope::File
    };
    ImportEdge {
        specifier,
        kind: ImportKind::Unknown,
        scope,
    }
}

include!("plugin.rs");
