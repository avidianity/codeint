import '../errors.dart';
import '../json_parsing.dart';

typedef StateCheckBase = ({String ref, String mergeBase});

class StateCheckHead extends JsonModel {
  factory StateCheckHead.fromJson(Map<String, Object?> json) {
    final kind = readString(json, 'kind');
    if (kind == 'working_tree') {
      return StateCheckHead._(json, kind: kind);
    }
    if (kind == 'commit') {
      return StateCheckHead._(
        json,
        kind: kind,
        ref: readString(json, 'ref'),
        commit: readString(json, 'commit'),
      );
    }
    throw CodeintError('Unknown state check head kind: "$kind"');
  }

  const StateCheckHead._(
    super.json, {
    required this.kind,
    this.ref,
    this.commit,
  });

  final String kind;
  final String? ref;
  final String? commit;

  bool get isWorkingTree => kind == 'working_tree';
  bool get isCommit => kind == 'commit';
}

sealed class StateCheckViolation extends JsonModel {
  const StateCheckViolation(super.json);

  factory StateCheckViolation.fromJson(Map<String, Object?> json) {
    final kind = readString(json, 'kind');
    return switch (kind) {
      'ratchet_file_deleted' => RatchetFileDeletedViolation.fromJson(json),
      'ratchet_entry_removed' => RatchetEntryRemovedViolation.fromJson(json),
      'ratchet_ceiling_raised' => RatchetCeilingRaisedViolation.fromJson(json),
      'baseline_findings_added' =>
        BaselineFindingsAddedViolation.fromJson(json),
      _ => throw CodeintError('Unknown state check violation kind: "$kind"'),
    };
  }

  String get kind => str('kind');
}

final class RatchetFileDeletedViolation extends StateCheckViolation {
  factory RatchetFileDeletedViolation.fromJson(Map<String, Object?> json) =>
      RatchetFileDeletedViolation._(json, path: readString(json, 'path'));

  const RatchetFileDeletedViolation._(super.json, {required this.path});

  final String path;
}

sealed class MetricStateCheckViolation extends StateCheckViolation {
  MetricStateCheckViolation.fromJson(super.json)
    : sourceSet = readOptionalString(json, 'source_set'),
      metric = readString(json, 'metric'),
      metricVersion = readInt(json, 'metric_version');

  final String? sourceSet;
  final String metric;
  final int metricVersion;
}

final class RatchetEntryRemovedViolation extends MetricStateCheckViolation {
  RatchetEntryRemovedViolation.fromJson(super.json)
    : baseCeiling = readDouble(json, 'base_ceiling'),
      super.fromJson();

  final double baseCeiling;
}

final class RatchetCeilingRaisedViolation extends MetricStateCheckViolation {
  RatchetCeilingRaisedViolation.fromJson(super.json)
    : baseCeiling = readDouble(json, 'base_ceiling'),
      headCeiling = readDouble(json, 'head_ceiling'),
      super.fromJson();

  final double baseCeiling;
  final double headCeiling;
}

final class BaselineFindingsAddedViolation extends MetricStateCheckViolation {
  BaselineFindingsAddedViolation.fromJson(super.json)
    : baseCount = readInt(json, 'base_count'),
      headCount = readInt(json, 'head_count'),
      addedCount = readInt(json, 'added_count'),
      addedIds = readStringList(json, 'added_ids'),
      super.fromJson();

  final int baseCount;
  final int headCount;
  final int addedCount;
  final List<String> addedIds;
}

class StateCheckReport extends JsonModel {
  const StateCheckReport.fromJson(super.json);

  int get schemaVersion => intOf('schema_version');

  StateCheckBase get base {
    final map = requireJsonMap(json['base'], 'base');
    return (
      ref: readString(map, 'ref'),
      mergeBase: readString(map, 'merge_base'),
    );
  }

  StateCheckHead get head => obj('head', StateCheckHead.fromJson);
  String get ratchetPath => str('ratchet_path');
  String get baselinePath => str('baseline_path');
  bool get passed => flag('passed');
  List<StateCheckViolation> get violations =>
      list('violations', StateCheckViolation.fromJson);
}
