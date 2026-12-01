import 'dart:io';

import 'package:codeint/codeint.dart';
import 'package:codeint/src/binary_resolver.dart' show dartLauncherGuardEnv;

Future<void> main(List<String> arguments) async {
  if (Platform.environment[dartLauncherGuardEnv] == '1') {
    stderr.writeln(
      'Refusing recursive invocation of the Dart codeint launcher. '
      'Set CODEINT_BIN to a native codeint binary or run `dart run codeint:install`.',
    );
    exitCode = 2;
    return;
  }
  try {
    final binary = await ensureBinary();
    final process = await Process.start(
      binary,
      arguments,
      environment: <String, String>{
        ...Platform.environment,
        dartLauncherGuardEnv: '1',
      },
      mode: ProcessStartMode.inheritStdio,
    );
    exitCode = await process.exitCode;
  } on CodeintError catch (error) {
    stderr.writeln(error.message);
    exitCode = error.exitCode ?? 2;
  } on ProcessException catch (error) {
    stderr.writeln('Failed to execute codeint binary: ${error.message}');
    exitCode = 2;
  }
}
