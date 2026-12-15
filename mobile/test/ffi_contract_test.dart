import 'dart:convert';
import 'dart:io';
import 'package:flutter_test/flutter_test.dart';
import 'package:renewpane/core/ffi/dto.dart';
import 'package:renewpane/core/ffi/engine.dart';

void main() {
  late FfiEngine engine;

  setUp(() {
    engine = FfiEngine();
  });

  tearDown(() async {
    await engine.close();
  });

  test('real FFI ABI, catalog icons (87+40), currencies (160), and screenshot dashboard', () async {
    final abi = await engine.abiVersion();
    expect(abi['abi'], 1);
    expect(abi['coreVersion'], '1.3.0');

    final icons = await engine.getCatalogIcons();
    expect(icons.bySlug.length, 87 + 40);
    expect(icons.custom.length, 40);
    expect(icons.microDark.contains('<svg'), isTrue);

    final currencies = await engine.listCurrencies();
    expect(currencies.length, 160);

    final init = await engine.initScreenshot(fixture: 'rich', today: '2026-12-15');
    expect(init.schemaVersion, 4);
    expect(init.abi, 1);

    final home = await engine.getDashboardHome('2026-12-15');
    expect(home.billCount, greaterThanOrEqualTo(11));
    expect(home.trialAlerts.isNotEmpty, isTrue);

    final cal = await engine.getCalendarMonth(2026, 12, '2026-12-15');
    expect(cal.title, 'December 2026');
    expect(cal.daysInMonth, 31);
    expect(cal.days.isNotEmpty, isTrue);

    final bills = await engine.listBills(query: 'net', filter: 'all', today: '2026-12-15');
    expect(bills.items.any((s) => s.name.contains('Netflix')), isTrue);

    final payday = await engine.getPaydaySplit(2026, 12, '2026-12-15');
    expect(payday.buckets.length, 2);

    final planRaw = await engine.planAlertsRaw(nowLocal: '2026-12-15T10:00:00');
    final plan = jsonDecode(planRaw) as Map<String, dynamic>;
    expect(plan['version'], 1);
  });

  test('real FFI file DB fresh install onboarding flow and upsert validation', () async {
    final tmpDir = Directory.systemTemp.createTempSync('renewpane_dart_ffi_');
    final dbPath = '${tmpDir.path}${Platform.pathSeparator}test.db';
    try {
      final init = await engine.initFile(dbPath: dbPath);
      expect(init.isFreshInstall, isTrue);

      final s = await engine.getSettings();
      expect(s.onboardingStep, OnboardingStep.pickCurrency);

      expect(
        () => engine.upsertSub({
          'name': 'Bad',
          'category': 'streaming',
          'amountMinor': -5,
          'currencyCode': 'USD',
          'cycle': {'kind': 'monthly', 'dayOfMonth': 15, 'anchorDate': '2026-12-15'},
        }, '2026-12-15'),
        throwsA(isA<RenewpaneException>()),
      );

      final samples = await engine.loadSamples('2026-12-15');
      expect(samples.length, 3);
      final after = await engine.getSettings();
      expect(after.onboardingStep, OnboardingStep.completed);

      final removed = await engine.clearSamples();
      expect(removed, 3);
    } finally {
      await engine.close();
      tmpDir.deleteSync(recursive: true);
    }
  });
}
