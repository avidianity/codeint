use super::{
    PackageContext, ProfileDefinition, ReadExports, has_any_prefix, has_code_extension,
    is_declaration_file, multi_prefix_alias_fallback, no_reference_ranges, no_virtual_modules,
    split_file_name,
};

const NEXT_CONFIG_FILES: [&str; 4] = [
    "next.config.js",
    "next.config.mjs",
    "next.config.cjs",
    "next.config.ts",
];
const APP_COMPONENT_STEMS: [&str; 14] = [
    "page",
    "layout",
    "template",
    "loading",
    "error",
    "global-error",
    "not-found",
    "forbidden",
    "unauthorized",
    "default",
    "icon",
    "apple-icon",
    "opengraph-image",
    "twitter-image",
];
const APP_DATA_STEMS: [&str; 4] = ["route", "sitemap", "robots", "manifest"];
const ROOT_SCRIPT_STEMS: [&str; 4] = [
    "middleware",
    "proxy",
    "instrumentation",
    "instrumentation-client",
];
const PACKAGE_OR_SRC_STEMS: [&str; 2] = ["instrumentation-client", "mdx-components"];
const JSX_EXTS: [&str; 4] = ["js", "jsx", "ts", "tsx"];
const SCRIPT_EXTS: [&str; 2] = ["js", "ts"];

pub(super) const PROFILE: ProfileDefinition = ProfileDefinition {
    name: "nextjs",
    parents: &["react"],
    detect,
    entry_points,
    generated_paths,
    reference_ranges: no_reference_ranges,
    fallback_import,
    is_virtual_module: no_virtual_modules,
};

fn strip_src_prefix(rel: &str) -> &str {
    rel.strip_prefix("src/").unwrap_or(rel)
}

fn is_app_router_entry(trimmed: &str) -> bool {
    if !trimmed.starts_with("app/") || is_declaration_file(trimmed) {
        return false;
    }
    let Some((stem, ext)) = split_file_name(trimmed) else {
        return false;
    };
    (APP_COMPONENT_STEMS.contains(&stem) && JSX_EXTS.contains(&ext))
        || (APP_DATA_STEMS.contains(&stem) && SCRIPT_EXTS.contains(&ext))
}

fn is_pages_router_entry(trimmed: &str) -> bool {
    trimmed.starts_with("pages/") && has_code_extension(trimmed, &JSX_EXTS)
}

fn root_convention_stem(trimmed: &str) -> Option<&str> {
    if trimmed.contains('/') || is_declaration_file(trimmed) {
        return None;
    }
    let (stem, ext) = split_file_name(trimmed)?;
    let is_convention = (ROOT_SCRIPT_STEMS.contains(&stem) && SCRIPT_EXTS.contains(&ext))
        || (stem == "mdx-components" && JSX_EXTS.contains(&ext));
    is_convention.then_some(stem)
}

fn has_router_marker(ctx: &PackageContext<'_>) -> bool {
    ctx.has_matching_file(|rel| {
        let trimmed = strip_src_prefix(rel);
        is_app_router_entry(trimmed) || is_pages_router_entry(trimmed)
    })
}

fn detect(ctx: &PackageContext<'_>) -> bool {
    if ctx.is_peer_only_dep("next") {
        return false;
    }
    if ctx.has_any_file(&NEXT_CONFIG_FILES) {
        return true;
    }
    ctx.has_runtime_dep("next") && has_router_marker(ctx)
}

fn entry_points(ctx: &PackageContext<'_>) -> Vec<String> {
    if ctx.is_peer_only_dep("next") {
        return Vec::new();
    }
    ctx.matching_files(|rel| {
        if NEXT_CONFIG_FILES.contains(&rel) {
            return true;
        }
        let trimmed = strip_src_prefix(rel);
        root_convention_stem(trimmed).is_some()
            || is_app_router_entry(trimmed)
            || is_pages_router_entry(trimmed)
    })
}

fn generated_paths(ctx: &PackageContext<'_>) -> Vec<String> {
    ctx.matching_files(|rel| rel == "next-env.d.ts" || has_any_prefix(rel, &[".next/", "out/"]))
}

fn fallback_import(specifier: &str) -> Vec<String> {
    multi_prefix_alias_fallback(specifier, &["@/", "~/"], &["./src/", "./"])
}

const METADATA_EXPORTS: [&str; 4] = [
    "metadata",
    "generateMetadata",
    "viewport",
    "generateViewport",
];
const SEGMENT_CONFIG_EXPORTS: [&str; 7] = [
    "dynamic",
    "dynamicParams",
    "revalidate",
    "fetchCache",
    "runtime",
    "preferredRegion",
    "maxDuration",
];
const PAGE_SEGMENT_EXPORTS: [&str; 4] = [
    "generateStaticParams",
    "instant",
    "prefetch",
    "ensureStatic",
];
const ROUTE_HANDLER_EXPORTS: [&str; 8] = [
    "GET",
    "HEAD",
    "POST",
    "PUT",
    "DELETE",
    "PATCH",
    "OPTIONS",
    "generateStaticParams",
];
const IMAGE_EXPORTS: [&str; 4] = ["alt", "size", "contentType", "generateImageMetadata"];
const PAGES_CONFIG_EXPORTS: [&str; 3] = ["config", "runtime", "maxDuration"];
const PAGES_DATA_EXPORTS: [&str; 3] = ["getStaticProps", "getStaticPaths", "getServerSideProps"];

pub(super) fn read_exports_of(ctx: &PackageContext<'_>) -> ReadExports {
    let has_router = |parent: &str| {
        ctx.has_matching_file(|rel| {
            rel.strip_prefix(parent)
                .is_some_and(|rel| has_any_prefix(rel, &["app/", "pages/"]))
        })
    };
    if !has_router("") && has_router("src/") {
        |rel| read_exports_beside_router(rel, "src/")
    } else {
        |rel| read_exports_beside_router(rel, "")
    }
}

fn read_exports_beside_router(rel: &str, router_parent: &str) -> Vec<&'static str> {
    if let Some(stem) = root_convention_stem(strip_src_prefix(rel))
        && PACKAGE_OR_SRC_STEMS.contains(&stem)
    {
        return root_convention_exports(stem);
    }
    let Some(routed) = rel.strip_prefix(router_parent) else {
        return Vec::new();
    };
    let Some((stem, _)) = split_file_name(routed) else {
        return Vec::new();
    };
    if is_app_router_entry(routed) || is_global_not_found(routed) {
        if is_in_private_folder(routed) {
            return Vec::new();
        }
        return app_router_exports(stem);
    }
    if is_pages_router_entry(routed) {
        return pages_router_exports(routed, stem);
    }
    root_convention_stem(routed)
        .map(root_convention_exports)
        .unwrap_or_default()
}

fn is_in_private_folder(routed: &str) -> bool {
    routed.split('/').any(|part| part.starts_with('_'))
}

fn is_global_not_found(trimmed: &str) -> bool {
    trimmed
        .strip_prefix("app/global-not-found.")
        .is_some_and(|ext| JSX_EXTS.contains(&ext))
}

fn app_router_exports(stem: &str) -> Vec<&'static str> {
    match stem {
        "page" | "layout" | "default" => [
            METADATA_EXPORTS.as_slice(),
            &SEGMENT_CONFIG_EXPORTS,
            &PAGE_SEGMENT_EXPORTS,
        ]
        .concat(),
        "not-found" | "global-not-found" | "forbidden" | "unauthorized" => {
            METADATA_EXPORTS.to_vec()
        }
        "route" => [ROUTE_HANDLER_EXPORTS.as_slice(), &SEGMENT_CONFIG_EXPORTS].concat(),
        "icon" | "apple-icon" | "opengraph-image" | "twitter-image" => {
            [IMAGE_EXPORTS.as_slice(), &SEGMENT_CONFIG_EXPORTS].concat()
        }
        "sitemap" => [&["generateSitemaps"], SEGMENT_CONFIG_EXPORTS.as_slice()].concat(),
        "robots" | "manifest" => SEGMENT_CONFIG_EXPORTS.to_vec(),
        _ => Vec::new(),
    }
}

fn pages_router_exports(trimmed: &str, stem: &str) -> Vec<&'static str> {
    if trimmed.starts_with("pages/api/") {
        return PAGES_CONFIG_EXPORTS.to_vec();
    }
    match stem {
        "_app" => vec!["reportWebVitals"],
        "_document" => Vec::new(),
        _ => [PAGES_DATA_EXPORTS, PAGES_CONFIG_EXPORTS].concat(),
    }
}

fn root_convention_exports(stem: &str) -> Vec<&'static str> {
    match stem {
        "proxy" => vec!["proxy", "config"],
        "middleware" => vec!["middleware", "config"],
        "instrumentation" => vec!["register", "onRequestError"],
        "instrumentation-client" => vec!["onRouterTransitionStart"],
        "mdx-components" => vec!["useMDXComponents"],
        _ => Vec::new(),
    }
}
