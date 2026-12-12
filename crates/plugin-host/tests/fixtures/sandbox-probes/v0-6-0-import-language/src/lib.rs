#![no_std]

extern crate alloc;
extern crate probe_runtime;

use alloc::format;
use alloc::string::{String, ToString};
use alloc::vec;
use alloc::vec::Vec;

wit_bindgen::generate!({
    world: "language-plugin",
    path: "../../../../wit-legacy-v0-6-0",
});

use exports::codeint::plugin::language::{
    DeclaredDep, FileModel, FrameworkProfileResult, FrameworkProfileSelection, Function, Guest,
    ImportEdge, ImportKind, ImportRequest, LowerError, Manifest, ReferenceRange,
    Resolution, SourceSet, Token, TokenKind, WorkspaceError,
};

fn import_edge(specifier: String, _package_wide: bool) -> ImportEdge {
    ImportEdge {
        specifier,
        kind: ImportKind::Unknown,
    }
}

include!("../../folder-import-language/src/plugin.rs");
