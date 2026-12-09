use codeint_model::language::{DepKind, WorkspaceError};
use codeint_model::path_file_name;
use codeint_model::scan::normalize_relative_path;

use super::xml::{XmlElement, parse_xml};
use super::{ends_with_ascii_ignore_case, parent_dir, starts_with_ascii_ignore_case};

const TEST_FRAMEWORK_PACKAGES: [&str; 8] = [
    "Microsoft.NET.Test.Sdk",
    "xunit",
    "xunit.v3",
    "xunit.core",
    "NUnit",
    "MSTest.TestFramework",
    "MSTest",
    "TUnit",
];

const KNOWN_OPTIONAL_EXACT: [&str; 25] = [
    "coverlet.collector",
    "coverlet.msbuild",
    "Microsoft.NET.Test.Sdk",
    "NUnit3TestAdapter",
    "MSTest.TestAdapter",
    "StyleCop.Analyzers",
    "Roslynator.Analyzers",
    "Roslynator.Formatting.Analyzers",
    "SonarAnalyzer.CSharp",
    "Meziantou.Analyzer",
    "AsyncFixer",
    "Microsoft.SourceLink.GitHub",
    "Microsoft.SourceLink.GitLab",
    "Microsoft.SourceLink.AzureRepos.Git",
    "Microsoft.SourceLink.Bitbucket.Git",
    "MinVer",
    "Nerdbank.GitVersioning",
    "PolySharp",
    "Nullable",
    "Microsoft.CodeAnalysis.NetAnalyzers",
    "Microsoft.CodeAnalysis.PublicApiAnalyzers",
    "Microsoft.VisualStudio.Threading.Analyzers",
    "xunit.analyzers",
    "NUnit.Analyzers",
    "MSTest.Analyzers",
];

const KNOWN_OPTIONAL_SUFFIXES: [&str; 5] = [
    ".Analyzers",
    ".Analyzer",
    ".TestAdapter",
    ".Build.Tasks",
    ".CodeAnalyzers",
];

const NON_COMPILE_ASSET_TOKENS: [&str; 7] = [
    "analyzers",
    "build",
    "buildTransitive",
    "buildMultitargeting",
    "contentFiles",
    "runtime",
    "native",
];

#[derive(Clone, Debug)]
pub(crate) struct PackageRef {
    pub(crate) name: String,
    pub(crate) private_assets: Option<String>,
    pub(crate) include_assets: Option<String>,
    pub(crate) exclude_assets: Option<String>,
}

#[derive(Clone, Debug)]
pub(crate) enum PackageOp {
    Include(PackageRef),
    Update(PackageRef),
    Remove(String),
}

#[derive(Clone, Debug)]
pub(crate) enum FrameworkRefOp {
    Include(String),
    Remove(String),
}

#[derive(Clone, Debug, Default)]
pub(crate) struct MsbuildFragment {
    pub(crate) dir: String,
    pub(crate) sdks: Vec<String>,
    pub(crate) root_namespace: Option<String>,
    pub(crate) assembly_name: Option<String>,
    pub(crate) output_type: Option<String>,
    pub(crate) startup_object: Option<String>,
    pub(crate) is_test_project: Option<bool>,
    pub(crate) project_references: Vec<String>,
    pub(crate) package_ops: Vec<PackageOp>,
    pub(crate) framework_reference_ops: Vec<FrameworkRefOp>,
}

#[derive(Clone, Debug)]
pub(crate) struct CsprojProject {
    pub(crate) manifest_path: String,
    pub(crate) package_root: String,
    pub(crate) root_namespace: String,
    pub(crate) sdks: Vec<String>,
    pub(crate) output_type: Option<String>,
    pub(crate) startup_object: Option<String>,
    pub(crate) is_test_project: bool,
    pub(crate) project_references: Vec<String>,
    pub(crate) package_references: Vec<PackageRef>,
    pub(crate) framework_references: Vec<String>,
}

pub(crate) fn parse_project_xml(
    path: &str,
    text: &str,
    kind_label: &str,
) -> Result<MsbuildFragment, WorkspaceError> {
    let root = parse_xml(text).map_err(|reason| WorkspaceError {
        path: path.to_owned(),
        message: format!("malformed {kind_label} XML: {reason}"),
    })?;
    if !root.local_name().eq_ignore_ascii_case("Project") {
        return Err(WorkspaceError {
            path: path.to_owned(),
            message: format!("malformed {kind_label} XML: expected <Project> root element"),
        });
    }
    let dir = parent_dir(path).to_owned();
    let mut fragment = MsbuildFragment {
        dir: dir.clone(),
        ..MsbuildFragment::default()
    };
    collect_sdks(&root, &mut fragment.sdks);
    for child in &root.children {
        if child.local_name().eq_ignore_ascii_case("PropertyGroup") {
            collect_properties(child, &mut fragment);
        } else if child.local_name().eq_ignore_ascii_case("ItemGroup") {
            collect_items(child, &dir, &mut fragment);
        }
    }
    Ok(fragment)
}

pub(crate) fn parse_packages_props(path: &str, text: &str) -> Result<Vec<String>, WorkspaceError> {
    let root = parse_xml(text).map_err(|reason| WorkspaceError {
        path: path.to_owned(),
        message: format!("malformed Directory.Packages.props XML: {reason}"),
    })?;
    if !root.local_name().eq_ignore_ascii_case("Project") {
        return Err(WorkspaceError {
            path: path.to_owned(),
            message: "malformed Directory.Packages.props XML: expected <Project> root element"
                .to_owned(),
        });
    }
    let mut names = Vec::new();
    for group in &root.children {
        if !group.local_name().eq_ignore_ascii_case("ItemGroup") {
            continue;
        }
        for item in &group.children {
            if item.local_name().eq_ignore_ascii_case("PackageVersion")
                && let Some(raw) = item.attr("Include")
            {
                for part in split_msbuild_list(raw) {
                    names.push(part.to_owned());
                }
            }
        }
    }
    Ok(names)
}

pub(crate) fn build_csproj_project(
    manifest_path: &str,
    csproj: &MsbuildFragment,
    inherited_props: &[&MsbuildFragment],
) -> CsprojProject {
    let mut sdks = Vec::new();
    let mut raw_root_namespace: Option<String> = None;
    let mut raw_assembly_name: Option<String> = None;
    let mut output_type: Option<String> = None;
    let mut startup_object: Option<String> = None;
    let mut explicit_is_test: Option<bool> = None;
    let mut project_references = Vec::new();
    let mut package_references: Vec<PackageRef> = Vec::new();
    let mut framework_references: Vec<String> = Vec::new();

    for layer in inherited_props
        .iter()
        .copied()
        .chain(std::iter::once(csproj))
    {
        for sdk in &layer.sdks {
            if !sdks
                .iter()
                .any(|existing: &String| existing.eq_ignore_ascii_case(sdk))
            {
                sdks.push(sdk.clone());
            }
        }
        if let Some(value) = &layer.root_namespace {
            raw_root_namespace = Some(value.clone());
        }
        if let Some(value) = &layer.assembly_name {
            raw_assembly_name = Some(value.clone());
        }
        if let Some(value) = &layer.output_type {
            output_type = Some(value.clone());
        }
        if let Some(value) = &layer.startup_object {
            startup_object = Some(value.clone());
        }
        if let Some(value) = layer.is_test_project {
            explicit_is_test = Some(value);
        }
        for proj_ref in &layer.project_references {
            if !project_references
                .iter()
                .any(|existing: &String| existing.eq_ignore_ascii_case(proj_ref))
            {
                project_references.push(proj_ref.clone());
            }
        }
        apply_package_ops(&layer.package_ops, &mut package_references);
        apply_framework_ref_ops(&layer.framework_reference_ops, &mut framework_references);
    }

    let project_name = csproj_stem(manifest_path);
    let assembly_name = raw_assembly_name
        .as_deref()
        .map(|raw| expand_msbuild_vars(raw, project_name, project_name))
        .filter(|value| !value.is_empty())
        .unwrap_or_else(|| project_name.to_owned());
    let root_namespace = raw_root_namespace
        .as_deref()
        .map(|raw| expand_msbuild_vars(raw, project_name, &assembly_name))
        .filter(|value| !value.is_empty())
        .unwrap_or_else(|| project_name.replace(' ', "_"));
    let is_test_project = explicit_is_test.unwrap_or_else(|| {
        sdks.iter()
            .any(|sdk| sdk.eq_ignore_ascii_case("MSTest.Sdk"))
            || package_references.iter().any(|pkg| {
                TEST_FRAMEWORK_PACKAGES
                    .iter()
                    .any(|test_pkg| pkg.name.eq_ignore_ascii_case(test_pkg))
            })
    });

    CsprojProject {
        manifest_path: manifest_path.to_owned(),
        package_root: csproj.dir.clone(),
        root_namespace,
        sdks,
        output_type,
        startup_object,
        is_test_project,
        project_references,
        package_references,
        framework_references,
    }
}

pub(crate) fn classify_package_ref(pkg: &PackageRef, is_test_project: bool) -> DepKind {
    if is_optional_package_ref(pkg) {
        DepKind::Optional
    } else if is_test_project {
        DepKind::Dev
    } else {
        DepKind::Runtime
    }
}

fn is_optional_package_ref(pkg: &PackageRef) -> bool {
    has_asset_token(pkg.private_assets.as_deref(), "all")
        || has_asset_token(pkg.exclude_assets.as_deref(), "compile")
        || has_asset_token(pkg.exclude_assets.as_deref(), "all")
        || include_assets_excludes_compile(pkg.include_assets.as_deref())
        || is_known_optional_package(&pkg.name)
}

fn has_asset_token(raw: Option<&str>, target: &str) -> bool {
    raw.is_some_and(|value| {
        split_msbuild_list(value).any(|token| token.eq_ignore_ascii_case(target))
    })
}

fn include_assets_excludes_compile(raw: Option<&str>) -> bool {
    let Some(value) = raw else {
        return false;
    };
    let tokens: Vec<&str> = split_msbuild_list(value).collect();
    if tokens.is_empty() {
        return false;
    }
    if tokens
        .iter()
        .any(|token| token.eq_ignore_ascii_case("compile") || token.eq_ignore_ascii_case("all"))
    {
        return false;
    }
    tokens.iter().any(|token| {
        NON_COMPILE_ASSET_TOKENS
            .iter()
            .any(|non_compile| token.eq_ignore_ascii_case(non_compile))
    })
}

fn is_known_optional_package(name: &str) -> bool {
    if KNOWN_OPTIONAL_EXACT
        .iter()
        .any(|known| name.eq_ignore_ascii_case(known))
    {
        return true;
    }
    if starts_with_ascii_ignore_case(name, "xunit.runner.") {
        return true;
    }
    KNOWN_OPTIONAL_SUFFIXES
        .iter()
        .any(|suffix| ends_with_ascii_ignore_case(name, suffix))
}

fn collect_sdks(root: &XmlElement, out: &mut Vec<String>) {
    if let Some(raw_sdk) = root.attr("Sdk") {
        for part in split_msbuild_list(raw_sdk) {
            push_sdk(part, out);
        }
    }
    for child in &root.children {
        if child.local_name().eq_ignore_ascii_case("Sdk")
            && let Some(name) = child.attr("Name")
        {
            push_sdk(name.trim(), out);
        }
    }
}

fn push_sdk(raw: &str, out: &mut Vec<String>) {
    let name = raw.split('/').next().unwrap_or(raw).trim();
    if !name.is_empty()
        && !out
            .iter()
            .any(|existing| existing.eq_ignore_ascii_case(name))
    {
        out.push(name.to_owned());
    }
}

fn collect_properties(group: &XmlElement, out: &mut MsbuildFragment) {
    for prop in &group.children {
        let value = prop.text.trim();
        if value.is_empty() {
            continue;
        }
        let local = prop.local_name();
        if local.eq_ignore_ascii_case("RootNamespace") {
            out.root_namespace = Some(value.to_owned());
        } else if local.eq_ignore_ascii_case("AssemblyName") {
            out.assembly_name = Some(value.to_owned());
        } else if local.eq_ignore_ascii_case("OutputType") {
            out.output_type = Some(value.to_owned());
        } else if local.eq_ignore_ascii_case("StartupObject") {
            out.startup_object = Some(value.to_owned());
        } else if local.eq_ignore_ascii_case("IsTestProject") {
            if value.eq_ignore_ascii_case("true") {
                out.is_test_project = Some(true);
            } else if value.eq_ignore_ascii_case("false") {
                out.is_test_project = Some(false);
            }
        }
    }
}

fn collect_items(group: &XmlElement, dir: &str, out: &mut MsbuildFragment) {
    for item in &group.children {
        let local = item.local_name();
        if local.eq_ignore_ascii_case("ProjectReference") {
            if let Some(raw) = item.attr("Include") {
                for entry in split_msbuild_list(raw) {
                    let posix = entry.replace('\\', "/");
                    if let Some(resolved) = normalize_relative_path(dir, &posix) {
                        out.project_references.push(resolved);
                    }
                }
            }
        } else if local.eq_ignore_ascii_case("PackageReference") {
            collect_package_reference(item, &mut out.package_ops);
        } else if local.eq_ignore_ascii_case("FrameworkReference") {
            collect_framework_reference(item, &mut out.framework_reference_ops);
        }
    }
}

fn collect_package_reference(item: &XmlElement, out: &mut Vec<PackageOp>) {
    let private_assets = metadata_value(item, "PrivateAssets");
    let include_assets = metadata_value(item, "IncludeAssets");
    let exclude_assets = metadata_value(item, "ExcludeAssets");
    if let Some(raw) = item.attr("Include") {
        for name in split_msbuild_list(raw) {
            out.push(PackageOp::Include(PackageRef {
                name: name.to_owned(),
                private_assets: private_assets.clone(),
                include_assets: include_assets.clone(),
                exclude_assets: exclude_assets.clone(),
            }));
        }
    }
    if let Some(raw) = item.attr("Update") {
        for name in split_msbuild_list(raw) {
            out.push(PackageOp::Update(PackageRef {
                name: name.to_owned(),
                private_assets: private_assets.clone(),
                include_assets: include_assets.clone(),
                exclude_assets: exclude_assets.clone(),
            }));
        }
    }
    if let Some(raw) = item.attr("Remove") {
        for name in split_msbuild_list(raw) {
            out.push(PackageOp::Remove(name.to_owned()));
        }
    }
}

fn collect_framework_reference(item: &XmlElement, out: &mut Vec<FrameworkRefOp>) {
    if let Some(raw) = item.attr("Include") {
        for name in split_msbuild_list(raw) {
            out.push(FrameworkRefOp::Include(name.to_owned()));
        }
    }
    if let Some(raw) = item.attr("Remove") {
        for name in split_msbuild_list(raw) {
            out.push(FrameworkRefOp::Remove(name.to_owned()));
        }
    }
}

fn apply_framework_ref_ops(ops: &[FrameworkRefOp], target: &mut Vec<String>) {
    for op in ops {
        match op {
            FrameworkRefOp::Include(name) => {
                if !target
                    .iter()
                    .any(|existing| existing.eq_ignore_ascii_case(name))
                {
                    target.push(name.clone());
                }
            }
            FrameworkRefOp::Remove(name) => {
                target.retain(|existing| !existing.eq_ignore_ascii_case(name));
            }
        }
    }
}

fn metadata_value(item: &XmlElement, key: &str) -> Option<String> {
    item.child_text(key)
        .or_else(|| {
            item.attr(key)
                .map(str::trim)
                .filter(|value| !value.is_empty())
        })
        .map(str::to_owned)
}

fn apply_package_ops(ops: &[PackageOp], target: &mut Vec<PackageRef>) {
    for op in ops {
        match op {
            PackageOp::Include(pkg) => {
                if let Some(existing) = target
                    .iter_mut()
                    .find(|entry| entry.name.eq_ignore_ascii_case(&pkg.name))
                {
                    merge_package_metadata(existing, pkg);
                } else {
                    target.push(pkg.clone());
                }
            }
            PackageOp::Update(pkg) => {
                if let Some(existing) = target
                    .iter_mut()
                    .find(|entry| entry.name.eq_ignore_ascii_case(&pkg.name))
                {
                    merge_package_metadata(existing, pkg);
                }
            }
            PackageOp::Remove(name) => {
                target.retain(|entry| !entry.name.eq_ignore_ascii_case(name));
            }
        }
    }
}

fn merge_package_metadata(existing: &mut PackageRef, update: &PackageRef) {
    if update.private_assets.is_some() {
        existing.private_assets.clone_from(&update.private_assets);
    }
    if update.include_assets.is_some() {
        existing.include_assets.clone_from(&update.include_assets);
    }
    if update.exclude_assets.is_some() {
        existing.exclude_assets.clone_from(&update.exclude_assets);
    }
}

fn csproj_stem(manifest_path: &str) -> &str {
    let file_name = path_file_name(manifest_path);
    let len = file_name.len();
    if len > 7 && file_name[len - 7..].eq_ignore_ascii_case(".csproj") {
        &file_name[..len - 7]
    } else {
        file_name
    }
}

fn expand_msbuild_vars(raw: &str, project_name: &str, assembly_name: &str) -> String {
    let mut out = String::with_capacity(raw.len());
    let mut rest = raw;
    while let Some(start) = rest.find("$(") {
        out.push_str(&rest[..start]);
        let after = &rest[start + 2..];
        let Some(end) = after.find(')') else {
            out.push_str(&rest[start..]);
            return out.trim().to_owned();
        };
        let var_name = after[..end].trim();
        if var_name.eq_ignore_ascii_case("MSBuildProjectName") {
            out.push_str(project_name);
        } else if var_name.eq_ignore_ascii_case("AssemblyName") {
            out.push_str(assembly_name);
        } else {
            out.push_str(&rest[start..start + 2 + end + 1]);
        }
        rest = &after[end + 1..];
    }
    out.push_str(rest);
    out.trim().to_owned()
}

fn split_msbuild_list(raw: &str) -> impl Iterator<Item = &str> {
    raw.split(';')
        .map(str::trim)
        .filter(|part| !part.is_empty())
}
