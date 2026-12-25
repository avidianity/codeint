use super::{
    PackageContext, ProfileDefinition, has_any_prefix, has_code_extension, no_fallback_imports,
    no_reference_ranges,
};

const ROUTE_EXPORTS: [&str; 3] = ["prerender", "getStaticPaths", "partial"];
const ENDPOINT_METHOD_EXPORTS: [&str; 10] = [
    "GET", "HEAD", "POST", "PUT", "DELETE", "CONNECT", "OPTIONS", "TRACE", "PATCH", "ALL",
];

pub(super) const PROFILE: ProfileDefinition = ProfileDefinition {
    name: "astro",
    parents: &[],
    detect,
    entry_points,
    generated_paths,
    reference_ranges: no_reference_ranges,
    fallback_import: no_fallback_imports,
    is_virtual_module,
};

fn is_config_file(rel: &str) -> bool {
    matches!(
        rel,
        "astro.config.mjs"
            | "astro.config.ts"
            | "astro.config.js"
            | "astro.config.cjs"
            | "astro.config.mts"
            | "astro.config.cts"
    )
}

fn is_app_convention_file(rel: &str) -> bool {
    matches!(
        rel,
        "src/middleware.ts"
            | "src/middleware.js"
            | "src/middleware/index.ts"
            | "src/middleware/index.js"
            | "src/content.config.ts"
            | "src/content.config.js"
            | "src/content.config.mjs"
            | "src/content/config.ts"
            | "src/content/config.js"
            | "src/content/config.mjs"
            | "src/actions/index.ts"
            | "src/actions/index.js"
    )
}

fn is_page_entry(rel: &str) -> bool {
    rel.starts_with("src/pages/")
        && has_code_extension(
            rel,
            &[
                "astro", "ts", "tsx", "js", "jsx", "mts", "cts", "mjs", "cjs",
            ],
        )
}

fn detect(ctx: &PackageContext<'_>) -> bool {
    if ctx.is_peer_only_dep_any("astro") {
        return false;
    }
    if ctx.has_matching_file(is_config_file) {
        return true;
    }
    ctx.has_runtime_or_dev_dep("astro")
        && (ctx.has_matching_file(is_page_entry) || ctx.has_any_extension(&["astro"]))
}

fn entry_points(ctx: &PackageContext<'_>) -> Vec<String> {
    if ctx.is_peer_only_dep_any("astro") {
        return Vec::new();
    }
    ctx.matching_files(|rel| {
        is_config_file(rel) || is_app_convention_file(rel) || is_page_entry(rel)
    })
}

fn generated_paths(ctx: &PackageContext<'_>) -> Vec<String> {
    ctx.matching_files(|rel| has_any_prefix(rel, &[".astro/", "dist/"]))
}

fn is_virtual_module(clean: &str) -> bool {
    clean
        .strip_prefix("astro:")
        .is_some_and(|rest| !rest.is_empty())
}

pub(super) fn read_exports(rel: &str) -> Vec<&'static str> {
    if is_page_entry(rel) {
        return if has_code_extension(rel, &["astro"]) {
            ROUTE_EXPORTS.to_vec()
        } else {
            [ROUTE_EXPORTS.as_slice(), &ENDPOINT_METHOD_EXPORTS].concat()
        };
    }
    if !is_app_convention_file(rel) {
        return Vec::new();
    }
    if rel.starts_with("src/middleware") {
        vec!["onRequest"]
    } else if rel.starts_with("src/actions/") {
        vec!["server"]
    } else {
        vec!["collections"]
    }
}
