import '../json_parsing.dart';

typedef BaselineInfo = ({String path, int hiddenFindings});
typedef SuppressionEntryRow = ({
  String path,
  int line,
  String kind,
  String target,
  String? reason,
  int matchedFindings,
  List<String> owners,
});
typedef StaleSuppressionRow = ({
  String id,
  String path,
  int line,
  String kind,
  String target,
  String? reason,
  String status,
  String message,
  List<String> owners,
});
typedef ReportSuppressions = ({
  int suppressedFindings,
  List<SuppressionEntryRow> entries,
  List<StaleSuppressionRow> stale,
});
typedef SkippedFile = ({String path, String reason});
typedef FileDiagnostic = ({String path, int line, String kind, String message});
typedef ScopeSummary = ({
  String language,
  String? package,
  String? dialect,
  String kind,
  Map<String, String> fields,
});
typedef BudgetFailure = ({
  String? language,
  String? sourceSet,
  String metric,
  double ratio,
  double budget,
  bool? nonBaselined,
  List<String>? findingIds,
});
typedef NewFileBudgetFailure = ({
  String? language,
  String sourceSet,
  String metric,
  double ratio,
  double budget,
  int files,
});
typedef RatchetFailure = ({
  String? sourceSet,
  String metric,
  double ratio,
  double ceiling,
});
typedef RegressionEntry = ({
  String? language,
  String? sourceSet,
  String? file,
  String metric,
  String rule,
  double base,
  double head,
  int newFindings,
  double ratioRiseLimit,
});
typedef CloneLocation = ({String path, int startLine, int endLine});
typedef DivergedCloneSiblingFinding = ({
  String id,
  String baseCloneGroupId,
  List<CloneLocation> edited,
  List<CloneLocation> unchanged,
  List<String> owners,
});
typedef UnresolvedImportRow = ({
  String importer,
  String specifier,
  String reason,
  List<String> owners,
});
typedef UnresolvedImportsSection = ({
  int count,
  List<UnresolvedImportRow> imports,
  int? importsLeftOut,
});
typedef UnusedDependencyFinding = ({
  String id,
  String package,
  String manifest,
  String dependency,
  String kind,
  List<String> owners,
  List<String> actions,
  bool? autoFixable,
});
typedef UnusedOptionalDependencyFinding = ({
  String id,
  String package,
  String manifest,
  String dependency,
  List<String> owners,
  List<String> actions,
  bool? autoFixable,
});
typedef ImportedDependencyFinding = ({
  String id,
  String package,
  String manifest,
  String dependency,
  List<String> importers,
  List<String> owners,
  List<String> actions,
  bool? autoFixable,
});
typedef CatalogOverrideFinding = ({
  String id,
  String package,
  String manifest,
  String dependency,
  String kind,
  String? catalog,
  String? reason,
  List<String> owners,
  List<String> actions,
  bool? autoFixable,
});
typedef UnlistedBinaryFinding = ({
  String id,
  String package,
  String manifest,
  String binary,
  List<String> scripts,
  List<String> owners,
  List<String> actions,
  bool? autoFixable,
});
typedef ErodedFunctionFinding = ({
  String id,
  String path,
  int line,
  int endLine,
  String? name,
  int cyclomaticComplexity,
  int cognitiveComplexity,
  int sourceLines,
  double functionMass,
  List<String> owners,
  List<String> actions,
  bool? autoFixable,
});
typedef CognitiveComplexityFinding = ({
  String id,
  String path,
  int line,
  int endLine,
  String? name,
  int cognitiveComplexity,
  int cyclomaticComplexity,
  int sourceLines,
  List<String> owners,
  List<String> actions,
  bool? autoFixable,
});
typedef CloneGroupFinding = ({
  String id,
  int tokens,
  double? similarity,
  List<CloneLocation> locations,
  List<String> owners,
  List<String> actions,
  bool? autoFixable,
});
typedef CloneFamilyFinding = ({
  String id,
  int duplicatedLines,
  List<String> cloneGroupIds,
  List<CloneLocation> locations,
  List<String> owners,
  List<String> actions,
  bool? autoFixable,
});
typedef LineRuleFinding = ({
  String id,
  String path,
  int line,
  String rule,
  List<String> owners,
  List<String> actions,
  bool? autoFixable,
});
typedef FlaggedLineFinding = LineRuleFinding;
typedef HazardLineFinding = LineRuleFinding;
typedef ImportCycleFinding = ({
  String id,
  List<String> modules,
  List<String> owners,
  List<String> actions,
  bool? autoFixable,
});
typedef BoundaryFinding = ({
  String id,
  String kind,
  String importer,
  String? target,
  String? externalPackage,
  String? specifier,
  String? sourceZone,
  String? targetZone,
  String? reason,
  String message,
  List<String> owners,
  List<String> actions,
  bool? autoFixable,
});
typedef OrphanFileFinding = ({
  String id,
  String path,
  String kind,
  List<String> testImporters,
  String message,
  List<String> owners,
  List<String> actions,
  bool? autoFixable,
});
typedef UnresolvedImportFinding = ({
  String id,
  String importer,
  String specifier,
  String reason,
  List<String> owners,
  List<String> actions,
  bool? autoFixable,
});
typedef UnusedExportFinding = ({
  String id,
  String path,
  int line,
  String name,
  String kind,
  String message,
  List<String> owners,
  List<String> actions,
  bool? autoFixable,
});
typedef UnusedMemberFinding = ({
  String id,
  String path,
  int line,
  String owner,
  String member,
  String kind,
  String message,
  List<String> owners,
  List<String> actions,
  bool? autoFixable,
});
typedef ExportHygieneFinding = ({
  String id,
  String path,
  int line,
  String name,
  String kind,
  List<String> relatedPaths,
  List<String> aliases,
  String? leakedType,
  List<String> testImporters,
  String message,
  List<String> owners,
  List<String> actions,
  bool? autoFixable,
});
typedef OversizedFileFinding = ({
  String id,
  String path,
  int sourceLines,
  int excessLines,
  List<String> owners,
  List<String> actions,
  bool? autoFixable,
});
typedef OversizedFunctionFinding = ({
  String id,
  String path,
  int line,
  int endLine,
  String? name,
  int sourceLines,
  int excessLines,
  int maxSourceLines,
  List<String> owners,
  List<String> actions,
  bool? autoFixable,
});
typedef PackageCycleEdge = ({
  String fromPackage,
  String toPackage,
  String fromFile,
  String toFile,
});
typedef PackageCycleFinding = ({
  String id,
  List<String> packages,
  List<PackageCycleEdge> edges,
  List<String> owners,
  List<String> actions,
  bool? autoFixable,
});
typedef ClientServerBoundaryFinding = ({
  String id,
  String kind,
  String path,
  String? readingFile,
  int? line,
  List<String> envVars,
  List<String> importPath,
  List<String> clientExports,
  List<String> serverExports,
  String message,
  List<String> owners,
  List<String> actions,
  bool? autoFixable,
});
typedef ThresholdOverrideRow = ({
  String path,
  String? function,
  int? maxSourceLines,
  int? maxCyclomaticComplexity,
  int? maxCognitiveComplexity,
  double? maxCrap,
  String? reason,
  int matchedFunctions,
});
typedef TestGapFinding = ({
  String id,
  String path,
  int line,
  int endLine,
  String? name,
  double functionMass,
  double untestedShare,
  List<String> owners,
  List<String> actions,
  bool? autoFixable,
});
typedef MutationGapFinding = ({
  String id,
  String path,
  int line,
  int endLine,
  String? name,
  int survivingMutants,
  int killedMutants,
  int totalMutants,
  double survivingRatio,
  List<String> owners,
  List<String> actions,
  bool? autoFixable,
});
typedef CrapFinding = ({
  String id,
  String path,
  int line,
  int endLine,
  String? name,
  int cyclomaticComplexity,
  double coverage,
  double crap,
  double functionMass,
  List<String> owners,
  List<String> actions,
  bool? autoFixable,
});
typedef PolicyFinding = ({
  String id,
  String path,
  int? line,
  String kind,
  String target,
  String reason,
  String? replacement,
  List<String> owners,
  List<String> actions,
  bool? autoFixable,
});
typedef ExternalMetricFinding = ({
  String id,
  String path,
  int line,
  int? endLine,
  String message,
  List<String> owners,
  List<String> actions,
  bool? autoFixable,
});

class ReferenceRange {
  const ReferenceRange({this.low, this.high, this.source, this.note});

  factory ReferenceRange.fromJson(Object? value) {
    if (value is String) {
      return ReferenceRange(note: value);
    }
    final map = requireJsonMap(value, 'reference_range');
    return ReferenceRange(
      low: readDouble(map, 'low'),
      high: readDouble(map, 'high'),
      source: readString(map, 'source'),
    );
  }

  final double? low;
  final double? high;
  final String? source;
  final String? note;

  bool get isRange => low != null && high != null && source != null;
}

BaselineInfo parseBaselineInfo(Map<String, Object?> j) => (
      path: readString(j, 'path'),
      hiddenFindings: readInt(j, 'hidden_findings'),
    );

SuppressionEntryRow parseSuppressionEntryRow(Map<String, Object?> j) => (
      path: readString(j, 'path'),
      line: readInt(j, 'line'),
      kind: readString(j, 'kind'),
      target: readString(j, 'target'),
      reason: readOptionalString(j, 'reason'),
      matchedFindings: readInt(j, 'matched_findings'),
      owners: readOptionalStringList(j, 'owners'),
    );

StaleSuppressionRow parseStaleSuppressionRow(Map<String, Object?> j) => (
      id: readString(j, 'id'),
      path: readString(j, 'path'),
      line: readInt(j, 'line'),
      kind: readString(j, 'kind'),
      target: readString(j, 'target'),
      reason: readOptionalString(j, 'reason'),
      status: readString(j, 'status'),
      message: readString(j, 'message'),
      owners: readOptionalStringList(j, 'owners'),
    );

ReportSuppressions parseReportSuppressions(Map<String, Object?> j) => (
      suppressedFindings: readInt(j, 'suppressed_findings'),
      entries: readOptionalObjectList(j, 'entries', parseSuppressionEntryRow),
      stale: readOptionalObjectList(j, 'stale', parseStaleSuppressionRow),
    );

SkippedFile parseSkippedFile(Map<String, Object?> j) => (
      path: readString(j, 'path'),
      reason: readString(j, 'reason'),
    );

FileDiagnostic parseFileDiagnostic(Map<String, Object?> j) => (
      path: readString(j, 'path'),
      line: readInt(j, 'line'),
      kind: readString(j, 'kind'),
      message: readString(j, 'message'),
    );

ScopeSummary parseScopeSummary(Map<String, Object?> j) => (
      language: readString(j, 'language'),
      package: readOptionalString(j, 'package'),
      dialect: readOptionalString(j, 'dialect'),
      kind: readString(j, 'kind'),
      fields: readOptionalStringMap(j, 'fields'),
    );

BudgetFailure parseBudgetFailure(Map<String, Object?> j) => (
      language: readOptionalString(j, 'language'),
      sourceSet: readOptionalString(j, 'source_set'),
      metric: readString(j, 'metric'),
      ratio: readDouble(j, 'ratio'),
      budget: readDouble(j, 'budget'),
      nonBaselined: readOptionalBool(j, 'non_baselined'),
      findingIds:
          j['finding_ids'] == null ? null : readStringList(j, 'finding_ids'),
    );

NewFileBudgetFailure parseNewFileBudgetFailure(Map<String, Object?> j) => (
      language: readOptionalString(j, 'language'),
      sourceSet: readString(j, 'source_set'),
      metric: readString(j, 'metric'),
      ratio: readDouble(j, 'ratio'),
      budget: readDouble(j, 'budget'),
      files: readInt(j, 'files'),
    );

RatchetFailure parseRatchetFailure(Map<String, Object?> j) => (
      sourceSet: readOptionalString(j, 'source_set'),
      metric: readString(j, 'metric'),
      ratio: readDouble(j, 'ratio'),
      ceiling: readDouble(j, 'ceiling'),
    );

RegressionEntry parseRegressionEntry(Map<String, Object?> j) => (
      language: readOptionalString(j, 'language'),
      sourceSet: readOptionalString(j, 'source_set'),
      file: readOptionalString(j, 'file'),
      metric: readString(j, 'metric'),
      rule: readString(j, 'rule'),
      base: readDouble(j, 'base'),
      head: readDouble(j, 'head'),
      newFindings: readInt(j, 'new_findings'),
      ratioRiseLimit: readDouble(j, 'ratio_rise_limit'),
    );

CloneLocation parseCloneLocation(Map<String, Object?> j) => (
      path: readString(j, 'path'),
      startLine: readInt(j, 'start_line'),
      endLine: readInt(j, 'end_line'),
    );

DivergedCloneSiblingFinding parseDivergedCloneSiblingFinding(
  Map<String, Object?> j,
) =>
    (
      id: readString(j, 'id'),
      baseCloneGroupId: readString(j, 'base_clone_group_id'),
      edited: readObjectList(j, 'edited', parseCloneLocation),
      unchanged: readObjectList(j, 'unchanged', parseCloneLocation),
      owners: readOptionalStringList(j, 'owners'),
    );

UnresolvedImportsSection parseUnresolvedImports(Map<String, Object?> j) => (
      count: readInt(j, 'count'),
      imports: readObjectList(
        j,
        'imports',
        (row) => (
          importer: readString(row, 'importer'),
          specifier: readString(row, 'specifier'),
          reason: readString(row, 'reason'),
          owners: readOptionalStringList(row, 'owners'),
        ),
      ),
      importsLeftOut: readOptionalInt(j, 'imports_left_out'),
    );

UnusedDependencyFinding parseUnusedDependencyFinding(Map<String, Object?> j) =>
    (
      id: readString(j, 'id'),
      package: readString(j, 'package'),
      manifest: readString(j, 'manifest'),
      dependency: readString(j, 'dependency'),
      kind: readString(j, 'kind'),
      owners: readOptionalStringList(j, 'owners'),
      actions: readOptionalStringList(j, 'actions'),
      autoFixable: readOptionalBool(j, 'auto_fixable'),
    );

UnusedOptionalDependencyFinding parseUnusedOptionalDependencyFinding(
  Map<String, Object?> j,
) =>
    (
      id: readString(j, 'id'),
      package: readString(j, 'package'),
      manifest: readString(j, 'manifest'),
      dependency: readString(j, 'dependency'),
      owners: readOptionalStringList(j, 'owners'),
      actions: readOptionalStringList(j, 'actions'),
      autoFixable: readOptionalBool(j, 'auto_fixable'),
    );

ImportedDependencyFinding parseImportedDependencyFinding(
  Map<String, Object?> j,
) =>
    (
      id: readString(j, 'id'),
      package: readString(j, 'package'),
      manifest: readString(j, 'manifest'),
      dependency: readString(j, 'dependency'),
      importers: readStringList(j, 'importers'),
      owners: readOptionalStringList(j, 'owners'),
      actions: readOptionalStringList(j, 'actions'),
      autoFixable: readOptionalBool(j, 'auto_fixable'),
    );

CatalogOverrideFinding parseCatalogOverrideFinding(Map<String, Object?> j) => (
      id: readString(j, 'id'),
      package: readString(j, 'package'),
      manifest: readString(j, 'manifest'),
      dependency: readString(j, 'dependency'),
      kind: readString(j, 'kind'),
      catalog: readOptionalString(j, 'catalog'),
      reason: readOptionalString(j, 'reason'),
      owners: readOptionalStringList(j, 'owners'),
      actions: readOptionalStringList(j, 'actions'),
      autoFixable: readOptionalBool(j, 'auto_fixable'),
    );

UnlistedBinaryFinding parseUnlistedBinaryFinding(
  Map<String, Object?> j,
) =>
    (
      id: readString(j, 'id'),
      package: readString(j, 'package'),
      manifest: readString(j, 'manifest'),
      binary: readString(j, 'binary'),
      scripts: readStringList(j, 'scripts'),
      owners: readOptionalStringList(j, 'owners'),
      actions: readOptionalStringList(j, 'actions'),
      autoFixable: readOptionalBool(j, 'auto_fixable'),
    );

ErodedFunctionFinding parseErodedFunctionFinding(Map<String, Object?> j) => (
      id: readString(j, 'id'),
      path: readString(j, 'path'),
      line: readInt(j, 'line'),
      endLine: readInt(j, 'end_line'),
      name: readOptionalString(j, 'name'),
      cyclomaticComplexity: readInt(j, 'cyclomatic_complexity'),
      cognitiveComplexity: readInt(j, 'cognitive_complexity'),
      sourceLines: readInt(j, 'source_lines'),
      functionMass: readDouble(j, 'function_mass'),
      owners: readOptionalStringList(j, 'owners'),
      actions: readOptionalStringList(j, 'actions'),
      autoFixable: readOptionalBool(j, 'auto_fixable'),
    );

CognitiveComplexityFinding parseCognitiveComplexityFinding(
  Map<String, Object?> j,
) =>
    (
      id: readString(j, 'id'),
      path: readString(j, 'path'),
      line: readInt(j, 'line'),
      endLine: readInt(j, 'end_line'),
      name: readOptionalString(j, 'name'),
      cognitiveComplexity: readInt(j, 'cognitive_complexity'),
      cyclomaticComplexity: readInt(j, 'cyclomatic_complexity'),
      sourceLines: readInt(j, 'source_lines'),
      owners: readOptionalStringList(j, 'owners'),
      actions: readOptionalStringList(j, 'actions'),
      autoFixable: readOptionalBool(j, 'auto_fixable'),
    );

CloneGroupFinding parseCloneGroupFinding(Map<String, Object?> j) => (
      id: readString(j, 'id'),
      tokens: readInt(j, 'tokens'),
      similarity: readOptionalDouble(j, 'similarity'),
      locations: readObjectList(j, 'locations', parseCloneLocation),
      owners: readOptionalStringList(j, 'owners'),
      actions: readOptionalStringList(j, 'actions'),
      autoFixable: readOptionalBool(j, 'auto_fixable'),
    );

CloneFamilyFinding parseCloneFamilyFinding(Map<String, Object?> j) => (
      id: readString(j, 'id'),
      duplicatedLines: readInt(j, 'duplicated_lines'),
      cloneGroupIds: readStringList(j, 'clone_group_ids'),
      locations: readObjectList(j, 'locations', parseCloneLocation),
      owners: readOptionalStringList(j, 'owners'),
      actions: readOptionalStringList(j, 'actions'),
      autoFixable: readOptionalBool(j, 'auto_fixable'),
    );

LineRuleFinding parseLineRuleFinding(Map<String, Object?> j) => (
      id: readString(j, 'id'),
      path: readString(j, 'path'),
      line: readInt(j, 'line'),
      rule: readString(j, 'rule'),
      owners: readOptionalStringList(j, 'owners'),
      actions: readOptionalStringList(j, 'actions'),
      autoFixable: readOptionalBool(j, 'auto_fixable'),
    );

ImportCycleFinding parseImportCycleFinding(Map<String, Object?> j) => (
      id: readString(j, 'id'),
      modules: readStringList(j, 'modules'),
      owners: readOptionalStringList(j, 'owners'),
      actions: readOptionalStringList(j, 'actions'),
      autoFixable: readOptionalBool(j, 'auto_fixable'),
    );

BoundaryFinding parseBoundaryFinding(Map<String, Object?> j) => (
      id: readString(j, 'id'),
      kind: readString(j, 'kind'),
      importer: readString(j, 'importer'),
      target: readOptionalString(j, 'target'),
      externalPackage: readOptionalString(j, 'external_package'),
      specifier: readOptionalString(j, 'specifier'),
      sourceZone: readOptionalString(j, 'source_zone'),
      targetZone: readOptionalString(j, 'target_zone'),
      reason: readOptionalString(j, 'reason'),
      message: readString(j, 'message'),
      owners: readOptionalStringList(j, 'owners'),
      actions: readOptionalStringList(j, 'actions'),
      autoFixable: readOptionalBool(j, 'auto_fixable'),
    );

OrphanFileFinding parseOrphanFileFinding(Map<String, Object?> j) => (
      id: readString(j, 'id'),
      path: readString(j, 'path'),
      kind: readString(j, 'kind'),
      testImporters: readOptionalStringList(j, 'test_importers'),
      message: readString(j, 'message'),
      owners: readOptionalStringList(j, 'owners'),
      actions: readOptionalStringList(j, 'actions'),
      autoFixable: readOptionalBool(j, 'auto_fixable'),
    );

UnresolvedImportFinding parseUnresolvedImportFinding(Map<String, Object?> j) =>
    (
      id: readString(j, 'id'),
      importer: readString(j, 'importer'),
      specifier: readString(j, 'specifier'),
      reason: readString(j, 'reason'),
      owners: readOptionalStringList(j, 'owners'),
      actions: readOptionalStringList(j, 'actions'),
      autoFixable: readOptionalBool(j, 'auto_fixable'),
    );

UnusedExportFinding parseUnusedExportFinding(Map<String, Object?> j) => (
      id: readString(j, 'id'),
      path: readString(j, 'path'),
      line: readInt(j, 'line'),
      name: readString(j, 'name'),
      kind: readString(j, 'kind'),
      message: readString(j, 'message'),
      owners: readOptionalStringList(j, 'owners'),
      actions: readOptionalStringList(j, 'actions'),
      autoFixable: readOptionalBool(j, 'auto_fixable'),
    );

UnusedMemberFinding parseUnusedMemberFinding(Map<String, Object?> j) => (
      id: readString(j, 'id'),
      path: readString(j, 'path'),
      line: readInt(j, 'line'),
      owner: readString(j, 'owner'),
      member: readString(j, 'member'),
      kind: readString(j, 'kind'),
      message: readString(j, 'message'),
      owners: readOptionalStringList(j, 'owners'),
      actions: readOptionalStringList(j, 'actions'),
      autoFixable: readOptionalBool(j, 'auto_fixable'),
    );

ExportHygieneFinding parseExportHygieneFinding(Map<String, Object?> j) => (
      id: readString(j, 'id'),
      path: readString(j, 'path'),
      line: readInt(j, 'line'),
      name: readString(j, 'name'),
      kind: readString(j, 'kind'),
      relatedPaths: readOptionalStringList(j, 'related_paths'),
      aliases: readOptionalStringList(j, 'aliases'),
      leakedType: readOptionalString(j, 'leaked_type'),
      testImporters: readOptionalStringList(j, 'test_importers'),
      message: readString(j, 'message'),
      owners: readOptionalStringList(j, 'owners'),
      actions: readOptionalStringList(j, 'actions'),
      autoFixable: readOptionalBool(j, 'auto_fixable'),
    );

OversizedFileFinding parseOversizedFileFinding(Map<String, Object?> j) => (
      id: readString(j, 'id'),
      path: readString(j, 'path'),
      sourceLines: readInt(j, 'source_lines'),
      excessLines: readInt(j, 'excess_lines'),
      owners: readOptionalStringList(j, 'owners'),
      actions: readOptionalStringList(j, 'actions'),
      autoFixable: readOptionalBool(j, 'auto_fixable'),
    );

OversizedFunctionFinding parseOversizedFunctionFinding(
  Map<String, Object?> j,
) =>
    (
      id: readString(j, 'id'),
      path: readString(j, 'path'),
      line: readInt(j, 'line'),
      endLine: readInt(j, 'end_line'),
      name: readOptionalString(j, 'name'),
      sourceLines: readInt(j, 'source_lines'),
      excessLines: readInt(j, 'excess_lines'),
      maxSourceLines: readInt(j, 'max_source_lines'),
      owners: readOptionalStringList(j, 'owners'),
      actions: readOptionalStringList(j, 'actions'),
      autoFixable: readOptionalBool(j, 'auto_fixable'),
    );

PackageCycleEdge parsePackageCycleEdge(Map<String, Object?> j) => (
      fromPackage: readString(j, 'from_package'),
      toPackage: readString(j, 'to_package'),
      fromFile: readString(j, 'from_file'),
      toFile: readString(j, 'to_file'),
    );

PackageCycleFinding parsePackageCycleFinding(Map<String, Object?> j) => (
      id: readString(j, 'id'),
      packages: readStringList(j, 'packages'),
      edges: readObjectList(j, 'edges', parsePackageCycleEdge),
      owners: readOptionalStringList(j, 'owners'),
      actions: readOptionalStringList(j, 'actions'),
      autoFixable: readOptionalBool(j, 'auto_fixable'),
    );

ClientServerBoundaryFinding parseClientServerBoundaryFinding(
  Map<String, Object?> j,
) =>
    (
      id: readString(j, 'id'),
      kind: readString(j, 'kind'),
      path: readString(j, 'path'),
      readingFile: readOptionalString(j, 'reading_file'),
      line: readOptionalInt(j, 'line'),
      envVars: readOptionalStringList(j, 'env_vars'),
      importPath: readOptionalStringList(j, 'import_path'),
      clientExports: readOptionalStringList(j, 'client_exports'),
      serverExports: readOptionalStringList(j, 'server_exports'),
      message: readString(j, 'message'),
      owners: readOptionalStringList(j, 'owners'),
      actions: readOptionalStringList(j, 'actions'),
      autoFixable: readOptionalBool(j, 'auto_fixable'),
    );

ThresholdOverrideRow parseThresholdOverrideRow(Map<String, Object?> j) => (
      path: readString(j, 'path'),
      function: readOptionalString(j, 'function'),
      maxSourceLines: readOptionalInt(j, 'max_source_lines'),
      maxCyclomaticComplexity: readOptionalInt(j, 'max_cyclomatic_complexity'),
      maxCognitiveComplexity: readOptionalInt(j, 'max_cognitive_complexity'),
      maxCrap: readOptionalDouble(j, 'max_crap'),
      reason: readOptionalString(j, 'reason'),
      matchedFunctions: readInt(j, 'matched_functions'),
    );

TestGapFinding parseTestGapFinding(Map<String, Object?> j) => (
      id: readString(j, 'id'),
      path: readString(j, 'path'),
      line: readInt(j, 'line'),
      endLine: readInt(j, 'end_line'),
      name: readOptionalString(j, 'name'),
      functionMass: readDouble(j, 'function_mass'),
      untestedShare: readDouble(j, 'untested_share'),
      owners: readOptionalStringList(j, 'owners'),
      actions: readOptionalStringList(j, 'actions'),
      autoFixable: readOptionalBool(j, 'auto_fixable'),
    );

MutationGapFinding parseMutationGapFinding(Map<String, Object?> j) => (
      id: readString(j, 'id'),
      path: readString(j, 'path'),
      line: readInt(j, 'line'),
      endLine: readInt(j, 'end_line'),
      name: readOptionalString(j, 'name'),
      survivingMutants: readInt(j, 'surviving_mutants'),
      killedMutants: readInt(j, 'killed_mutants'),
      totalMutants: readInt(j, 'total_mutants'),
      survivingRatio: readDouble(j, 'surviving_ratio'),
      owners: readOptionalStringList(j, 'owners'),
      actions: readOptionalStringList(j, 'actions'),
      autoFixable: readOptionalBool(j, 'auto_fixable'),
    );

CrapFinding parseCrapFinding(Map<String, Object?> j) => (
      id: readString(j, 'id'),
      path: readString(j, 'path'),
      line: readInt(j, 'line'),
      endLine: readInt(j, 'end_line'),
      name: readOptionalString(j, 'name'),
      cyclomaticComplexity: readInt(j, 'cyclomatic_complexity'),
      coverage: readDouble(j, 'coverage'),
      crap: readDouble(j, 'crap'),
      functionMass: readDouble(j, 'function_mass'),
      owners: readOptionalStringList(j, 'owners'),
      actions: readOptionalStringList(j, 'actions'),
      autoFixable: readOptionalBool(j, 'auto_fixable'),
    );

PolicyFinding parsePolicyFinding(Map<String, Object?> j) => (
      id: readString(j, 'id'),
      path: readString(j, 'path'),
      line: readOptionalInt(j, 'line'),
      kind: readString(j, 'kind'),
      target: readString(j, 'target'),
      reason: readString(j, 'reason'),
      replacement: readOptionalString(j, 'replacement'),
      owners: readOptionalStringList(j, 'owners'),
      actions: readOptionalStringList(j, 'actions'),
      autoFixable: readOptionalBool(j, 'auto_fixable'),
    );

ExternalMetricFinding parseExternalMetricFinding(Map<String, Object?> j) => (
      id: readString(j, 'id'),
      path: readString(j, 'path'),
      line: readInt(j, 'line'),
      endLine: readOptionalInt(j, 'end_line'),
      message: readString(j, 'message'),
      owners: readOptionalStringList(j, 'owners'),
      actions: readOptionalStringList(j, 'actions'),
      autoFixable: readOptionalBool(j, 'auto_fixable'),
    );
