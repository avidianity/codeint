use std::collections::HashSet;

use codeint_model::SourceChange;
use serde_json::Value;

const TEST_RUNNERS: [&str; 7] = [
    "vitest",
    "mocha",
    "chai",
    "jest",
    "@jest/globals",
    "@playwright/test",
    "bun",
];
const DEPENDENCY_SECTIONS: [&str; 4] = [
    "dependencies",
    "devDependencies",
    "peerDependencies",
    "optionalDependencies",
];
const RUNTIME_MODULES: [&str; 24] = [
    "assert",
    "async_hooks",
    "buffer",
    "child_process",
    "cluster",
    "crypto",
    "dns",
    "events",
    "fs",
    "http",
    "http2",
    "https",
    "module",
    "net",
    "os",
    "path",
    "perf_hooks",
    "querystring",
    "readline",
    "stream",
    "timers",
    "url",
    "util",
    "zlib",
];

pub(super) struct OutsidePackages {
    own: HashSet<String>,
    declared: HashSet<String>,
}

impl OutsidePackages {
    pub(super) fn read(change: &dyn SourceChange) -> OutsidePackages {
        let mut packages = OutsidePackages {
            own: HashSet::new(),
            declared: HashSet::new(),
        };
        let manifests = change.base_files().iter().filter(|path| {
            let path = path.as_str();
            path.rsplit('/').next() == Some("package.json") && !path.contains("node_modules/")
        });
        for path in manifests {
            let manifest = change
                .base_text(path)
                .and_then(|text| serde_json::from_str::<Value>(&text).ok());
            if let Some(manifest) = manifest {
                packages.add(&manifest);
            }
        }
        packages
    }

    fn add(&mut self, manifest: &Value) {
        self.own
            .extend(manifest["name"].as_str().map(str::to_owned));
        for section in DEPENDENCY_SECTIONS {
            for (name, version) in manifest[section].as_object().into_iter().flatten() {
                let is_local = version.as_str().is_some_and(|version| {
                    ["workspace:", "file:", "link:", "portal:"]
                        .iter()
                        .any(|prefix| version.starts_with(prefix))
                });
                if is_local {
                    self.own.insert(name.clone());
                } else {
                    self.declared.insert(name.clone());
                }
            }
        }
    }

    pub(super) fn provides(&self, specifier: &str) -> bool {
        if let Some((scheme, _)) = specifier.split_once(':') {
            return matches!(scheme, "node" | "bun" | "deno" | "cloudflare");
        }
        let segments = if specifier.starts_with('@') { 2 } else { 1 };
        let package = specifier
            .split('/')
            .take(segments)
            .collect::<Vec<_>>()
            .join("/");
        let name = package.as_str();
        !self.own.contains(name)
            && (self.declared.contains(name)
                || TEST_RUNNERS.contains(&name)
                || RUNTIME_MODULES.contains(&name))
    }
}
