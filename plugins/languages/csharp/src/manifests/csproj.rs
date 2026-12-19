use codeint_model::language::{DepKind, WorkspaceError};
use codeint_model::path_file_name;
use codeint_model::scan::normalize_relative_path;

use super::xml::{XmlElement, parse_xml_root};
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

const NON_COMPILE_ASSET_TOKENS: &[&str] = &[
    "none",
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
    pub(crate) conditional: bool,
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

#[derive(Clone, Debug)]
pub(crate) enum CompileOp {
    Include {
        include: Vec<Vec<String>>,
        exclude: Vec<Vec<String>>,
        link: Option<String>,
    },
    Remove(Vec<Vec<String>>),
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
    pub(crate) enable_default_items: Option<bool>,
    pub(crate) enable_default_compile_items: Option<bool>,
    pub(crate) project_references: Vec<String>,
    pub(crate) package_ops: Vec<PackageOp>,
    pub(crate) framework_reference_ops: Vec<FrameworkRefOp>,
    pub(crate) compile_ops: Vec<CompileOp>,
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
    pub(crate) enable_default_compile_items: bool,
    pub(crate) project_references: Vec<String>,
    pub(crate) package_references: Vec<PackageRef>,
    pub(crate) framework_references: Vec<String>,
    pub(crate) compile_ops: Vec<CompileOp>,
}

impl CsprojProject {
    pub(crate) fn compiles_file(&self, path: &str) -> bool {
        if self.compile_ops.is_empty() {
            return self.enable_default_compile_items
                && super::path_in_dir(path, &self.package_root);
        }
        self.compile_path(path).is_some()
    }

    pub(crate) fn compile_path(&self, path: &str) -> Option<String> {
        let relative = strip_dir_prefix(path, &self.package_root);
        if self.compile_ops.is_empty() {
            return relative
                .filter(|_| self.enable_default_compile_items)
                .map(str::to_owned);
        }
        let target = relative.map_or_else(
            || relative_segments(&self.package_root, path),
            |value| value.split('/').collect(),
        );
        let mut result = relative
            .filter(|_| self.enable_default_compile_items)
            .map(str::to_owned);
        for op in &self.compile_ops {
            match op {
                CompileOp::Include {
                    include,
                    exclude,
                    link,
                } if !matches_any_glob(exclude, &target) => {
                    if let Some(pattern) = include
                        .iter()
                        .find(|pattern| msbuild_glob_matches(pattern, &target))
                    {
                        let file = path_file_name(path);
                        result = Some(match link {
                            Some(template) => linked_path(template, pattern, &target, file),
                            None => relative.unwrap_or(file).to_owned(),
                        });
                    }
                }
                CompileOp::Remove(patterns) if matches_any_glob(patterns, &target) => result = None,
                _ => {}
            }
        }
        result
    }
}

fn relative_segments<'a>(root: &str, path: &'a str) -> Vec<&'a str> {
    let common = root
        .split('/')
        .zip(path.split('/'))
        .take_while(|(a, b)| a.eq_ignore_ascii_case(b))
        .count();
    root.split('/')
        .skip(common)
        .map(|_| "..")
        .chain(path.split('/').skip(common))
        .collect()
}

fn linked_path(template: &str, pattern: &[String], target: &[&str], file: &str) -> String {
    let mut recursive = String::new();
    if let Some(start) = pattern.iter().position(|part| part == "**") {
        let end = target.len().saturating_sub(pattern.len() - start - 1);
        if let Some(parts) = target.get(start..end)
            && !parts.is_empty()
        {
            recursive = format!("{}/", parts.join("/"));
        }
    }
    let (name, extension) = file
        .rfind('.')
        .map_or((file, ""), |index| file.split_at(index));
    template
        .replace('\\', "/")
        .replace("%(RecursiveDir)", &recursive)
        .replace("%(Filename)", name)
        .replace("%(Extension)", extension)
}

pub(crate) fn parse_project_xml(
    path: &str,
    text: &str,
    kind_label: &str,
) -> Result<MsbuildFragment, WorkspaceError> {
    let root = parse_xml_root(path, text, kind_label, "Project")?;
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
    let root = parse_xml_root(path, text, "Directory.Packages.props", "Project")?;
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

#[derive(Default)]
struct MergedProjectState {
    sdks: Vec<String>,
    raw_root_namespace: Option<String>,
    raw_assembly_name: Option<String>,
    output_type: Option<String>,
    startup_object: Option<String>,
    explicit_is_test: Option<bool>,
    enable_default_items: Option<bool>,
    enable_default_compile_items: Option<bool>,
    project_references: Vec<String>,
    package_references: Vec<PackageRef>,
    framework_references: Vec<String>,
    compile_ops: Vec<CompileOp>,
}

impl MergedProjectState {
    fn merge_layer(&mut self, layer: &MsbuildFragment) {
        push_unique_ignore_case(&mut self.sdks, &layer.sdks);
        override_option(&mut self.raw_root_namespace, &layer.root_namespace);
        override_option(&mut self.raw_assembly_name, &layer.assembly_name);
        override_option(&mut self.output_type, &layer.output_type);
        override_option(&mut self.startup_object, &layer.startup_object);
        override_bool(&mut self.explicit_is_test, layer.is_test_project);
        override_bool(&mut self.enable_default_items, layer.enable_default_items);
        override_bool(
            &mut self.enable_default_compile_items,
            layer.enable_default_compile_items,
        );
        push_unique_ignore_case(&mut self.project_references, &layer.project_references);
        apply_package_ops(&layer.package_ops, &mut self.package_references);
        apply_framework_ref_ops(
            &layer.framework_reference_ops,
            &mut self.framework_references,
        );
        self.compile_ops.extend(layer.compile_ops.iter().cloned());
    }

    fn into_project(self, manifest_path: &str, package_root: String) -> CsprojProject {
        let project_name = csproj_stem(manifest_path);
        let assembly_name = self
            .raw_assembly_name
            .as_deref()
            .map(|raw| expand_msbuild_vars(raw, project_name, project_name))
            .filter(|value| !value.is_empty())
            .unwrap_or_else(|| project_name.to_owned());
        let root_namespace = self
            .raw_root_namespace
            .as_deref()
            .map(|raw| expand_msbuild_vars(raw, project_name, &assembly_name))
            .filter(|value| !value.is_empty())
            .unwrap_or_else(|| project_name.replace(' ', "_"));
        let is_test_project = self
            .explicit_is_test
            .unwrap_or_else(|| infer_is_test_project(&self.sdks, &self.package_references));
        let enable_default_compile_items = self.enable_default_items.unwrap_or(true)
            && self.enable_default_compile_items.unwrap_or(true);

        CsprojProject {
            manifest_path: manifest_path.to_owned(),
            package_root,
            root_namespace,
            sdks: self.sdks,
            output_type: self.output_type,
            startup_object: self.startup_object,
            is_test_project,
            enable_default_compile_items,
            project_references: self.project_references,
            package_references: self.package_references,
            framework_references: self.framework_references,
            compile_ops: self.compile_ops,
        }
    }
}

pub(crate) fn build_csproj_project(
    manifest_path: &str,
    csproj: &MsbuildFragment,
    inherited_props: &[&MsbuildFragment],
) -> CsprojProject {
    let mut state = MergedProjectState::default();
    for layer in inherited_props
        .iter()
        .copied()
        .chain(std::iter::once(csproj))
    {
        state.merge_layer(layer);
    }
    state.into_project(manifest_path, csproj.dir.clone())
}

fn push_unique_ignore_case(target: &mut Vec<String>, values: &[String]) {
    for value in values {
        if !target
            .iter()
            .any(|existing| existing.eq_ignore_ascii_case(value))
        {
            target.push(value.clone());
        }
    }
}

fn override_option(slot: &mut Option<String>, next: &Option<String>) {
    if let Some(value) = next {
        *slot = Some(value.clone());
    }
}

fn override_bool(slot: &mut Option<bool>, next: Option<bool>) {
    if let Some(value) = next {
        *slot = Some(value);
    }
}

fn has_mstest_sdk(sdks: &[String]) -> bool {
    sdks.iter()
        .any(|sdk| sdk.eq_ignore_ascii_case("MSTest.Sdk"))
}

fn is_test_framework_package(name: &str) -> bool {
    TEST_FRAMEWORK_PACKAGES
        .iter()
        .any(|test_pkg| name.eq_ignore_ascii_case(test_pkg))
}

fn infer_is_test_project(sdks: &[String], package_references: &[PackageRef]) -> bool {
    has_mstest_sdk(sdks)
        || package_references
            .iter()
            .any(|pkg| !pkg.conditional && is_test_framework_package(&pkg.name))
}

pub(crate) fn classify_package_ref(pkg: &PackageRef, is_test_project: bool) -> DepKind {
    if is_optional_package_ref(pkg) {
        DepKind::Optional
    } else if is_test_project || is_test_framework_package(&pkg.name) {
        DepKind::Dev
    } else {
        DepKind::Runtime
    }
}

pub(crate) fn is_optional_package_ref(pkg: &PackageRef) -> bool {
    pkg.conditional
        || has_asset_token(pkg.private_assets.as_deref(), "all")
        || has_asset_token(pkg.exclude_assets.as_deref(), "compile")
        || has_asset_token(pkg.exclude_assets.as_deref(), "all")
        || include_assets_excludes_compile(pkg.include_assets.as_deref())
        || is_known_optional_package(&pkg.name)
}

pub(crate) fn exports_compile_assets(pkg: &PackageRef) -> bool {
    !is_optional_package_ref(pkg) && !has_asset_token(pkg.private_assets.as_deref(), "compile")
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
            && !has_non_empty_condition(child)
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
    let group_is_conditional = has_non_empty_condition(group);
    for prop in &group.children {
        let value = prop.text.trim();
        if !value.is_empty() {
            apply_property(prop, value, group_is_conditional, out);
        }
    }
}

fn apply_property(
    prop: &XmlElement,
    value: &str,
    group_is_conditional: bool,
    out: &mut MsbuildFragment,
) {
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
        apply_unconditional_bool_property(
            prop,
            value,
            group_is_conditional,
            &mut out.is_test_project,
        );
    } else if local.eq_ignore_ascii_case("EnableDefaultItems") {
        apply_unconditional_bool_property(
            prop,
            value,
            group_is_conditional,
            &mut out.enable_default_items,
        );
    } else if local.eq_ignore_ascii_case("EnableDefaultCompileItems") {
        apply_unconditional_bool_property(
            prop,
            value,
            group_is_conditional,
            &mut out.enable_default_compile_items,
        );
    }
}

fn apply_unconditional_bool_property(
    prop: &XmlElement,
    value: &str,
    group_is_conditional: bool,
    target: &mut Option<bool>,
) {
    if !group_is_conditional
        && !has_non_empty_condition(prop)
        && let Some(flag) = parse_msbuild_bool(value)
    {
        *target = Some(flag);
    }
}

fn has_non_empty_condition(element: &XmlElement) -> bool {
    element
        .attr("Condition")
        .is_some_and(|value| !value.trim().is_empty())
}

fn parse_msbuild_bool(value: &str) -> Option<bool> {
    if value.eq_ignore_ascii_case("true") {
        Some(true)
    } else if value.eq_ignore_ascii_case("false") {
        Some(false)
    } else {
        None
    }
}

fn collect_items(group: &XmlElement, dir: &str, out: &mut MsbuildFragment) {
    let group_is_conditional = has_non_empty_condition(group);
    for item in &group.children {
        let local = item.local_name();
        if local.eq_ignore_ascii_case("ProjectReference") {
            collect_project_references(item, dir, &mut out.project_references);
        } else if local.eq_ignore_ascii_case("PackageReference") {
            collect_package_reference(item, group_is_conditional, &mut out.package_ops);
        } else if local.eq_ignore_ascii_case("FrameworkReference") {
            collect_framework_reference(
                item,
                group_is_conditional,
                &mut out.framework_reference_ops,
            );
        } else if local.eq_ignore_ascii_case("Compile") {
            collect_compile_item(item, dir, group_is_conditional, &mut out.compile_ops);
        }
    }
}

fn collect_project_references(item: &XmlElement, dir: &str, out: &mut Vec<String>) {
    let Some(raw) = item.attr("Include") else {
        return;
    };
    for entry in split_msbuild_list(raw) {
        let posix = entry.replace('\\', "/");
        if let Some(resolved) = normalize_relative_path(dir, &posix) {
            out.push(resolved);
        }
    }
}

fn collect_package_reference(
    item: &XmlElement,
    group_is_conditional: bool,
    out: &mut Vec<PackageOp>,
) {
    let conditional = group_is_conditional || has_non_empty_condition(item);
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
                conditional,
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
                conditional,
            }));
        }
    }
    if !conditional && let Some(raw) = item.attr("Remove") {
        for name in split_msbuild_list(raw) {
            out.push(PackageOp::Remove(name.to_owned()));
        }
    }
}

fn collect_framework_reference(
    item: &XmlElement,
    group_is_conditional: bool,
    out: &mut Vec<FrameworkRefOp>,
) {
    let conditional = group_is_conditional || has_non_empty_condition(item);
    if let Some(raw) = item.attr("Include") {
        for name in split_msbuild_list(raw) {
            out.push(FrameworkRefOp::Include(name.to_owned()));
        }
    }
    if !conditional && let Some(raw) = item.attr("Remove") {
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
                    existing.conditional &= pkg.conditional;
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

fn collect_compile_item(
    item: &XmlElement,
    dir: &str,
    group_is_conditional: bool,
    out: &mut Vec<CompileOp>,
) {
    let conditional = group_is_conditional || has_non_empty_condition(item);
    if let Some(raw) = item.attr("Include") {
        let include = parse_compile_patterns(raw, dir);
        if !include.is_empty() {
            let exclude = item
                .attr("Exclude")
                .map(|raw_exclude| parse_compile_patterns(raw_exclude, dir))
                .unwrap_or_default();
            out.push(CompileOp::Include {
                include,
                exclude,
                link: metadata_value(item, "Link"),
            });
        }
    }
    if !conditional && let Some(raw) = item.attr("Remove") {
        let remove = parse_compile_patterns(raw, dir);
        if !remove.is_empty() {
            out.push(CompileOp::Remove(remove));
        }
    }
}

fn parse_compile_patterns(raw: &str, dir: &str) -> Vec<Vec<String>> {
    split_msbuild_list(raw)
        .filter_map(|entry| normalize_compile_pattern(dir, entry))
        .collect()
}

fn matches_any_glob(patterns: &[Vec<String>], target_segments: &[&str]) -> bool {
    patterns
        .iter()
        .any(|pattern| msbuild_glob_matches(pattern, target_segments))
}

fn normalize_compile_pattern(dir: &str, raw: &str) -> Option<Vec<String>> {
    let posix = raw.replace('\\', "/");
    let raw_segments: Vec<&str> = posix
        .split('/')
        .filter(|segment| !segment.is_empty() && *segment != ".")
        .collect();
    if raw_segments.is_empty() {
        return None;
    }
    if !raw_segments.contains(&"..") {
        return Some(raw_segments.into_iter().map(str::to_owned).collect());
    }
    let resolved = normalize_relative_path(dir, &posix)?;
    let segments: Vec<String> = relative_segments(dir, &resolved)
        .into_iter()
        .filter(|segment| !segment.is_empty())
        .map(str::to_owned)
        .collect();
    (!segments.is_empty()).then_some(segments)
}

fn strip_dir_prefix<'a>(path: &'a str, dir: &str) -> Option<&'a str> {
    if dir.is_empty() {
        return Some(path);
    }
    if path.len() > dir.len()
        && path.as_bytes()[dir.len()] == b'/'
        && path[..dir.len()].eq_ignore_ascii_case(dir)
    {
        Some(&path[dir.len() + 1..])
    } else {
        None
    }
}

fn msbuild_glob_matches(pattern_segments: &[String], target_segments: &[&str]) -> bool {
    if target_segments.first() == Some(&"..")
        && pattern_segments.first().map(String::as_str) != Some("..")
    {
        return false;
    }
    let target_len = target_segments.len();
    let mut dp = vec![false; target_len + 1];
    dp[0] = true;
    for pattern in pattern_segments {
        if pattern == "**" {
            for idx in 1..=target_len {
                dp[idx] |= dp[idx - 1];
            }
        } else {
            for idx in (1..=target_len).rev() {
                dp[idx] =
                    dp[idx - 1] && segment_wildcard_matches(pattern, target_segments[idx - 1]);
            }
            dp[0] = false;
        }
    }
    dp[target_len]
}

fn segment_wildcard_matches(pattern: &str, text: &str) -> bool {
    let p: Vec<char> = pattern.chars().collect();
    let t: Vec<char> = text.chars().collect();
    let mut pi = 0usize;
    let mut ti = 0usize;
    let mut star: Option<(usize, usize)> = None;
    while ti < t.len() {
        if pi < p.len() && (p[pi] == '?' || p[pi].eq_ignore_ascii_case(&t[ti])) {
            pi += 1;
            ti += 1;
        } else if pi < p.len() && p[pi] == '*' {
            star = Some((pi, ti));
            pi += 1;
        } else if let Some((star_p, star_t)) = star {
            pi = star_p + 1;
            ti = star_t + 1;
            star = Some((star_p, ti));
        } else {
            return false;
        }
    }
    p[pi..].iter().all(|&ch| ch == '*')
}
