use std::collections::{BTreeMap, BTreeSet, HashMap, HashSet};

use codeint_model::{
    ClassDecl, CodeModel, EnumDecl, FileExports, ImportedNames, MemberKind, MemberVisibility,
    Metric, ReExportEdge, ReExportKind, RepoPath, SourceSet, token_text_hash,
};

use crate::finding_id::{FindingContext, FindingId, FindingIds};
use crate::orphan_files::active_packages_of;
use crate::unused_exports::{
    ExportReachability, build_export_reachability, collect_local_export_names,
    live_production_file_exports, match_default_keep_tag, merge_measured_findings,
    package_root_str, ratio_of,
};

const STANDARD_PROTOCOL_MEMBERS: [&str; 9] = [
    "toString",
    "valueOf",
    "toJSON",
    "toLocaleString",
    "connectedCallback",
    "disconnectedCallback",
    "adoptedCallback",
    "attributeChangedCallback",
    "observedAttributes",
];

const REACT_LIFECYCLE_MEMBERS: [&str; 21] = [
    "render",
    "componentDidMount",
    "componentDidUpdate",
    "componentWillUnmount",
    "shouldComponentUpdate",
    "getSnapshotBeforeUpdate",
    "componentDidCatch",
    "getDerivedStateFromProps",
    "getDerivedStateFromError",
    "UNSAFE_componentWillMount",
    "UNSAFE_componentWillReceiveProps",
    "UNSAFE_componentWillUpdate",
    "componentWillMount",
    "componentWillReceiveProps",
    "componentWillUpdate",
    "contextType",
    "defaultProps",
    "displayName",
    "propTypes",
    "childContextTypes",
    "getChildContext",
];

const ANGULAR_LIFECYCLE_MEMBERS: [&str; 22] = [
    "ngOnChanges",
    "ngOnInit",
    "ngDoCheck",
    "ngAfterContentInit",
    "ngAfterContentChecked",
    "ngAfterViewInit",
    "ngAfterViewChecked",
    "ngOnDestroy",
    "canActivate",
    "canActivateChild",
    "canDeactivate",
    "canLoad",
    "canMatch",
    "resolve",
    "intercept",
    "transform",
    "validate",
    "registerOnValidatorChange",
    "writeValue",
    "registerOnChange",
    "registerOnTouched",
    "setDisabledState",
];

const VUE_LIFECYCLE_MEMBERS: [&str; 27] = [
    "beforeCreate",
    "created",
    "beforeMount",
    "mounted",
    "beforeUpdate",
    "updated",
    "beforeUnmount",
    "unmounted",
    "beforeDestroy",
    "destroyed",
    "activated",
    "deactivated",
    "errorCaptured",
    "renderTracked",
    "renderTriggered",
    "serverPrefetch",
    "beforeRouteEnter",
    "beforeRouteUpdate",
    "beforeRouteLeave",
    "setup",
    "render",
    "data",
    "computed",
    "methods",
    "watch",
    "props",
    "emits",
];

const NESTJS_LIFECYCLE_MEMBERS: [&str; 20] = [
    "onModuleInit",
    "onModuleDestroy",
    "onApplicationBootstrap",
    "onApplicationShutdown",
    "beforeApplicationShutdown",
    "canActivate",
    "intercept",
    "transform",
    "use",
    "catch",
    "configure",
    "create",
    "createGqlOptions",
    "createTypeOrmOptions",
    "createMongooseOptions",
    "createJwtOptions",
    "validate",
    "handleConnection",
    "handleDisconnect",
    "afterInit",
];

pub trait UnusedMembersPolicy {
    fn ignore_decorators(&self) -> bool;
    fn keep_tag(&self, tags: &[String]) -> Option<String>;
    fn is_ignored(&self, path: &RepoPath, owner: &str, member: &str) -> bool;
    fn is_used_class_member(
        &self,
        extends: Option<&str>,
        implements: &[String],
        member: &str,
    ) -> bool;
    fn is_public_package(&self, package_root: &str) -> bool;
    fn active_framework_profiles(&self, package_root: &str) -> Vec<String>;
}

#[derive(Clone, Copy, Debug, Default)]
pub struct DefaultUnusedMembersPolicy;

impl UnusedMembersPolicy for DefaultUnusedMembersPolicy {
    fn ignore_decorators(&self) -> bool {
        true
    }

    fn keep_tag(&self, tags: &[String]) -> Option<String> {
        match_default_keep_tag(tags)
    }

    fn is_ignored(&self, _path: &RepoPath, _owner: &str, _member: &str) -> bool {
        false
    }

    fn is_used_class_member(
        &self,
        _extends: Option<&str>,
        _implements: &[String],
        _member: &str,
    ) -> bool {
        false
    }

    fn is_public_package(&self, _package_root: &str) -> bool {
        false
    }

    fn active_framework_profiles(&self, _package_root: &str) -> Vec<String> {
        Vec::new()
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct UnusedMemberFinding {
    pub id: FindingId,
    pub context: FindingContext,
    pub path: RepoPath,
    pub line: u32,
    pub owner: String,
    pub member: String,
    pub kind: MemberKind,
    pub message: String,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct UnusedMembers {
    evaluated_members: usize,
    findings: Vec<UnusedMemberFinding>,
}

#[derive(Clone, Default)]
struct EnumUsage {
    members: BTreeSet<String>,
    escapes: bool,
}

impl EnumUsage {
    fn merge_from(&mut self, members: &[String], escapes: bool) -> bool {
        let mut changed = false;
        if escapes && !self.escapes {
            self.escapes = true;
            changed = true;
        }
        for member in members {
            changed |= self.members.insert(member.clone());
        }
        changed
    }

    fn merge_usage(&mut self, other: &EnumUsage) -> bool {
        let mut changed = false;
        if other.escapes && !self.escapes {
            self.escapes = true;
            changed = true;
        }
        for member in &other.members {
            changed |= self.members.insert(member.clone());
        }
        changed
    }
}

struct MemberPropagationState {
    all_public: Vec<bool>,
    non_default_public: Vec<bool>,
    named_public: Vec<HashSet<String>>,
    enum_usages: Vec<BTreeMap<String, EnumUsage>>,
}

impl MemberPropagationState {
    fn new(count: usize) -> Self {
        Self {
            all_public: vec![false; count],
            non_default_public: vec![false; count],
            named_public: vec![HashSet::new(); count],
            enum_usages: vec![BTreeMap::new(); count],
        }
    }

    fn is_symbol_public(&self, idx: usize, name: &str) -> bool {
        self.all_public[idx]
            || (name != "default" && self.non_default_public[idx])
            || self.named_public[idx].contains(name)
    }
}

impl UnusedMembers {
    pub fn ratio(&self) -> f64 {
        ratio_of(self.findings.len(), self.evaluated_members)
    }

    pub fn evaluated_members(&self) -> usize {
        self.evaluated_members
    }

    pub fn findings(&self) -> &[UnusedMemberFinding] {
        &self.findings
    }

    pub fn enum_member_count(&self) -> usize {
        self.findings
            .iter()
            .filter(|finding| finding.kind.is_enum_member())
            .count()
    }

    pub fn class_member_count(&self) -> usize {
        self.findings.len() - self.enum_member_count()
    }

    pub fn measure_filtered(
        model: &CodeModel,
        entry_points: &[RepoPath],
        explicit_entry_points: &[RepoPath],
        policy: &dyn UnusedMembersPolicy,
        include_in_report: impl Fn(&RepoPath) -> bool,
    ) -> Option<UnusedMembers> {
        let reach = build_export_reachability(model, entry_points, explicit_entry_points)?;
        let active_packages = active_packages_of(model, &reach.live);
        let global_accessed_members =
            collect_global_accessed_members(model, &reach.live, &reach.source_sets);
        let state = propagate_member_state(model, &reach, policy);
        let (evaluated_members, pending) = collect_repo_unused_members(
            model,
            &reach,
            active_packages.as_ref(),
            &include_in_report,
            &state,
            &global_accessed_members,
            policy,
        );
        (evaluated_members > 0).then(|| UnusedMembers {
            evaluated_members,
            findings: assign_finding_ids(pending),
        })
    }

    pub fn measure(
        model: &CodeModel,
        entry_points: &[RepoPath],
        explicit_entry_points: &[RepoPath],
        policy: &dyn UnusedMembersPolicy,
    ) -> Option<UnusedMembers> {
        UnusedMembers::measure_filtered(model, entry_points, explicit_entry_points, policy, |_| {
            true
        })
    }

    pub fn merge(measurements: impl IntoIterator<Item = UnusedMembers>) -> Option<UnusedMembers> {
        let (evaluated_members, mut findings) =
            merge_measured_findings(measurements, |item| (item.evaluated_members, item.findings))?;
        sort_and_dedup_member_findings(&mut findings);
        Some(UnusedMembers {
            evaluated_members,
            findings,
        })
    }
}

fn collect_global_accessed_members<'a>(
    model: &'a CodeModel,
    live: &'a [bool],
    source_sets: &'a [SourceSet],
) -> HashSet<&'a str> {
    let mut accessed = HashSet::new();
    for (_, _, fe) in live_production_file_exports(model, live, source_sets) {
        for member in &fe.accessed_members {
            accessed.insert(member.as_str());
        }
    }
    accessed
}

type PendingUnusedMember = (RepoPath, u32, String, String, MemberKind);

fn collect_repo_unused_members(
    model: &CodeModel,
    reach: &ExportReachability<'_>,
    active_packages: Option<&HashSet<codeint_model::Package<'_>>>,
    include_in_report: &impl Fn(&RepoPath) -> bool,
    state: &MemberPropagationState,
    global_accessed_members: &HashSet<&str>,
    policy: &dyn UnusedMembersPolicy,
) -> (usize, Vec<PendingUnusedMember>) {
    let mut evaluated_members = 0usize;
    let mut pending = Vec::new();
    for (index, path, fe) in reach.evaluated_file_exports(model, active_packages, include_in_report)
    {
        let pkg_root = package_root_str(model.package_of_file(path));
        let active_profiles = policy.active_framework_profiles(pkg_root);
        let eval_ctx = ClassEvalContext {
            file_exports: fe,
            state,
            global_accessed_members,
            active_profiles: &active_profiles,
            policy,
        };
        evaluated_members += collect_file_unused_members(index, path, &eval_ctx, &mut pending);
    }
    (evaluated_members, pending)
}

fn collect_file_unused_members(
    index: usize,
    path: &RepoPath,
    eval_ctx: &ClassEvalContext<'_>,
    pending: &mut Vec<(RepoPath, u32, String, String, MemberKind)>,
) -> usize {
    let mut count = 0usize;
    for enum_decl in &eval_ctx.file_exports.enums {
        count += collect_unused_enum_members(
            index,
            path,
            enum_decl,
            eval_ctx.file_exports,
            eval_ctx.state,
            eval_ctx.policy,
            pending,
        );
    }
    for class_decl in &eval_ctx.file_exports.classes {
        count += collect_unused_class_members(index, path, class_decl, eval_ctx, pending);
    }
    count
}

fn sort_and_dedup_member_findings(findings: &mut Vec<UnusedMemberFinding>) {
    findings.sort_by(|left, right| {
        (&left.path, &left.owner, &left.member, left.kind, left.line).cmp(&(
            &right.path,
            &right.owner,
            &right.member,
            right.kind,
            right.line,
        ))
    });
    findings.dedup_by(|left, right| {
        left.path == right.path
            && left.owner == right.owner
            && left.member == right.member
            && left.kind == right.kind
    });
}

fn exported_names_for<'a>(fe: &'a FileExports, local_name: &'a str) -> Vec<&'a str> {
    let mut names = vec![local_name];
    for (exported, local) in &fe.export_aliases {
        if local == local_name && exported != local_name {
            names.push(exported.as_str());
        }
    }
    names
}

fn collect_unused_enum_members(
    index: usize,
    path: &RepoPath,
    enum_decl: &EnumDecl,
    file_exports: &FileExports,
    state: &MemberPropagationState,
    policy: &dyn UnusedMembersPolicy,
    pending: &mut Vec<(RepoPath, u32, String, String, MemberKind)>,
) -> usize {
    let names = exported_names_for(file_exports, &enum_decl.name);
    let usages: Vec<&EnumUsage> = names
        .iter()
        .filter_map(|name| state.enum_usages[index].get(*name))
        .collect();
    let is_public = names.iter().any(|name| state.is_symbol_public(index, name));
    let enum_exposed = (enum_decl.exported && is_public)
        || policy.keep_tag(&enum_decl.tags).is_some()
        || usages.iter().any(|item| item.escapes);
    for member in &enum_decl.members {
        let kept = enum_exposed
            || policy.keep_tag(&member.tags).is_some()
            || policy.is_ignored(path, &enum_decl.name, &member.name)
            || usages
                .iter()
                .any(|item| item.members.contains(&member.name));
        if !kept {
            pending.push((
                path.clone(),
                member.line,
                enum_decl.name.clone(),
                member.name.clone(),
                MemberKind::EnumMember,
            ));
        }
    }
    enum_decl.members.len()
}

struct ClassEvalContext<'a> {
    file_exports: &'a FileExports,
    state: &'a MemberPropagationState,
    global_accessed_members: &'a HashSet<&'a str>,
    active_profiles: &'a [String],
    policy: &'a dyn UnusedMembersPolicy,
}

fn collect_unused_class_members(
    index: usize,
    path: &RepoPath,
    class_decl: &ClassDecl,
    ctx: &ClassEvalContext<'_>,
    pending: &mut Vec<(RepoPath, u32, String, String, MemberKind)>,
) -> usize {
    let is_public = exported_names_for(ctx.file_exports, &class_decl.name)
        .into_iter()
        .any(|name| ctx.state.is_symbol_public(index, name));
    let class_exposed =
        (class_decl.exported && is_public) || ctx.policy.keep_tag(&class_decl.tags).is_some();
    for member in &class_decl.members {
        if !is_class_member_kept(path, class_decl, member, class_exposed, ctx) {
            pending.push((
                path.clone(),
                member.line,
                class_decl.name.clone(),
                member.name.clone(),
                member.kind,
            ));
        }
    }
    class_decl.members.len()
}

fn is_class_member_kept(
    path: &RepoPath,
    class_decl: &ClassDecl,
    member: &codeint_model::ClassMemberDecl,
    class_exposed: bool,
    ctx: &ClassEvalContext<'_>,
) -> bool {
    let accessed = match member.visibility {
        MemberVisibility::Private => ctx.file_exports.accessed_members.contains(&member.name),
        MemberVisibility::Public | MemberVisibility::Protected => {
            ctx.global_accessed_members.contains(member.name.as_str())
        }
    };
    if accessed || (class_exposed && member.visibility != MemberVisibility::Private) {
        return true;
    }
    is_class_member_exempt(path, class_decl, member, ctx)
}

fn is_class_member_exempt(
    path: &RepoPath,
    class_decl: &ClassDecl,
    member: &codeint_model::ClassMemberDecl,
    ctx: &ClassEvalContext<'_>,
) -> bool {
    (member.has_decorator && ctx.policy.ignore_decorators())
        || ctx.policy.keep_tag(&member.tags).is_some()
        || ctx.policy.is_ignored(path, &class_decl.name, &member.name)
        || is_standard_protocol_member(&member.name)
        || is_framework_lifecycle_member(ctx.active_profiles, &member.name)
        || ctx.policy.is_used_class_member(
            class_decl.extends.as_deref(),
            &class_decl.implements,
            &member.name,
        )
}

fn is_standard_protocol_member(name: &str) -> bool {
    STANDARD_PROTOCOL_MEMBERS.contains(&name)
}

fn is_framework_lifecycle_member(active_profiles: &[String], name: &str) -> bool {
    active_profiles
        .iter()
        .any(|profile| match profile.as_str() {
            "react" | "nextjs" => REACT_LIFECYCLE_MEMBERS.contains(&name),
            "angular" => ANGULAR_LIFECYCLE_MEMBERS.contains(&name),
            "vue2" | "vue3" | "nuxt" => VUE_LIFECYCLE_MEMBERS.contains(&name),
            "nestjs" => NESTJS_LIFECYCLE_MEMBERS.contains(&name),
            _ => false,
        })
}

fn propagate_member_state(
    model: &CodeModel,
    reach: &ExportReachability<'_>,
    policy: &dyn UnusedMembersPolicy,
) -> MemberPropagationState {
    let mut state = MemberPropagationState::new(model.files.len());
    let local_export_names = collect_local_export_names(model);
    let re_export_ctx = ReExportContext {
        index_of: &reach.index_of,
        source_sets: &reach.source_sets,
        resolutions: &reach.resolutions,
        policy,
    };
    seed_member_state(model, &reach.roots, &reach.live, &re_export_ctx, &mut state);
    while run_member_re_export_pass(
        model,
        &reach.live,
        &local_export_names,
        &re_export_ctx,
        &mut state,
    ) {}
    state
}

fn seed_member_state(
    model: &CodeModel,
    roots: &BTreeSet<usize>,
    live: &[bool],
    ctx: &ReExportContext<'_>,
    state: &mut MemberPropagationState,
) {
    for (index, file) in model.files.iter().enumerate() {
        if !live[index] || ctx.source_sets[index] != SourceSet::Production {
            continue;
        }
        let pkg_root = package_root_str(model.package_of_file(&file.path));
        if roots.contains(&index) || ctx.policy.is_public_package(pkg_root) {
            state.all_public[index] = true;
        }
        let Some(fe) = model.file_exports.get(&file.path) else {
            continue;
        };
        seed_file_usages(index, &file.path, fe, ctx, state);
    }
}

fn seed_file_usages(
    index: usize,
    path: &RepoPath,
    fe: &FileExports,
    ctx: &ReExportContext<'_>,
    state: &mut MemberPropagationState,
) {
    for (name, usage) in &fe.local_symbol_usages {
        state.enum_usages[index]
            .entry(name.clone())
            .or_default()
            .merge_from(&usage.members, usage.escapes);
    }
    for imp_usage in &fe.imported_symbol_usages {
        for target_idx in resolved_production_targets(
            path,
            &imp_usage.specifier,
            ctx.index_of,
            ctx.source_sets,
            ctx.resolutions,
        ) {
            state.enum_usages[target_idx]
                .entry(imp_usage.imported_name.clone())
                .or_default()
                .merge_from(&imp_usage.members, imp_usage.escapes);
        }
    }
    seed_escaping_imports(path, fe, ctx, state);
}

fn seed_escaping_imports(
    path: &RepoPath,
    fe: &FileExports,
    ctx: &ReExportContext<'_>,
    state: &mut MemberPropagationState,
) {
    for sym_import in &fe.symbol_imports {
        let escapes_all = matches!(
            &sym_import.names,
            ImportedNames::All | ImportedNames::Namespace { escapes: true, .. }
        );
        if escapes_all {
            for target_idx in resolved_production_targets(
                path,
                &sym_import.specifier,
                ctx.index_of,
                ctx.source_sets,
                ctx.resolutions,
            ) {
                state.all_public[target_idx] = true;
            }
        }
    }
}

fn run_member_re_export_pass(
    model: &CodeModel,
    live: &[bool],
    local_export_names: &[HashSet<&str>],
    ctx: &ReExportContext<'_>,
    state: &mut MemberPropagationState,
) -> bool {
    let mut changed = false;
    for (index, path, fe) in live_production_file_exports(model, live, ctx.source_sets) {
        for re_export in &fe.re_exports {
            changed |= propagate_re_export(
                index,
                path,
                re_export,
                &local_export_names[index],
                ctx,
                state,
            );
        }
    }
    changed
}

struct ReExportContext<'a> {
    index_of: &'a HashMap<&'a RepoPath, usize>,
    source_sets: &'a [SourceSet],
    resolutions: &'a BTreeMap<(RepoPath, String), Vec<RepoPath>>,
    policy: &'a dyn UnusedMembersPolicy,
}

fn propagate_re_export(
    barrel_idx: usize,
    barrel_path: &RepoPath,
    re_export: &ReExportEdge,
    barrel_local_exports: &HashSet<&str>,
    ctx: &ReExportContext<'_>,
    state: &mut MemberPropagationState,
) -> bool {
    let targets = resolved_production_targets(
        barrel_path,
        &re_export.specifier,
        ctx.index_of,
        ctx.source_sets,
        ctx.resolutions,
    );
    let tag_kept = ctx.policy.keep_tag(&re_export.tags).is_some();
    let mut changed = false;
    for target_idx in targets {
        changed |= match &re_export.kind {
            ReExportKind::Named {
                source_name,
                exported_name,
                ..
            } => propagate_named_re_export(
                barrel_idx,
                target_idx,
                source_name,
                exported_name,
                tag_kept,
                state,
            ),
            ReExportKind::All { .. } => propagate_all_re_export(
                barrel_idx,
                target_idx,
                barrel_local_exports,
                tag_kept,
                state,
            ),
            ReExportKind::Namespace { exported_name, .. } => propagate_namespace_re_export(
                barrel_idx,
                target_idx,
                exported_name,
                tag_kept,
                state,
            ),
        };
    }
    changed
}

fn propagate_named_re_export(
    barrel_idx: usize,
    target_idx: usize,
    source_name: &str,
    exported_name: &str,
    tag_kept: bool,
    state: &mut MemberPropagationState,
) -> bool {
    let mut changed = false;
    if tag_kept || state.is_symbol_public(barrel_idx, exported_name) {
        changed |= state.named_public[target_idx].insert(source_name.to_owned());
    }
    if let Some(usage) = state.enum_usages[barrel_idx].get(exported_name).cloned() {
        changed |= state.enum_usages[target_idx]
            .entry(source_name.to_owned())
            .or_default()
            .merge_usage(&usage);
    }
    changed
}

fn propagate_all_re_export(
    barrel_idx: usize,
    target_idx: usize,
    barrel_local_exports: &HashSet<&str>,
    tag_kept: bool,
    state: &mut MemberPropagationState,
) -> bool {
    let mut changed = false;
    let barrel_public =
        tag_kept || state.all_public[barrel_idx] || state.non_default_public[barrel_idx];
    if barrel_public && !state.non_default_public[target_idx] {
        state.non_default_public[target_idx] = true;
        changed = true;
    }
    let barrel_named: Vec<String> = state.named_public[barrel_idx]
        .iter()
        .filter(|name| name.as_str() != "default" && !barrel_local_exports.contains(name.as_str()))
        .cloned()
        .collect();
    for name in barrel_named {
        changed |= state.named_public[target_idx].insert(name);
    }
    let barrel_usages: Vec<(String, EnumUsage)> = state.enum_usages[barrel_idx]
        .iter()
        .filter(|(name, _)| {
            name.as_str() != "default" && !barrel_local_exports.contains(name.as_str())
        })
        .map(|(name, usage)| (name.clone(), usage.clone()))
        .collect();
    for (name, usage) in barrel_usages {
        changed |= state.enum_usages[target_idx]
            .entry(name)
            .or_default()
            .merge_usage(&usage);
    }
    changed
}

fn propagate_namespace_re_export(
    barrel_idx: usize,
    target_idx: usize,
    exported_name: &str,
    tag_kept: bool,
    state: &mut MemberPropagationState,
) -> bool {
    if (tag_kept || state.is_symbol_public(barrel_idx, exported_name))
        && !state.all_public[target_idx]
    {
        state.all_public[target_idx] = true;
        return true;
    }
    false
}

fn resolved_production_targets(
    importer: &RepoPath,
    specifier: &str,
    index_of: &HashMap<&RepoPath, usize>,
    source_sets: &[SourceSet],
    resolutions: &BTreeMap<(RepoPath, String), Vec<RepoPath>>,
) -> Vec<usize> {
    let Some(targets) = resolutions.get(&(importer.clone(), specifier.to_owned())) else {
        return Vec::new();
    };
    targets
        .iter()
        .filter_map(|target| {
            let &idx = index_of.get(target)?;
            (source_sets[idx] == SourceSet::Production).then_some(idx)
        })
        .collect()
}

fn assign_finding_ids(
    mut pending: Vec<(RepoPath, u32, String, String, MemberKind)>,
) -> Vec<UnusedMemberFinding> {
    pending.sort_by(|left, right| {
        (&left.0, &left.2, &left.3, left.4, left.1)
            .cmp(&(&right.0, &right.2, &right.3, right.4, right.1))
    });
    let mut ids = FindingIds::new(Metric::UnusedMembers);
    pending
        .into_iter()
        .map(|(path, line, owner, member, kind)| {
            let identity = format!("{owner}.{member}:{}", kind.key());
            let (id, hashes) = ids.next_with_content_hash([&path], [token_text_hash(&identity)]);
            let message = format!("Unused {} `{owner}.{member}` in {path}", kind.label());
            UnusedMemberFinding {
                id,
                context: FindingContext::from_hashes(hashes),
                path,
                line,
                owner,
                member,
                kind,
                message,
            }
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use std::collections::BTreeMap;

    use codeint_model::{
        ClassDecl, ClassMemberDecl, CodeModel, EnumDecl, EnumMemberDecl, ExportKind, ExportSymbol,
        FileExports, FileModel, ImportResolution, ImportedNames, ImportedSymbolUsage, MemberKind,
        MemberVisibility, ReExportEdge, ReExportKind, RepoPath, RuntimeImport, SourceFile,
        SourceSet, SymbolImport, language::ImportKind,
    };

    use super::{DefaultUnusedMembersPolicy, UnusedMembers};

    fn repo_path(text: &str) -> RepoPath {
        RepoPath::new(text).expect("valid repo path")
    }

    fn source_file(name: &str) -> SourceFile {
        SourceFile {
            path: repo_path(name),
            model: FileModel {
                source_set: SourceSet::Production,
                source_lines: 5,
                functions: Vec::new(),
                tokens: Vec::new(),
                flagged_lines: Vec::new(),
                hazard_lines: Vec::new(),
                runtime_imports: Vec::new(),
                program_start: false,
                is_tooling_file: false,
                diagnostics: Vec::new(),
                scope_artifact: None,
            },
        }
    }

    #[test]
    fn aliased_enum_export_credits_used_member_and_flags_only_unused() {
        let state_path = repo_path("src/state.ts");
        let consumer_path = repo_path("src/consumer.ts");

        let mut state_aliases = BTreeMap::new();
        state_aliases.insert("Status".to_owned(), "State".to_owned());
        let state_exports = FileExports {
            exports: vec![ExportSymbol {
                name: "Status".to_owned(),
                kind: ExportKind::Value,
                line: 2,
                tags: Vec::new(),
                used_in_file: false,
                is_local_definition: true,
            }],
            enums: vec![EnumDecl {
                name: "State".to_owned(),
                line: 1,
                exported: true,
                tags: Vec::new(),
                members: vec![
                    EnumMemberDecl {
                        name: "Open".to_owned(),
                        line: 1,
                        tags: Vec::new(),
                    },
                    EnumMemberDecl {
                        name: "Closed".to_owned(),
                        line: 1,
                        tags: Vec::new(),
                    },
                ],
            }],
            export_aliases: state_aliases,
            ..FileExports::default()
        };

        let consumer_exports = FileExports {
            symbol_imports: vec![SymbolImport {
                specifier: "./state".to_owned(),
                kind: ImportKind::Import,
                is_type_only: false,
                names: ImportedNames::Named(vec!["Status".to_owned()]),
            }],
            imported_symbol_usages: vec![ImportedSymbolUsage {
                specifier: "./state".to_owned(),
                imported_name: "Status".to_owned(),
                members: vec!["Open".to_owned()],
                escapes: false,
            }],
            ..FileExports::default()
        };

        let mut file_exports = BTreeMap::new();
        file_exports.insert(state_path.clone(), state_exports);
        file_exports.insert(consumer_path.clone(), consumer_exports);

        let model = CodeModel {
            files: vec![source_file("src/state.ts"), source_file("src/consumer.ts")],
            runtime_imports: vec![RuntimeImport {
                importer: consumer_path.clone(),
                specifier: "./state".to_owned(),
                resolution: ImportResolution::Resolved(vec![state_path]),
            }],
            file_exports,
            ..CodeModel::default()
        };

        let measured = UnusedMembers::measure(
            &model,
            std::slice::from_ref(&consumer_path),
            std::slice::from_ref(&consumer_path),
            &DefaultUnusedMembersPolicy,
        )
        .expect("evaluated enum members");
        let members: Vec<(&str, &str)> = measured
            .findings()
            .iter()
            .map(|f| (f.owner.as_str(), f.member.as_str()))
            .collect();
        assert_eq!(members, vec![("State", "Closed")]);
    }

    #[test]
    fn aliased_public_class_export_exposes_public_members() {
        let foo_path = repo_path("src/foo.ts");
        let index_path = repo_path("src/index.ts");

        let mut foo_aliases = BTreeMap::new();
        foo_aliases.insert("PublicFoo".to_owned(), "Foo".to_owned());
        let foo_exports = FileExports {
            exports: vec![ExportSymbol {
                name: "PublicFoo".to_owned(),
                kind: ExportKind::Value,
                line: 4,
                tags: Vec::new(),
                used_in_file: false,
                is_local_definition: true,
            }],
            classes: vec![ClassDecl {
                name: "Foo".to_owned(),
                line: 1,
                exported: true,
                extends: None,
                implements: Vec::new(),
                has_decorator: false,
                tags: Vec::new(),
                members: vec![ClassMemberDecl {
                    name: "bar".to_owned(),
                    kind: MemberKind::ClassMethod,
                    line: 2,
                    visibility: MemberVisibility::Public,
                    is_static: false,
                    has_decorator: false,
                    tags: Vec::new(),
                }],
            }],
            export_aliases: foo_aliases,
            ..FileExports::default()
        };

        let index_exports = FileExports {
            re_exports: vec![ReExportEdge {
                specifier: "./foo".to_owned(),
                kind: ReExportKind::Named {
                    source_name: "PublicFoo".to_owned(),
                    exported_name: "PublicFoo".to_owned(),
                    is_type_only: false,
                },
                line: 1,
                tags: Vec::new(),
            }],
            ..FileExports::default()
        };

        let mut file_exports = BTreeMap::new();
        file_exports.insert(foo_path.clone(), foo_exports);
        file_exports.insert(index_path.clone(), index_exports);

        let model = CodeModel {
            files: vec![source_file("src/foo.ts"), source_file("src/index.ts")],
            runtime_imports: vec![RuntimeImport {
                importer: index_path.clone(),
                specifier: "./foo".to_owned(),
                resolution: ImportResolution::Resolved(vec![foo_path]),
            }],
            file_exports,
            ..CodeModel::default()
        };

        let measured = UnusedMembers::measure(
            &model,
            std::slice::from_ref(&index_path),
            std::slice::from_ref(&index_path),
            &DefaultUnusedMembersPolicy,
        )
        .expect("evaluated class members");
        assert!(measured.findings().is_empty());
    }
}
