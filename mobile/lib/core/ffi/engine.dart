import 'dart:convert';
import 'dart:ffi';
import 'dart:isolate';
import 'package:ffi/ffi.dart';
import 'bindings.dart';
import 'dto.dart';

abstract class EngineApi {
  Future<InitResult> initFile({
    required String dbPath,
    String? catalogCachePath,
  });
  Future<InitResult> initScreenshot({
    required String fixture,
    required String today,
  });
  Future<void> close();
  Future<Map<String, dynamic>> abiVersion();

  Future<AppSettings> getSettings();
  Future<AppSettings> updateSettings(Map<String, dynamic> patch);

  Future<AppSettings> setOnboardingStep(String step);
  Future<List<SubscriptionItem>> loadSamples(String today);
  Future<int> clearSamples();

  Future<List<SubscriptionItem>> listSubs(String today);
  Future<SubscriptionItem> upsertSub(
      Map<String, dynamic> draft, String today);
  Future<bool> deleteSub(String id);
  Future<SubscriptionItem> queueCancel(String id, String today);
  Future<SubscriptionItem> markCancelled(String id, String today);
  Future<SubscriptionItem> convertTrial(String id, String today);
  Future<SubscriptionItem> reactivateSub(String id, String today);

  Future<HomeDashboard> getDashboardHome(String today);
  Future<CalendarMonth> getCalendarMonth(int year, int month, String today);
  Future<BillsListResult> listBills({
    required String query,
    required String filter,
    required String today,
  });
  Future<PaydaySplitResult> getPaydaySplit(int year, int month, String today);

  Future<List<CatalogServiceSummary>> searchCatalog({
    required String query,
    required String category,
  });
  Future<CatalogServiceDetail> getCatalogService(String slug);
  Future<CatalogIconBundle> getCatalogIcons();
  Future<int> applyRemoteCatalog(String rawJson);

  Future<FxStatus> getFxStatus(String nowUtc);
  Future<void> applyRemoteFx(String rawJson, String fetchedAt);
  Future<List<CurrencyInfo>> listCurrencies();

  Future<BackupExportResult> exportBackup(String exportedAt, String today);
  Future<BackupImportResult> importBackup(String rawJson);

  Future<String> planAlertsRaw({
    required String nowLocal,
    int horizonDays = 120,
    int maxAlarms = 64,
  });
  Future<void> ackAlert({
    required String action,
    required String subscriptionId,
    required String alertType,
    required String targetDate,
  });

  Future<UpdateCheckResult> parseUpdateLocation(String location);
  Future<NetCheckResult> netCheck(String url);
  Future<String> validateCancelUrl(String url);

  // v2.0.0 E2E Crypto & Encrypted Vault
  Future<GeneratedKeyResult> generateRecoveryKey();
  Future<KeyValidationResult> validateRecoveryKey(String mnemonic);
  Future<bool> verifyRecoveryWords(
    String mnemonic,
    List<Map<String, dynamic>> checks,
  );
  Future<EncryptedExportResult> exportEncryptedVault({
    required String mnemonic,
    required String exportedAt,
    required String today,
  });
  Future<VaultImportResult> importAutoVault({
    required String bytesBase64,
    String? mnemonic,
  });

  // v2.0.0 Local-First Sync
  Future<WifiHostInfo> wifiStartHost({int timeoutSecs = 120});
  Future<WifiHostStatus> wifiPollHost(String sessionId);
  Future<bool> wifiStopHost(String sessionId);
  Future<WifiJoinResult> wifiJoin(String uri);
  Future<FolderMergeResult> folderMergeBytes({
    String? remoteBytesBase64,
    required String mnemonic,
  });
  Future<WebDavValidateResult> webdavValidateUrl(String url);
  Future<WebDavSyncResult> webdavSyncNow({
    required String url,
    required String username,
    required String password,
    required String mnemonic,
  });
}

Map<String, dynamic> _callSync(
  RenewpaneBindings bindings,
  String method,
  Map<String, dynamic> req,
) {
  final mBytes = utf8.encode(method);
  final rBytes = utf8.encode(jsonEncode(req));
  final mp = malloc<Uint8>(mBytes.length);
  final rp = malloc<Uint8>(rBytes.length);
  Pointer<Utf8> out = nullptr;
  try {
    mp.asTypedList(mBytes.length).setAll(0, mBytes);
    rp.asTypedList(rBytes.length).setAll(0, rBytes);
    out = bindings.call(mp, mBytes.length, rp, rBytes.length);
    final env = jsonDecode(out.toDartString()) as Map<String, dynamic>;
    if (env['ok'] == true) {
      return (env['data'] as Map).cast<String, dynamic>();
    }
    throw RenewpaneException(
      env['code'] as String? ?? 'internal',
      env['error'] as String? ?? 'Something went wrong.',
    );
  } finally {
    malloc.free(mp);
    malloc.free(rp);
    if (out != nullptr) {
      bindings.freeString(out);
    }
  }
}

class FfiEngine implements EngineApi {
  FfiEngine() : _bindings = RenewpaneBindings.open();

  final RenewpaneBindings _bindings;

  Map<String, dynamic> _call(String method, Map<String, dynamic> req) =>
      _callSync(_bindings, method, req);

  @override
  Future<Map<String, dynamic>> abiVersion() async {
    final out = _bindings.abiVersion();
    try {
      final env = jsonDecode(out.toDartString()) as Map<String, dynamic>;
      if (env['ok'] == true) {
        return (env['data'] as Map).cast<String, dynamic>();
      }
      throw RenewpaneException(
        env['code'] as String? ?? 'internal',
        env['error'] as String? ?? 'Something went wrong.',
      );
    } finally {
      _bindings.freeString(out);
    }
  }

  @override
  Future<InitResult> initFile({
    required String dbPath,
    String? catalogCachePath,
  }) async {
    return InitResult.fromJson(_call('engine.init', {
      'mode': 'file',
      'dbPath': dbPath,
      'catalogCachePath': catalogCachePath,
    }));
  }

  @override
  Future<InitResult> initScreenshot({
    required String fixture,
    required String today,
  }) async {
    return InitResult.fromJson(_call('engine.init', {
      'mode': 'screenshot',
      'fixture': fixture,
      'today': today,
    }));
  }

  @override
  Future<void> close() async {
    _call('engine.close', const {});
  }

  @override
  Future<AppSettings> getSettings() async =>
      AppSettings.fromJson(_call('settings.get', const {}));

  @override
  Future<AppSettings> updateSettings(Map<String, dynamic> patch) async =>
      AppSettings.fromJson(_call('settings.update', {'patch': patch}));

  @override
  Future<AppSettings> setOnboardingStep(String step) async =>
      AppSettings.fromJson(_call('onboarding.set', {'step': step}));

  @override
  Future<List<SubscriptionItem>> loadSamples(String today) async {
    final res = _call('onboarding.loadSamples', {'today': today});
    return (res['subscriptions'] as List)
        .map((e) =>
            SubscriptionItem.fromJson((e as Map).cast<String, dynamic>()))
        .toList();
  }

  @override
  Future<int> clearSamples() async {
    final res = _call('onboarding.clearSamples', const {});
    return (res['removed'] as num).toInt();
  }

  @override
  Future<List<SubscriptionItem>> listSubs(String today) async {
    final res = _call('subs.list', {'today': today});
    return (res['items'] as List)
        .map((e) =>
            SubscriptionItem.fromJson((e as Map).cast<String, dynamic>()))
        .toList();
  }

  @override
  Future<SubscriptionItem> upsertSub(
      Map<String, dynamic> draft, String today) async {
    return SubscriptionItem.fromJson(
        _call('subs.upsert', {'draft': draft, 'today': today}));
  }

  @override
  Future<bool> deleteSub(String id) async {
    final res = _call('subs.delete', {'id': id});
    return res['deleted'] as bool? ?? false;
  }

  @override
  Future<SubscriptionItem> queueCancel(String id, String today) async =>
      SubscriptionItem.fromJson(
          _call('subs.queueCancel', {'id': id, 'today': today}));

  @override
  Future<SubscriptionItem> markCancelled(String id, String today) async =>
      SubscriptionItem.fromJson(
          _call('subs.markCancelled', {'id': id, 'today': today}));

  @override
  Future<SubscriptionItem> convertTrial(String id, String today) async =>
      SubscriptionItem.fromJson(
          _call('subs.convertTrial', {'id': id, 'today': today}));

  @override
  Future<SubscriptionItem> reactivateSub(String id, String today) async =>
      SubscriptionItem.fromJson(
          _call('subs.reactivate', {'id': id, 'today': today}));

  @override
  Future<HomeDashboard> getDashboardHome(String today) async =>
      HomeDashboard.fromJson(_call('dashboard.home', {'today': today}));

  @override
  Future<CalendarMonth> getCalendarMonth(
          int year, int month, String today) async =>
      CalendarMonth.fromJson(_call('calendar.month', {
        'year': year,
        'month': month,
        'today': today,
      }));

  @override
  Future<BillsListResult> listBills({
    required String query,
    required String filter,
    required String today,
  }) async =>
      BillsListResult.fromJson(_call('bills.list', {
        'query': query,
        'filter': filter,
        'today': today,
      }));

  @override
  Future<PaydaySplitResult> getPaydaySplit(
          int year, int month, String today) async =>
      PaydaySplitResult.fromJson(_call('payday.split', {
        'year': year,
        'month': month,
        'today': today,
      }));

  @override
  Future<List<CatalogServiceSummary>> searchCatalog({
    required String query,
    required String category,
  }) async {
    final res = _call('catalog.search', {
      'query': query,
      'category': category,
    });
    return (res['services'] as List)
        .map((e) =>
            CatalogServiceSummary.fromJson((e as Map).cast<String, dynamic>()))
        .toList();
  }

  @override
  Future<CatalogServiceDetail> getCatalogService(String slug) async =>
      CatalogServiceDetail.fromJson(_call('catalog.service', {'slug': slug}));

  @override
  Future<CatalogIconBundle> getCatalogIcons() async =>
      CatalogIconBundle.fromJson(_call('catalog.icons', const {}));

  @override
  Future<int> applyRemoteCatalog(String rawJson) async {
    final res = _call('catalog.applyRemote', {'rawJson': rawJson});
    return (res['revision'] as num).toInt();
  }

  @override
  Future<FxStatus> getFxStatus(String nowUtc) async =>
      FxStatus.fromJson(_call('fx.get', {'nowUtc': nowUtc}));

  @override
  Future<void> applyRemoteFx(String rawJson, String fetchedAt) async {
    _call('fx.applyRemote', {'rawJson': rawJson, 'fetchedAt': fetchedAt});
  }

  @override
  Future<List<CurrencyInfo>> listCurrencies() async {
    final res = _call('currencies.list', const {});
    return (res['currencies'] as List)
        .map((e) => CurrencyInfo.fromJson((e as Map).cast<String, dynamic>()))
        .toList();
  }

  @override
  Future<BackupExportResult> exportBackup(
      String exportedAt, String today) async {
    final res = await Isolate.run(() {
      final b = RenewpaneBindings.open();
      return _callSync(b, 'backup.export', {
        'exportedAt': exportedAt,
        'today': today,
      });
    });
    return BackupExportResult.fromJson(res);
  }

  @override
  Future<BackupImportResult> importBackup(String rawJson) async {
    final res = await Isolate.run(() {
      final b = RenewpaneBindings.open();
      return _callSync(b, 'backup.import', {'rawJson': rawJson});
    });
    return BackupImportResult.fromJson(res);
  }

  @override
  Future<String> planAlertsRaw({
    required String nowLocal,
    int horizonDays = 120,
    int maxAlarms = 64,
  }) async {
    final res = _call('alerts.plan', {
      'nowLocal': nowLocal,
      'horizonDays': horizonDays,
      'maxAlarms': maxAlarms,
    });
    return jsonEncode(res);
  }

  @override
  Future<void> ackAlert({
    required String action,
    required String subscriptionId,
    required String alertType,
    required String targetDate,
  }) async {
    _call('alerts.ack', {
      'action': action,
      'subscriptionId': subscriptionId,
      'alertType': alertType,
      'targetDate': targetDate,
    });
  }

  @override
  Future<UpdateCheckResult> parseUpdateLocation(String location) async =>
      UpdateCheckResult.fromJson(
          _call('update.parseLocation', {'location': location}));

  @override
  Future<NetCheckResult> netCheck(String url) async =>
      NetCheckResult.fromJson(_call('net.check', {'url': url}));

  @override
  Future<String> validateCancelUrl(String url) async {
    final res = _call('url.validateCancel', {'url': url});
    return res['url'] as String;
  }

  // ---- v2.0.0 E2E Crypto & Sync (Argon2id + Network offloaded to Isolate.run) ----

  @override
  Future<GeneratedKeyResult> generateRecoveryKey() async =>
      GeneratedKeyResult.fromJson(_call('crypto.generateKey', const {}));

  @override
  Future<KeyValidationResult> validateRecoveryKey(String mnemonic) async =>
      KeyValidationResult.fromJson(
          _call('crypto.validateKey', {'mnemonic': mnemonic}));

  @override
  Future<bool> verifyRecoveryWords(
    String mnemonic,
    List<Map<String, dynamic>> checks,
  ) async {
    final res = await Isolate.run(() {
      final b = RenewpaneBindings.open();
      return _callSync(b, 'crypto.verifyWords', {
        'mnemonic': mnemonic,
        'checks': checks,
      });
    });
    return res['verified'] as bool? ?? false;
  }

  @override
  Future<EncryptedExportResult> exportEncryptedVault({
    required String mnemonic,
    required String exportedAt,
    required String today,
  }) async {
    final res = await Isolate.run(() {
      final b = RenewpaneBindings.open();
      return _callSync(b, 'vault.exportEncrypted', {
        'mnemonic': mnemonic,
        'exportedAt': exportedAt,
        'today': today,
      });
    });
    return EncryptedExportResult.fromJson(res);
  }

  @override
  Future<VaultImportResult> importAutoVault({
    required String bytesBase64,
    String? mnemonic,
  }) async {
    final res = await Isolate.run(() {
      final b = RenewpaneBindings.open();
      return _callSync(b, 'vault.importAuto', {
        'bytesBase64': bytesBase64,
        'mnemonic': mnemonic,
      });
    });
    return VaultImportResult.fromJson(res);
  }

  @override
  Future<WifiHostInfo> wifiStartHost({int timeoutSecs = 120}) async =>
      WifiHostInfo.fromJson(
          _call('sync.wifi.startHost', {'timeoutSecs': timeoutSecs}));

  @override
  Future<WifiHostStatus> wifiPollHost(String sessionId) async =>
      WifiHostStatus.fromJson(
          _call('sync.wifi.pollHost', {'sessionId': sessionId}));

  @override
  Future<bool> wifiStopHost(String sessionId) async {
    final res = _call('sync.wifi.stopHost', {'sessionId': sessionId});
    return res['stopped'] as bool? ?? false;
  }

  @override
  Future<WifiJoinResult> wifiJoin(String uri) async {
    final res = await Isolate.run(() {
      final b = RenewpaneBindings.open();
      return _callSync(b, 'sync.wifi.join', {'uri': uri});
    });
    return WifiJoinResult.fromJson(res);
  }

  @override
  Future<FolderMergeResult> folderMergeBytes({
    String? remoteBytesBase64,
    required String mnemonic,
  }) async {
    final res = await Isolate.run(() {
      final b = RenewpaneBindings.open();
      return _callSync(b, 'sync.folder.mergeBytes', {
        'remoteBytesBase64': remoteBytesBase64,
        'mnemonic': mnemonic,
      });
    });
    return FolderMergeResult.fromJson(res);
  }

  @override
  Future<WebDavValidateResult> webdavValidateUrl(String url) async =>
      WebDavValidateResult.fromJson(
          _call('sync.webdav.validateUrl', {'url': url}));

  @override
  Future<WebDavSyncResult> webdavSyncNow({
    required String url,
    required String username,
    required String password,
    required String mnemonic,
  }) async {
    final res = await Isolate.run(() {
      final b = RenewpaneBindings.open();
      return _callSync(b, 'sync.webdav.syncNow', {
        'url': url,
        'username': username,
        'password': password,
        'mnemonic': mnemonic,
      });
    });
    return WebDavSyncResult.fromJson(res);
  }
}
