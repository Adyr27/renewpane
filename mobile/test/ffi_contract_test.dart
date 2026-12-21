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

  test('real FFI ABI, catalog icons (87+40 with WCAG hex), currencies (160), and screenshot dashboard', () async {
    final abi = await engine.abiVersion();
    expect(abi['abi'], 1);
    expect(abi['coreVersion'], '2.0.0');

    final icons = await engine.getCatalogIcons();
    expect(icons.bySlug.length, 87 + 40);
    expect(icons.custom.length, 40);
    expect(icons.microDark.contains('<svg'), isTrue);
    // Verify Phase 1 WCAG contrast overrides flow across FFI
    expect(icons.bySlug['disney-plus']?.darkHex, isNotNull);
    expect(icons.bySlug['viu']?.lightHex, isNotNull);

    final currencies = await engine.listCurrencies();
    expect(currencies.length, 160);

    final init = await engine.initScreenshot(fixture: 'rich', today: '2026-12-15');
    expect(init.schemaVersion, 5);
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
      expect(init.schemaVersion, 5);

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

  test('real FFI E2E crypto round-trip (generate -> verify -> exportEncrypted -> importAuto) and WebDAV validation', () async {
    final tmpA = Directory.systemTemp.createTempSync('rp_e2e_a_');
    final tmpB = Directory.systemTemp.createTempSync('rp_e2e_b_');
    try {
      await engine.initFile(dbPath: '${tmpA.path}${Platform.pathSeparator}a.db');
      final gen = await engine.generateRecoveryKey();
      expect(gen.words.length, 24);
      expect(gen.verifyIndices.length, 3);

      final mnemonic = gen.words.join(' ');
      final valid = await engine.validateRecoveryKey(mnemonic);
      expect(valid.valid, isTrue);

      final checks = [
        for (final idx in gen.verifyIndices)
          {'index': idx, 'word': gen.words[idx - 1]},
      ];
      final verified = await engine.verifyRecoveryWords(mnemonic, checks);
      expect(verified, isTrue);

      final sAfter = await engine.getSettings();
      expect(sAfter.e2eKeyVerified, isTrue);

      await engine.upsertSub({
        'name': 'Proton Duo',
        'serviceSlug': 'proton',
        'category': 'cloud',
        'amountMinor': 1499,
        'currencyCode': 'USD',
        'cycle': {'kind': 'monthly', 'dayOfMonth': 12, 'anchorDate': '2026-12-12'},
        'notes': 'Encrypted sync test',
      }, '2026-12-15');

      final exported = await engine.exportEncryptedVault(
        mnemonic: mnemonic,
        exportedAt: '2026-12-15T10:00:00Z',
        today: '2026-12-15',
      );
      expect(exported.count, 1);
      expect(exported.fileName, 'renewpane-vault-2026-12-15.renewpane');
      final rawBytes = base64Decode(exported.bytesBase64);
      expect(ascii.decode(rawBytes.sublist(0, 4)), 'RPNV');

      // Import into fresh DB B
      await engine.initFile(dbPath: '${tmpB.path}${Platform.pathSeparator}b.db');
      final imported = await engine.importAutoVault(
        bytesBase64: exported.bytesBase64,
        mnemonic: mnemonic,
      );
      expect(imported.format, 'rpnv_v1');
      expect(imported.added, 1);
      final subsB = await engine.listSubs('2026-12-15');
      expect(subsB.single.name, 'Proton Duo');

      // WebDAV URL validation
      final okHttps = await engine.webdavValidateUrl('https://cloud.example.com/remote.php/dav/files/user');
      expect(okHttps.allowed, isTrue);
      final badHttp = await engine.webdavValidateUrl('http://example.com/webdav');
      expect(badHttp.allowed, isFalse);
      final badMeta = await engine.webdavValidateUrl('http://169.254.169.254/latest/meta-data');
      expect(badMeta.allowed, isFalse);
    } finally {
      await engine.close();
      tmpA.deleteSync(recursive: true);
      tmpB.deleteSync(recursive: true);
    }
  });
}
