import 'dart:io';
import 'package:integration_test/integration_test_driver_extended.dart';

final String _outDir =
    Platform.environment['RENEWPANE_SHOT_DIR'] ?? 'screenshots-android';

Future<void> main() async {
  await integrationDriver(
    onScreenshot: (String name, List<int> bytes, [Map<String, Object?>? args]) async {
      final file = File('$_outDir${Platform.pathSeparator}$name.png');
      file.createSync(recursive: true);
      file.writeAsBytesSync(bytes);
      return true;
    },
  );
}
