import api, {
  CodeintError,
  agentInstall,
  agentStatus,
  baselineUpdate,
  check,
  churn,
  config,
  coupling,
  diff,
  doctor,
  guard,
  impact,
  init,
  pluginTest,
  ratchetUpdate,
  report,
  resolveBinary,
  schema,
  stateCheck,
  trace,
  trend,
} from "codeint";
import type {
  AgentHookEntry,
  AgentInstallReport,
  AgentInstructionsEntry,
  AgentStatusReport,
  BaselineUpdateReport,
  CheckResult,
  ChurnReport,
  ConfigReport,
  CouplingReport,
  DependenciesSection,
  DiffResult,
  DivergedCloneSiblingFinding,
  DoctorResult,
  DuplicationChanges,
  ExternalMetricSection,
  GuardReport,
  ImpactReport,
  InitResult,
  NewFileBudgetFailure,
  PluginTestResult,
  RatchetUpdateReport,
  Regression,
  ReportRenderFormat,
  SchemaReport,
  FileSizeSection,
  OversizedFileFinding,
  PackageFileSize,
  SourceSetChanges,
  SourceSetReport,
  StateCheckReport,
  StateCheckResult,
  StateCheckViolation,
  TraceReport,
  TrendReport,
  TrendRow,
} from "codeint";

function verifyFileSizeChanges(changes: SourceSetChanges, row: TrendRow): number[] {
  const oversized: OversizedFileFinding | undefined = changes.file_size?.new[0];
  return [oversized ? oversized.source_lines - oversized.excess_lines : 0, row.file_size ?? 0];
}

function verifyFileSizeSection(section: FileSizeSection, inPackage: PackageFileSize): number[] {
  const [oversized]: OversizedFileFinding[] = section.findings;
  return [
    section.max_source_lines,
    section.excess_lines,
    oversized.excess_lines,
    inPackage.excess_lines,
    inPackage.source_lines,
  ];
}

function optionalFileSizeSections(
  prod: SourceSetReport,
): [FileSizeSection | undefined, PackageFileSize | undefined] {
  return [prod.file_size, prod.packages?.[0]?.file_size];
}

function verifySourceSetMetrics(prod: SourceSetReport, deps: DependenciesSection): number[] {
  const custom = prod["custom_metric"] as ExternalMetricSection | undefined;
  return [
    prod.erosion.ratio,
    prod.erosion.metric_version,
    prod.cognitive_complexity.ratio,
    prod.duplication.ratio,
    prod.verbosity.ratio,
    prod.import_cycles ? prod.import_cycles.ratio : 0,
    prod.boundaries ? prod.boundaries.ratio : 0,
    prod.orphan_files ? prod.orphan_files.ratio : 0,
    prod.test_gap ? prod.test_gap.ratio : 0,
    prod.hazards ? prod.hazards.ratio : 0,
    custom ? custom.numerator : 0,
    deps.unused_dependencies.ratio,
    deps.unlisted_dependencies.ratio,
    deps.dev_in_production_dependencies.ratio,
    deps.type_only_dependencies.ratio,
    deps.test_only_dependencies.ratio,
    deps.unused_optional_dependencies.ratio,
  ];
}

function verifyDiffSchemaTypes(
  dup: DuplicationChanges,
  sibling: DivergedCloneSiblingFinding,
  newFile: NewFileBudgetFailure,
  regression: Regression,
): void {
  const siblings: DivergedCloneSiblingFinding[] | undefined = dup.diverged_clone_siblings;
  const leftOut: number | undefined = dup.diverged_clone_siblings_left_out;
  const newFileLang: string | undefined = newFile.language;
  const regressionLang: string | undefined = regression.language;
  void [siblings, leftOut, sibling.base_clone_group_id, newFileLang, regressionLang];
}

function verifyAgentInstallTypes(
  installed: AgentInstallReport,
  hook: AgentHookEntry,
  instructions: AgentInstructionsEntry,
): void {
  const hooks: AgentHookEntry[] | undefined = installed.hooks;
  const inst: AgentInstructionsEntry | undefined = installed.instructions;
  void [hooks, inst, hook.hook, hook.action, instructions.path, instructions.written];
}

async function verifyCoreTypes(): Promise<void> {
  const binary: string = resolveBinary();
  const checked: CheckResult = await check({
    cwd: ".",
    binaryPath: binary,
    path: "src",
    all: true,
    package: ".",
    owner: "@team",
    coverageReports: ["lcov.info"],
    ignoreBaseline: true,
  });
  void checked.report.scope_summaries;
  void checked.report.file_diagnostics;
  void checked.report.baseline;
  void checked.report.over_ratchet;

  const diffed: DiffResult = await diff("HEAD", {
    headRef: "HEAD",
    renameThreshold: 50,
    format: "markdown",
    all: true,
    package: ".",
    owner: "@team",
    resultCache: ".cache",
  });
  const diffRendered: string | undefined = diffed.rendered;
  void diffRendered;
  void diffed.report.over_new_file_budget;
  void diffed.report.regressions;
  void diffed.report.accepted_test_removals?.[0]?.reason;
  void diffed.report.unmatched_test_removals?.[0]?.test_cases;

  const stateChecked: StateCheckResult = await stateCheck("HEAD", {
    headRef: "HEAD",
    renameThreshold: 50,
    output: "state-check.json",
    path: ".",
  });
  const stateReport: StateCheckReport = stateChecked.report;
  const headInfo = stateReport.head.kind === "commit" ? stateReport.head.commit : stateReport.head.kind;
  const violationKinds: string[] = stateReport.violations.map((v: StateCheckViolation) => {
    switch (v.kind) {
      case "ratchet_file_deleted":
        return v.path;
      case "ratchet_entry_removed":
        return `${v.metric}:${v.base_ceiling}`;
      case "ratchet_ceiling_raised":
        return `${v.metric}:${v.base_ceiling}->${v.head_ceiling}`;
      case "baseline_findings_added":
        return `${v.metric}:${v.added_count}:${v.added_ids.join(",")}`;
    }
  });
  void [headInfo, violationKinds, api.stateCheck];

  const history: TrendReport = await trend({ since: "2026-01-01", resultCache: ".cache" });
  const recentHistory: TrendReport = await trend({ commits: 25, resultCache: ".cache" });
  const initialized: InitResult = await init({ format: "yaml", adopt: true });
  void [history.metric_versions, recentHistory.commits, initialized.adopted];
}

async function verifyExtendedTypes(): Promise<void> {
  const blasted: ImpactReport = await impact({ paths: ["src/a.ts"], depth: 2, package: "." });
  const traced: TraceReport = await trace("src/a.ts", "src/b.ts", { all: true, maxPaths: 5 });
  const guarded: GuardReport = await guard("src/a.ts");
  const manifest: SchemaReport = await schema();
  const resolved: ConfigReport = await config({
    pluginMemoryMb: 128,
    pluginTimeoutMs: 5000,
    budgets: ["production.erosion=0.1"],
    sourceSets: ["test=tests/**"],
  });
  const allFormats: ReportRenderFormat[] = [
    "toon",
    "text",
    "json",
    "sarif",
    "markdown",
    "codeclimate",
  ];
  const rendered: string = await report("report.json", { format: "codeclimate", all: true });
  void allFormats;
  const diagnosed: DoctorResult = await doctor({ path: "." });
  const status: AgentStatusReport = await agentStatus({ client: "codex", configRoot: "/tmp" });
  const installed: AgentInstallReport = await agentInstall({
    client: "claude-code",
    dryRun: true,
    configRoot: "/tmp",
  });
  const churned: ChurnReport = await churn({ since: "30d", all: true });
  const coupled: CouplingReport = await coupling({
    commits: 10,
    maxCommitFiles: 50,
    minCoChanges: 2,
    minRatio: 0.5,
    includeTests: true,
  });
  const ratcheted: RatchetUpdateReport = await ratchetUpdate({ reset: true, coverageReports: [] });
  const baselined: BaselineUpdateReport = await baselineUpdate({ reset: false });
  const tested: PluginTestResult = await pluginTest("plugin.wasm", {
    kind: "language",
    sources: ["src/a.ts"],
    pluginMemoryMb: 64,
    pluginTimeoutMs: 1000,
  });
  const rootCause = new Error("root");
  const err = new CodeintError("failed", 2, "stderr", { cause: rootCause });
  void [
    api.check,
    blasted,
    traced,
    guarded,
    manifest,
    resolved,
    rendered,
    diagnosed,
    status,
    installed,
    churned,
    coupled,
    ratcheted,
    baselined,
    tested,
    err.exitCode,
    err.cause,
  ];
}

void [
  verifySourceSetMetrics,
  verifyFileSizeChanges,
  verifyFileSizeSection,
  optionalFileSizeSections,
  verifyDiffSchemaTypes,
  verifyAgentInstallTypes,
  verifyCoreTypes,
  verifyExtendedTypes,
];
