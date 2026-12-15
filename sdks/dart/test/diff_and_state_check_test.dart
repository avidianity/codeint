import 'dart:convert';
import 'dart:io';

import 'package:codeint/codeint.dart';
import 'package:test/test.dart';

import 'test_helpers.dart';

void main() {
  final binaryPath = resolveTestCodeintBinary();

  group('StateCheckReport model parsing', () {
    test('parses base, both head kinds, and all 4 violation kinds', () {
      final workingTreeReport = StateCheckReport.fromJson(<String, Object?>{
        'schema_version': 1,
        'base': <String, Object?>{
          'ref': 'origin/main',
          'merge_base': 'abc123',
        },
        'head': <String, Object?>{'kind': 'working_tree'},
        'ratchet_path': '.codeint/ratchet.json',
        'baseline_path': '.codeint/baseline.json',
        'passed': false,
        'violations': <Object?>[
          <String, Object?>{
            'kind': 'ratchet_file_deleted',
            'path': '.codeint/ratchet.json',
          },
          <String, Object?>{
            'kind': 'ratchet_entry_removed',
            'source_set': 'production',
            'metric': 'duplication',
            'base_ceiling': 0.1,
            'metric_version': 2,
          },
          <String, Object?>{
            'kind': 'ratchet_ceiling_raised',
            'source_set': 'production',
            'metric': 'erosion',
            'base_ceiling': 0.2,
            'head_ceiling': 0.35,
            'metric_version': 1,
          },
          <String, Object?>{
            'kind': 'baseline_findings_added',
            'source_set': 'production',
            'metric': 'erosion',
            'base_count': 1,
            'head_count': 2,
            'added_count': 1,
            'added_ids': <Object?>['f2'],
            'metric_version': 1,
          },
        ],
      });

      expect(workingTreeReport.schemaVersion, equals(1));
      expect(workingTreeReport.base.ref, equals('origin/main'));
      expect(workingTreeReport.base.mergeBase, equals('abc123'));
      expect(workingTreeReport.head.isWorkingTree, isTrue);
      expect(workingTreeReport.head.isCommit, isFalse);
      expect(workingTreeReport.head.ref, isNull);
      expect(workingTreeReport.head.commit, isNull);
      expect(workingTreeReport.ratchetPath, equals('.codeint/ratchet.json'));
      expect(workingTreeReport.baselinePath, equals('.codeint/baseline.json'));
      expect(workingTreeReport.passed, isFalse);
      expect(workingTreeReport.violations, hasLength(4));

      final deleted =
          workingTreeReport.violations[0] as RatchetFileDeletedViolation;
      expect(deleted.kind, equals('ratchet_file_deleted'));
      expect(deleted.path, equals('.codeint/ratchet.json'));

      final removed =
          workingTreeReport.violations[1] as RatchetEntryRemovedViolation;
      expect(removed.kind, equals('ratchet_entry_removed'));
      expect(removed.sourceSet, equals('production'));
      expect(removed.metric, equals('duplication'));
      expect(removed.baseCeiling, equals(0.1));
      expect(removed.metricVersion, equals(2));

      final raised =
          workingTreeReport.violations[2] as RatchetCeilingRaisedViolation;
      expect(raised.kind, equals('ratchet_ceiling_raised'));
      expect(raised.sourceSet, equals('production'));
      expect(raised.metric, equals('erosion'));
      expect(raised.baseCeiling, equals(0.2));
      expect(raised.headCeiling, equals(0.35));
      expect(raised.metricVersion, equals(1));

      final added =
          workingTreeReport.violations[3] as BaselineFindingsAddedViolation;
      expect(added.kind, equals('baseline_findings_added'));
      expect(added.sourceSet, equals('production'));
      expect(added.metric, equals('erosion'));
      expect(added.baseCount, equals(1));
      expect(added.headCount, equals(2));
      expect(added.addedCount, equals(1));
      expect(added.addedIds, equals(<String>['f2']));
      expect(added.metricVersion, equals(1));

      final commitReport = StateCheckReport.fromJson(<String, Object?>{
        'schema_version': 1,
        'base': <String, Object?>{'ref': 'main', 'merge_base': 'abc123'},
        'head': <String, Object?>{
          'kind': 'commit',
          'ref': 'HEAD',
          'commit': 'def456',
        },
        'ratchet_path': '.codeint/ratchet.json',
        'baseline_path': '.codeint/baseline.json',
        'passed': true,
        'violations': const <Object?>[],
      });
      expect(commitReport.head.isCommit, isTrue);
      expect(commitReport.head.isWorkingTree, isFalse);
      expect(commitReport.head.ref, equals('HEAD'));
      expect(commitReport.head.commit, equals('def456'));
    });

    test('rejects unknown head kind and violation kind', () {
      expect(
        () => StateCheckHead.fromJson(<String, Object?>{'kind': 'unknown'}),
        throwsA(isA<CodeintError>()),
      );
      expect(
        () =>
            StateCheckViolation.fromJson(<String, Object?>{'kind': 'unknown'}),
        throwsA(isA<CodeintError>()),
      );
    });
  });

  group('CodeintClient diff format, renameThreshold, and stateCheck', () {
    late Directory repo;
    late CodeintClient client;

    setUp(() async {
      repo = await createSampleRepo();
      client = _clientForRepo(repo, binaryPath);
    });

    tearDown(() => _deleteIfPresent(repo));

    test(
      'diff returns null rendered by default and exact rendered output for all 6 formats',
      () async {
        await writeRepoFile(
          repo,
          'src/verbose.ts',
          'export function checkFlag(v: boolean): boolean {\n'
              '  return v ? true : false;\n'
              '}\n',
        );

        final defaultDiff = await client.diff('HEAD');
        expect(defaultDiff.rendered, isNull);
        expect(
          defaultDiff.report.sourceSets['production']!.verbosity.added,
          hasLength(1),
        );

        final jsonOnlyOut = await client.diff(
          'HEAD',
          const DiffOptions(output: 'diff-only.json'),
        );
        expect(jsonOnlyOut.rendered, isNull);
        expect(
          jsonOnlyOut.report.sourceSets['production']!.verbosity.added,
          hasLength(1),
        );
        expect(
          File('${repo.path}${Platform.pathSeparator}diff-only.json')
              .existsSync(),
          isTrue,
        );

        expect(ReportRenderFormat.values, hasLength(6));
        expect(
          ReportRenderFormat.values.map((format) => format.cliValue),
          contains('codeclimate'),
        );
        for (final format in ReportRenderFormat.values) {
          final direct = await Process.run(
            binaryPath,
            <String>['diff', 'HEAD', '--format', format.cliValue],
            workingDirectory: repo.path,
          );
          expect(direct.exitCode, anyOf(equals(0), equals(1)));
          final expectedOutput = direct.stdout.toString();

          final formatted = await client.diff(
            'HEAD',
            DiffOptions(format: format),
          );
          expect(formatted.rendered, isNotNull);
          expect(formatted.rendered, isNotEmpty);
          expect(formatted.rendered, equals(expectedOutput));
          expect(
            formatted.report.sourceSets['production']!.verbosity.added,
            hasLength(1),
          );

          final outFileName = 'diff-${format.cliValue}.out';
          final withOutput = await client.diff(
            'HEAD',
            DiffOptions(format: format, output: outFileName),
          );
          expect(withOutput.rendered, equals(expectedOutput));
          expect(
            File('${repo.path}${Platform.pathSeparator}$outFileName')
                .readAsStringSync(),
            equals(expectedOutput),
          );
          expect(
            withOutput.report.sourceSets['production']!.verbosity.added,
            hasLength(1),
          );
        }
      },
    );

    test(
      'diff with format invokes diff analysis once and pipes JSON to report',
      () async {
        if (Platform.isWindows) {
          return;
        }
        await writeRepoFile(
          repo,
          'src/verbose.ts',
          'export function checkFlag(v: boolean): boolean {\n'
              '  return v ? true : false;\n'
              '}\n',
        );
        final wrapperDir = await createTempDir('diff_wrapper');
        addTearDown(() => wrapperDir.delete(recursive: true));
        final callLog = File('${wrapperDir.path}/calls.txt');
        final wrapper = File('${wrapperDir.path}/codeint');
        await wrapper.writeAsString(
          '#!/bin/sh\n'
          'printf "%s\\n" "\$1" >> "${callLog.path}"\n'
          'exec "$binaryPath" "\$@"\n',
        );
        await Process.run('chmod', <String>['0755', wrapper.path]);

        final wrappedClient = CodeintClient(
          cwd: repo.path,
          binaryPath: wrapper.path,
          allowDownload: false,
        );
        final outcome = await wrappedClient.diff(
          'HEAD',
          const DiffOptions(format: ReportRenderFormat.markdown, all: true),
        );
        expect(outcome.rendered, isNotNull);
        expect(outcome.rendered, contains('Production'));
        expect(
          await callLog.readAsLines(),
          equals(<String>['diff', 'report']),
        );
      },
    );

    test('diff forwards renameThreshold 50 vs 0 and rejects > 100', () async {
      const verboseSource =
          'export function checkFlag(v: boolean): boolean {\n'
          '  return v ? true : false;\n'
          '}\n';
      await writeRepoFile(repo, 'src/original.ts', verboseSource);
      await runGit(repo, const <String>['add', '-A']);
      await runGit(repo, const <String>['commit', '-m', 'add verbose']);

      await File('${repo.path}${Platform.pathSeparator}src/original.ts')
          .delete();
      await writeRepoFile(repo, 'src/renamed.ts', verboseSource);

      final withRenames = await client.diff(
        'HEAD',
        const DiffOptions(renameThreshold: 50),
      );
      expect(
        withRenames.report.sourceSets['production']!.verbosity.added,
        isEmpty,
      );

      final withoutRenames = await client.diff(
        'HEAD',
        const DiffOptions(renameThreshold: 0),
      );
      final added =
          withoutRenames.report.sourceSets['production']!.verbosity.added;
      expect(added, hasLength(1));
      expect(added.single.path, equals('src/renamed.ts'));

      await expectLater(
        client.diff('HEAD', const DiffOptions(renameThreshold: 101)),
        throwsA(
          isA<CodeintError>().having((e) => e.exitCode, 'exitCode', equals(2)),
        ),
      );
    });

    test(
      'stateCheck covers pass, violations, headRef, renameThreshold, output, and error',
      () async {
        await _writeStateFiles(
          repo,
          erosionCeiling: 0.2,
          includeDuplication: true,
          findings: const <Map<String, Object?>>[
            <String, Object?>{
              'id': 'f1',
              'content': '0000000000000001',
              'line': 1,
            },
          ],
        );
        await runGit(repo, const <String>['add', '-A']);
        await runGit(repo, const <String>['commit', '-m', 'add state files']);

        final passing = await client.stateCheck('HEAD');
        expect(passing.passed, isTrue);
        expect(passing.exitCode, equals(0));
        expect(passing.failures, isEmpty);
        expect(passing.rendered, isNull);
        expect(passing.report.passed, isTrue);
        expect(passing.report.violations, isEmpty);
        expect(passing.report.head.isWorkingTree, isTrue);

        final withPath = await client.stateCheck(
          'HEAD',
          const StateCheckOptions(path: 'src'),
        );
        expect(withPath.passed, isTrue);
        expect(withPath.exitCode, equals(0));
        expect(withPath.report.passed, isTrue);

        await _writeStateFiles(
          repo,
          erosionCeiling: 0.35,
          findings: const <Map<String, Object?>>[
            <String, Object?>{
              'id': 'f1',
              'content': '0000000000000001',
              'line': 1,
            },
            <String, Object?>{
              'id': 'f2',
              'content': '0000000000000002',
              'line': 2,
            },
          ],
        );

        final violationOut = await client.stateCheck(
          'HEAD',
          const StateCheckOptions(output: 'state-check.json'),
        );
        expect(violationOut.passed, isFalse);
        expect(violationOut.exitCode, equals(1));
        expect(violationOut.failures, isNotEmpty);
        expect(violationOut.rendered, isNull);
        expect(violationOut.report.passed, isFalse);
        expect(
          violationOut.report.violations.whereType<RatchetCeilingRaisedViolation>(),
          hasLength(1),
        );
        expect(
          violationOut.report.violations.whereType<RatchetEntryRemovedViolation>(),
          hasLength(1),
        );
        expect(
          violationOut.report.violations.whereType<BaselineFindingsAddedViolation>(),
          hasLength(1),
        );
        expect(
          File('${repo.path}${Platform.pathSeparator}state-check.json')
              .existsSync(),
          isTrue,
        );

        await runGit(repo, const <String>['add', '-A']);
        await runGit(repo, const <String>['commit', '-m', 'commit violations']);
        final headChecked = await client.stateCheck(
          'HEAD~1',
          const StateCheckOptions(headRef: 'HEAD', renameThreshold: 0),
        );
        expect(headChecked.passed, isFalse);
        expect(headChecked.exitCode, equals(1));
        expect(headChecked.report.head.isCommit, isTrue);
        expect(headChecked.report.head.ref, equals('HEAD'));

        await expectLater(
          client.stateCheck('refs/heads/does-not-exist'),
          throwsA(
            isA<CodeintError>()
                .having((e) => e.exitCode, 'exitCode', equals(2))
                .having((e) => e.stderr, 'stderr', isNotEmpty),
          ),
        );
      },
    );
  });
}

CodeintClient _clientForRepo(Directory repo, String binaryPath) =>
    CodeintClient(cwd: repo.path, binaryPath: binaryPath, allowDownload: false);

Future<void> _deleteIfPresent(Directory repo) async {
  if (await repo.exists()) {
    await repo.delete(recursive: true);
  }
}

Future<void> _writeStateFiles(
  Directory repo, {
  required double erosionCeiling,
  bool includeDuplication = false,
  required List<Map<String, Object?>> findings,
}) async {
  final prodRatchet = <String, Object?>{
    'erosion': <String, Object?>{
      'ceiling': erosionCeiling,
      'metric_version': 1,
    },
    if (includeDuplication)
      'duplication': <String, Object?>{'ceiling': 0.1, 'metric_version': 2},
  };
  await writeRepoFile(
    repo,
    '.codeint/ratchet.json',
    jsonEncode(<String, Object?>{
      'schema_version': 1,
      'source_sets': <String, Object?>{'production': prodRatchet},
    }),
  );
  await writeRepoFile(
    repo,
    '.codeint/baseline.json',
    jsonEncode(<String, Object?>{
      'schema_version': 2,
      'source_sets': <String, Object?>{
        'production': <String, Object?>{
          'erosion': <String, Object?>{
            'metric_version': 1,
            'findings': findings,
          },
        },
      },
    }),
  );
}
