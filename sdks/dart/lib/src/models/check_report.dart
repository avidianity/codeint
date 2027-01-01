import '../json_parsing.dart';
import 'common_models.dart';

const Set<String> _knownSourceSetKeys = <String>{
  'files',
  'source_lines',
  'erosion',
  'cognitive_complexity',
  'duplication',
  'verbosity',
  'import_cycles',
  'boundaries',
  'orphan_files',
  'unresolved_imports',
  'unused_exports',
  'unused_members',
  'export_hygiene',
  'test_gap',
  'mutation_gap',
  'crap',
  'file_size',
  'function_size',
  'package_cycles',
  'client_server_boundaries',
  'hazards',
  'policies',
  'packages',
};

typedef NearClonesSummary = ({double minSimilarity});
typedef PackageErosion = ({
  double ratio,
  double erodedFunctionMass,
  double totalFunctionMass,
});
typedef PackageCognitiveComplexity = ({
  double ratio,
  int complexCognitiveComplexity,
  int totalCognitiveComplexity,
});
typedef PackageDuplication = ({double ratio, int cloneLines});
typedef PackageVerbosity = ({double ratio, int verboseLines});
typedef PackageImportCycles = ({double ratio, int modulesInImportCycles});
typedef PackageTestGap = ({
  double ratio,
  double untestedFunctionMass,
  double totalFunctionMass,
});
typedef PackageMutationGap = ({
  double ratio,
  int survivingMutants,
  int killedMutants,
  int totalMutants,
});
typedef PackageCrap = ({
  double ratio,
  double crapFunctionMass,
  double totalFunctionMass,
});
typedef PackageFileSize = ({double ratio, int excessLines, int sourceLines});
typedef PackageFunctionSize = ({double ratio, int excessLines, int sourceLines});
typedef PackageClientServerBoundaries = ({
  double ratio,
  int violatingFiles,
  int files,
});
typedef PackageHazards = ({double ratio, int hazardLines, int sourceLines});

class MetricSection<F> extends JsonModel {
  const MetricSection.fromJson(super.json, this._parseFinding);

  final F Function(Map<String, Object?>) _parseFinding;

  double get ratio => dbl('ratio');
  int get metricVersion => intOf('metric_version');
  ReferenceRange? get referenceRange {
    final raw = json['reference_range'];
    return raw == null ? null : ReferenceRange.fromJson(raw);
  }
  int? get findingsLeftOut => optInt('findings_left_out');
  int? get baselinedFindings => optInt('baselined_findings');
  int? get suppressedFindings => optInt('suppressed_findings');
  List<F> get findings => list('findings', _parseFinding);
}

typedef ErosionSection = MetricSection<ErodedFunctionFinding>;
typedef CognitiveComplexitySection = MetricSection<CognitiveComplexityFinding>;
typedef ImportCyclesSection = MetricSection<ImportCycleFinding>;
typedef BoundariesSection = MetricSection<BoundaryFinding>;
typedef OrphanFilesSection = MetricSection<OrphanFileFinding>;
typedef UnresolvedImportsMetricSection = MetricSection<UnresolvedImportFinding>;
typedef UnusedExportsSection = MetricSection<UnusedExportFinding>;
typedef UnusedMembersSection = MetricSection<UnusedMemberFinding>;
typedef ExportHygieneSection = MetricSection<ExportHygieneFinding>;
typedef TestGapSection = MetricSection<TestGapFinding>;
typedef MutationGapSection = MetricSection<MutationGapFinding>;
typedef CrapSection = MetricSection<CrapFinding>;
typedef FileSizeSection = MetricSection<OversizedFileFinding>;
typedef FunctionSizeSection = MetricSection<OversizedFunctionFinding>;
typedef PackageCyclesSection = MetricSection<PackageCycleFinding>;
typedef ClientServerBoundariesSection
    = MetricSection<ClientServerBoundaryFinding>;
typedef ExternalMetricSummary = MetricSection<ExternalMetricFinding>;
typedef UnusedDependenciesSection = MetricSection<UnusedDependencyFinding>;
typedef UnusedOptionalDependenciesSection
    = MetricSection<UnusedOptionalDependencyFinding>;
typedef DependencyCatalogsAndOverridesSection
    = MetricSection<CatalogOverrideFinding>;
typedef UnlistedBinariesSection = MetricSection<UnlistedBinaryFinding>;

class VerbositySection extends MetricSection<FlaggedLineFinding> {
  const VerbositySection.fromJson(Map<String, Object?> json)
      : super.fromJson(json, parseLineRuleFinding);

  int get verboseLines => intOf('verbose_lines');
  int get flaggedLines => intOf('flagged_lines');
}

class HazardsSection extends MetricSection<HazardLineFinding> {
  const HazardsSection.fromJson(Map<String, Object?> json)
      : super.fromJson(json, parseLineRuleFinding);

  int get hazardLines => intOf('hazard_lines');
  int get sourceLines => intOf('source_lines');
}

class PoliciesSection extends MetricSection<PolicyFinding> {
  const PoliciesSection.fromJson(Map<String, Object?> json)
      : super.fromJson(json, parsePolicyFinding);

  int get policyViolations => intOf('policy_violations');
  int get evaluatedFiles => intOf('evaluated_files');
}

extension ErosionSectionFields on ErosionSection {
  double get erodedFunctionMass => dbl('eroded_function_mass');
  double get totalFunctionMass => dbl('total_function_mass');
}

extension CognitiveComplexitySectionFields on CognitiveComplexitySection {
  int get complexCognitiveComplexity => intOf('complex_cognitive_complexity');
  int get totalCognitiveComplexity => intOf('total_cognitive_complexity');
}

extension ImportCyclesSectionFields on ImportCyclesSection {
  int get modulesInImportCycles => intOf('modules_in_import_cycles');
  int get modules => intOf('modules');
  UnresolvedImportsSection get unresolvedImports =>
      obj('unresolved_imports', parseUnresolvedImports);
}

extension BoundariesSectionFields on BoundariesSection {
  int get resolvedImports => intOf('resolved_imports');
}

extension OrphanFilesSectionFields on OrphanFilesSection {
  int get orphanFiles => intOf('orphan_files');
  int get evaluatedFiles => intOf('evaluated_files');
  int get entryPoints => intOf('entry_points');
  int get unreferenced => intOf('unreferenced');
  int get testOnly => intOf('test_only');
}

extension UnusedExportsSectionFields on UnusedExportsSection {
  int get unusedExports => intOf('unused_exports');
  int get evaluatedExports => intOf('evaluated_exports');
  int get values => intOf('values');
  int get types => intOf('types');
}

extension UnusedMembersSectionFields on UnusedMembersSection {
  int get unusedMembers => intOf('unused_members');
  int get evaluatedMembers => intOf('evaluated_members');
  int get enumMembers => intOf('enum_members');
  int get classMembers => intOf('class_members');
}

extension ExportHygieneSectionFields on ExportHygieneSection {
  int get exportHygieneFindings => intOf('export_hygiene_findings');
  int get evaluatedExports => intOf('evaluated_exports');
  int get duplicateExports => intOf('duplicate_exports');
  int get duplicateExportAliases => intOf('duplicate_export_aliases');
  int get privateTypeLeaks => intOf('private_type_leaks');
  int get testOnlyExports => intOf('test_only_exports');
}

extension UnlistedBinariesSectionFields on UnlistedBinariesSection {
  int get unlisted => intOf('unlisted');
  int get checked => intOf('checked');
}

extension FileSizeSectionFields on FileSizeSection {
  int get maxSourceLines => intOf('max_source_lines');
  int get excessLines => intOf('excess_lines');
  int get sourceLines => intOf('source_lines');
}

extension UnresolvedImportsMetricSectionFields on UnresolvedImportsMetricSection {
  int get unresolvedImports => intOf('unresolved_imports');
  int get runtimeImports => intOf('runtime_imports');
}

extension FunctionSizeSectionFields on FunctionSizeSection {
  int get maxSourceLines => intOf('max_source_lines');
  int get excessLines => intOf('excess_lines');
  int get sourceLines => intOf('source_lines');
}

extension PackageCyclesSectionFields on PackageCyclesSection {
  int get packagesInPackageCycles => intOf('packages_in_package_cycles');
  int get packages => intOf('packages');
}

extension ClientServerBoundariesSectionFields
    on ClientServerBoundariesSection {
  int get violatingFiles => intOf('violating_files');
  int get files => intOf('files');
}

extension TestGapSectionFields on TestGapSection {
  double get untestedFunctionMass => dbl('untested_function_mass');
  double get totalFunctionMass => dbl('total_function_mass');
  int get measuredFunctions => intOf('measured_functions');
}

extension MutationGapSectionFields on MutationGapSection {
  int get survivingMutants => intOf('surviving_mutants');
  int get killedMutants => intOf('killed_mutants');
  int get totalMutants => intOf('total_mutants');
  int get measuredFunctions => intOf('measured_functions');
}

extension CrapSectionFields on CrapSection {
  double get maxCrap => dbl('max_crap');
  double get crapFunctionMass => dbl('crap_function_mass');
  double get totalFunctionMass => dbl('total_function_mass');
  int get measuredFunctions => intOf('measured_functions');
}

extension ExternalMetricSummaryFields on ExternalMetricSummary {
  double get numerator => dbl('numerator');
  double get denominator => dbl('denominator');
}

extension UnusedDependenciesSectionFields on UnusedDependenciesSection {
  int get unused => intOf('unused');
  int get declared => intOf('declared');
}

extension UnusedOptionalDependenciesSectionFields
    on UnusedOptionalDependenciesSection {
  int get unusedOptional => intOf('unused_optional');
  int get optionalDeclared => intOf('optional_declared');
}

extension DependencyCatalogsAndOverridesSectionFields
    on DependencyCatalogsAndOverridesSection {
  int get issues => intOf('issues');
  int get entries => intOf('entries');
}

class DuplicationSection extends JsonModel {
  const DuplicationSection.fromJson(super.json);

  double get ratio => dbl('ratio');
  int get metricVersion => intOf('metric_version');
  ReferenceRange get referenceRange =>
      ReferenceRange.fromJson(json['reference_range']);
  NearClonesSummary? get nearClones => optObj(
        'near_clones',
        (m) => (minSimilarity: readDouble(m, 'min_similarity')),
      );
  int get cloneLines => intOf('clone_lines');
  List<CloneGroupFinding> get cloneGroups =>
      list('clone_groups', parseCloneGroupFinding);
  int? get findingsLeftOut => optInt('findings_left_out');
  int? get baselinedFindings => optInt('baselined_findings');
  int? get suppressedFindings => optInt('suppressed_findings');
  List<CloneFamilyFinding> get cloneFamilies =>
      optList('clone_families', parseCloneFamilyFinding);
  int? get cloneFamiliesLeftOut => optInt('clone_families_left_out');
  List<String> get unlistedCloneFamilyGroupIds =>
      optStrs('unlisted_clone_family_group_ids');
}

extension type const UnlistedDependenciesSection._(
  MetricSection<ImportedDependencyFinding> _section
) implements MetricSection<ImportedDependencyFinding> {
  UnlistedDependenciesSection.fromJson(Map<String, Object?> json)
      : _section = MetricSection.fromJson(json, parseImportedDependencyFinding);

  int get unlisted => _section.intOf('unlisted');
  int get imported => _section.intOf('imported');
}

extension type const DevInProductionDependenciesSection._(
  MetricSection<ImportedDependencyFinding> _section
) implements MetricSection<ImportedDependencyFinding> {
  DevInProductionDependenciesSection.fromJson(Map<String, Object?> json)
      : _section = MetricSection.fromJson(json, parseImportedDependencyFinding);

  int get devInProduction => _section.intOf('dev_in_production');
  int get productionImported => _section.intOf('production_imported');
}

extension type const TypeOnlyDependenciesSection._(
  MetricSection<ImportedDependencyFinding> _section
) implements MetricSection<ImportedDependencyFinding> {
  TypeOnlyDependenciesSection.fromJson(Map<String, Object?> json)
      : _section = MetricSection.fromJson(json, parseImportedDependencyFinding);

  int get typeOnly => _section.intOf('type_only');
  int get runtimeDeclared => _section.intOf('runtime_declared');
}

extension type const TestOnlyDependenciesSection._(
  MetricSection<ImportedDependencyFinding> _section
) implements MetricSection<ImportedDependencyFinding> {
  TestOnlyDependenciesSection.fromJson(Map<String, Object?> json)
      : _section = MetricSection.fromJson(json, parseImportedDependencyFinding);

  int get testOnly => _section.intOf('test_only');
  int get runtimeDeclared => _section.intOf('runtime_declared');
}

class DependenciesSection extends JsonModel {
  const DependenciesSection.fromJson(super.json);

  UnusedDependenciesSection get unusedDependencies => MetricSection.fromJson(
        requireJsonMap(json['unused_dependencies'], 'unused_dependencies'),
        parseUnusedDependencyFinding,
      );
  UnlistedDependenciesSection get unlistedDependencies =>
      obj('unlisted_dependencies', UnlistedDependenciesSection.fromJson);
  DevInProductionDependenciesSection get devInProductionDependencies => obj(
        'dev_in_production_dependencies',
        DevInProductionDependenciesSection.fromJson,
      );
  TypeOnlyDependenciesSection get typeOnlyDependencies => obj(
        'type_only_dependencies',
        TypeOnlyDependenciesSection.fromJson,
      );
  TestOnlyDependenciesSection get testOnlyDependencies => obj(
        'test_only_dependencies',
        TestOnlyDependenciesSection.fromJson,
      );
  UnusedOptionalDependenciesSection get unusedOptionalDependencies =>
      MetricSection.fromJson(
        requireJsonMap(
          json['unused_optional_dependencies'],
          'unused_optional_dependencies',
        ),
        parseUnusedOptionalDependencyFinding,
      );
  DependencyCatalogsAndOverridesSection get dependencyCatalogsAndOverrides =>
      MetricSection.fromJson(
        requireJsonMap(
          json['dependency_catalogs_and_overrides'],
          'dependency_catalogs_and_overrides',
        ),
        parseCatalogOverrideFinding,
      );
  UnlistedBinariesSection get unlistedBinaries => MetricSection.fromJson(
        requireJsonMap(json['unlisted_binaries'], 'unlisted_binaries'),
        parseUnlistedBinaryFinding,
      );
}

class PackageSection extends JsonModel {
  const PackageSection.fromJson(super.json);

  String get path => str('path');
  int get files => intOf('files');
  int get sourceLines => intOf('source_lines');
  List<String> get frameworkProfiles => optStrs('framework_profiles');
  PackageErosion get erosion => obj(
        'erosion',
        (m) => (
          ratio: readDouble(m, 'ratio'),
          erodedFunctionMass: readDouble(m, 'eroded_function_mass'),
          totalFunctionMass: readDouble(m, 'total_function_mass'),
        ),
      );
  PackageCognitiveComplexity get cognitiveComplexity => obj(
        'cognitive_complexity',
        (m) => (
          ratio: readDouble(m, 'ratio'),
          complexCognitiveComplexity: readInt(m, 'complex_cognitive_complexity'),
          totalCognitiveComplexity: readInt(m, 'total_cognitive_complexity'),
        ),
      );
  PackageDuplication get duplication => obj(
        'duplication',
        (m) => (
          ratio: readDouble(m, 'ratio'),
          cloneLines: readInt(m, 'clone_lines'),
        ),
      );
  PackageVerbosity get verbosity => obj(
        'verbosity',
        (m) => (
          ratio: readDouble(m, 'ratio'),
          verboseLines: readInt(m, 'verbose_lines'),
        ),
      );
  PackageImportCycles? get importCycles => optObj(
        'import_cycles',
        (m) => (
          ratio: readDouble(m, 'ratio'),
          modulesInImportCycles: readInt(m, 'modules_in_import_cycles'),
        ),
      );
  PackageTestGap? get testGap => optObj(
        'test_gap',
        (m) => (
          ratio: readDouble(m, 'ratio'),
          untestedFunctionMass: readDouble(m, 'untested_function_mass'),
          totalFunctionMass: readDouble(m, 'total_function_mass'),
        ),
      );
  PackageMutationGap? get mutationGap => optObj(
        'mutation_gap',
        (m) => (
          ratio: readDouble(m, 'ratio'),
          survivingMutants: readInt(m, 'surviving_mutants'),
          killedMutants: readInt(m, 'killed_mutants'),
          totalMutants: readInt(m, 'total_mutants'),
        ),
      );
  PackageCrap? get crap => optObj(
        'crap',
        (m) => (
          ratio: readDouble(m, 'ratio'),
          crapFunctionMass: readDouble(m, 'crap_function_mass'),
          totalFunctionMass: readDouble(m, 'total_function_mass'),
        ),
      );
  PackageFileSize? get fileSize => optObj(
        'file_size',
        (m) => (
          ratio: readDouble(m, 'ratio'),
          excessLines: readInt(m, 'excess_lines'),
          sourceLines: readInt(m, 'source_lines'),
        ),
      );
  PackageFunctionSize? get functionSize => optObj(
        'function_size',
        (m) => (
          ratio: readDouble(m, 'ratio'),
          excessLines: readInt(m, 'excess_lines'),
          sourceLines: readInt(m, 'source_lines'),
        ),
      );
  PackageClientServerBoundaries? get clientServerBoundaries => optObj(
        'client_server_boundaries',
        (m) => (
          ratio: readDouble(m, 'ratio'),
          violatingFiles: readInt(m, 'violating_files'),
          files: readInt(m, 'files'),
        ),
      );
  PackageHazards? get hazards => optObj(
        'hazards',
        (m) => (
          ratio: readDouble(m, 'ratio'),
          hazardLines: readInt(m, 'hazard_lines'),
          sourceLines: readInt(m, 'source_lines'),
        ),
      );
}

class SourceSetReport extends JsonModel {
  const SourceSetReport.fromJson(super.json);

  int get files => intOf('files');
  int get sourceLines => intOf('source_lines');
  ErosionSection get erosion =>
      _required('erosion', parseErodedFunctionFinding);
  CognitiveComplexitySection get cognitiveComplexity =>
      _required('cognitive_complexity', parseCognitiveComplexityFinding);
  DuplicationSection get duplication =>
      obj('duplication', DuplicationSection.fromJson);
  VerbositySection get verbosity => obj('verbosity', VerbositySection.fromJson);
  ImportCyclesSection? get importCycles =>
      _optional('import_cycles', parseImportCycleFinding);
  BoundariesSection? get boundaries =>
      _optional('boundaries', parseBoundaryFinding);
  OrphanFilesSection? get orphanFiles =>
      _optional('orphan_files', parseOrphanFileFinding);
  UnresolvedImportsMetricSection? get unresolvedImports =>
      _optional('unresolved_imports', parseUnresolvedImportFinding);
  UnusedExportsSection? get unusedExports =>
      _optional('unused_exports', parseUnusedExportFinding);
  UnusedMembersSection? get unusedMembers =>
      _optional('unused_members', parseUnusedMemberFinding);
  ExportHygieneSection? get exportHygiene =>
      _optional('export_hygiene', parseExportHygieneFinding);
  TestGapSection? get testGap => _optional('test_gap', parseTestGapFinding);
  MutationGapSection? get mutationGap =>
      _optional('mutation_gap', parseMutationGapFinding);
  CrapSection? get crap => _optional('crap', parseCrapFinding);
  FileSizeSection? get fileSize =>
      _optional('file_size', parseOversizedFileFinding);
  FunctionSizeSection? get functionSize =>
      _optional('function_size', parseOversizedFunctionFinding);
  PackageCyclesSection? get packageCycles =>
      _optional('package_cycles', parsePackageCycleFinding);
  ClientServerBoundariesSection? get clientServerBoundaries =>
      _optional('client_server_boundaries', parseClientServerBoundaryFinding);
  HazardsSection? get hazards => optObj('hazards', HazardsSection.fromJson);
  PoliciesSection? get policies => optObj('policies', PoliciesSection.fromJson);
  List<PackageSection> get packages =>
      optList('packages', PackageSection.fromJson);

  Map<String, ExternalMetricSummary> get externalMetrics => readUnknownEntries(
        json,
        _knownSourceSetKeys,
        (m) => MetricSection.fromJson(m, parseExternalMetricFinding),
      );

  MetricSection<F> _required<F>(
    String key,
    F Function(Map<String, Object?>) parse,
  ) =>
      MetricSection.fromJson(requireJsonMap(json[key], key), parse);

  MetricSection<F>? _optional<F>(
    String key,
    F Function(Map<String, Object?>) parse,
  ) =>
      optObj(key, (m) => MetricSection.fromJson(m, parse));
}

class MeasuredSection extends JsonModel {
  const MeasuredSection.fromJson(super.json);

  int get files => intOf('files');
  int get sourceLines => intOf('source_lines');
  List<String> get frameworkProfiles => optStrs('framework_profiles');
  String? get referenceRangeNote => optStr('reference_range_note');
  String? get importMetricsNote => optStr('import_metrics_note');
  Map<String, SourceSetReport> get sourceSets =>
      readObjectMap(json, 'source_sets', SourceSetReport.fromJson);
  String? get testGapNote => optStr('test_gap_note');
  String? get mutationGapNote => optStr('mutation_gap_note');
  String? get crapNote => optStr('crap_note');
  DependenciesSection? get dependencies =>
      optObj('dependencies', DependenciesSection.fromJson);
  List<ThresholdOverrideRow> get thresholdOverrides =>
      optList('threshold_overrides', parseThresholdOverrideRow);
}

class CheckReport extends MeasuredSection {
  const CheckReport.fromJson(super.json) : super.fromJson();

  String? get coverageUnmatchedNote => optStr('coverage_unmatched_note');
  String? get mutationUnmatchedNote => optStr('mutation_unmatched_note');
  String? get ratchetNote => optStr('ratchet_note');
  List<String> get manifestWarnings => optStrs('manifest_warnings');
  BaselineInfo? get baseline => optObj('baseline', parseBaselineInfo);
  ReportSuppressions? get suppressions =>
      optObj('suppressions', parseReportSuppressions);
  Map<String, MeasuredSection> get languages =>
      readOptionalObjectMap(json, 'languages', MeasuredSection.fromJson);
  List<SkippedFile> get skipped => optList('skipped', parseSkippedFile);
  List<FileDiagnostic> get fileDiagnostics =>
      optList('file_diagnostics', parseFileDiagnostic);
  List<ScopeSummary> get scopeSummaries =>
      optList('scope_summaries', parseScopeSummary);
  List<String> get declarationOnly => optStrs('declaration_only');
  List<String> get submodules => optStrs('submodules');
  List<BudgetFailure> get overBudget =>
      optList('over_budget', parseBudgetFailure);
  List<RatchetFailure> get overRatchet =>
      optList('over_ratchet', parseRatchetFailure);
  List<String> get nextSteps => optStrs('next_steps');
}
