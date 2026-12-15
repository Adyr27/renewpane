import 'dart:io';
import 'package:flutter_test/flutter_test.dart';
import 'package:renewpane/core/ffi/engine.dart';

void main() {
  test('backup export excludes samples and import round-trips real bills via FFI', () async {
    final engine = FfiEngine();
    final tmpA = Directory.systemTemp.createTempSync('rp_bkp_a_');
    final tmpB = Directory.systemTemp.createTempSync('rp_bkp_b_');
    try {
      await engine.initFile(dbPath: '${tmpA.path}${Platform.pathSeparator}a.db');
      await engine.loadSamples('2026-12-15');
      await engine.upsertSub({
        'name': 'iCloud+',
        'serviceSlug': 'icloud',
        'category': 'cloud',
        'amountMinor': 299,
        'currencyCode': 'USD',
        'cycle': {'kind': 'monthly', 'dayOfMonth': 18, 'anchorDate': '2026-12-18'},
        'notes': '',
      }, '2026-12-15');

      final exported = await engine.exportBackup('2026-12-15T10:00:00Z', '2026-12-15');
      expect(exported.count, 1);
      expect(exported.json.contains('iCloud+'), isTrue);
      expect(exported.json.contains('5a3b1e00-0000-4000-8000-000000000001'), isFalse);

      await engine.initFile(dbPath: '${tmpB.path}${Platform.pathSeparator}b.db');
      final imported = await engine.importBackup(exported.json);
      expect(imported.added, 1);
      expect(imported.total, 1);
      final subs = await engine.listSubs('2026-12-15');
      expect(subs.single.name, 'iCloud+');
    } finally {
      await engine.close();
      tmpA.deleteSync(recursive: true);
      tmpB.deleteSync(recursive: true);
    }
  });
}
