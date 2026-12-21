import 'dart:async';
import 'dart:io' show Platform;
import 'package:flutter/material.dart';
import 'package:path_provider/path_provider.dart';
import '../core/alarms/alarm_sync.dart';
import '../core/config/distribution.dart';
import '../core/ffi/dto.dart';
import '../core/ffi/engine.dart';
import '../core/format/plain_time.dart';
import '../core/native/native_bridge.dart';
import '../core/net/net_gate.dart';
import '../core/update/update_checker.dart';
import '../core/widget/home_widget_sync.dart';
import '../icons/brand_icon.dart';
import '../icons/ui_icons.dart';
import '../screenshot/screenshot_mode.dart';
import '../theme/liquid_glass_shader.dart';
import '../theme/rp_tokens.dart';

class AppController extends ChangeNotifier {
  AppController({
    required this.engine,
    required this.nativeBridge,
    String? todayOverride,
    String? dbPathOverride,
  })  : _todayOverride = todayOverride,
        _dbPathOverride = dbPathOverride,
        netGate = NetGate(engine),
        alarmSync = AlarmSync(engine: engine, nativeBridge: nativeBridge) {
    updateChecker = UpdateChecker(engine: engine, netGate: netGate);
    final now = DateTime.now();
    calYear = now.year;
    calMonth = now.month;
  }

  final EngineApi engine;
  final NativeBridgeApi nativeBridge;
  final NetGate netGate;
  final AlarmSync alarmSync;
  late final UpdateChecker updateChecker;
  final String? _todayOverride;
  final String? _dbPathOverride;

  String get today => _todayOverride ?? todayIsoDate();

  bool initialized = false;
  InitResult? initResult;
  AppSettings settings = const AppSettings(
    homeCurrency: 'USD',
    glassPreset: GlassPresetId.liquidGlass,
    glassAccent: GlassAccentId.clearGlass,
    themeMode: RpThemeMode.dark,
    surfaceStyle: SurfaceStyle.liquidGlass,
    largeText: false,
    strictOffline: false,
    autoCheckUpdates: true,
    alertsEnabled: false,
    quietHoursStart: null,
    quietHoursEnd: null,
    onboardingStep: OnboardingStep.completed,
    paydaySplit: PaydaySplitConfig(enabled: false, dayA: 15, dayB: 30),
    stillUsingPrompts: true,
    privacyFrost: false,
  );
  Brightness systemBrightness = Brightness.dark;
  RpTokens tokens = RpTokens.resolveAppearance(
    RpThemeMode.dark,
    SurfaceStyle.liquidGlass,
    GlassAccentId.clearGlass,
  );

  HomeDashboard? home;
  CalendarMonth? calendar;
  late int calYear;
  late int calMonth;

  BillsListResult? bills;
  String billsQuery = '';
  String billsFilter = 'all';
  PaydaySplitResult? paydaySplit;

  List<CurrencyInfo> currencies = const [];
  FxStatus? fxStatus;
  UpdateCheckResult? updateResult;

  bool exactAlarmsAllowed = true;
  bool notificationsAllowed = false;
  bool privacyCurtainActive = false;
  bool showNotifPrePrompt = false;
  int tabIndex = 0;
  String _activeFixture = 'rich';
  bool _disposed = false;

  void _safeNotify() {
    if (!_disposed) notifyListeners();
  }

  @override
  void dispose() {
    _disposed = true;
    super.dispose();
  }

  Future<void> boot() async {
    await LiquidGlassShader.warmUp();
    final icons = await engine.getCatalogIcons();
    IconRegistry.install(icons);
    currencies = await engine.listCurrencies();

    if (kScreenshotSuite) {
      _activeFixture = 'rich';
      initResult = await engine.initScreenshot(
        fixture: _activeFixture,
        today: today,
      );
    } else if (_dbPathOverride != null) {
      initResult = await engine.initFile(
        dbPath: _dbPathOverride,
      );
    } else {
      final dir = await getApplicationSupportDirectory();
      initResult = await engine.initFile(
        dbPath: '${dir.path}/renewpane.db',
        catalogCachePath: '${dir.path}/catalog_cache.json',
      );
    }

    settings = await engine.getSettings();
    tokens = RpTokens.resolveAppearance(
      settings.themeMode,
      settings.surfaceStyle,
      settings.glassAccent,
      systemBrightness: systemBrightness,
    );
    initialized = true;

    // Pre-compile SVG PictureInfo caches asynchronously off critical path
    unawaited(IconRegistry.prewarmCommonIcons(
      isLight: tokens.isLight,
      fallbackInk: tokens.primaryInk,
    ));
    unawaited(UiIcon.prewarm([
      tokens.primaryInk,
      tokens.mutedInk,
      tokens.accentText,
      tokens.primaryCtaInk,
    ]));

    await refreshAll();
    await refreshPermissions();
    await alarmSync.resync(alertsEnabled: settings.alertsEnabled);

    if (kSelfUpdateEnabled &&
        settings.autoCheckUpdates &&
        !settings.strictOffline &&
        !kScreenshotSuite &&
        !Platform.environment.containsKey('FLUTTER_TEST')) {
      unawaited(checkForUpdates(silent: true));
    }
    _safeNotify();
  }

  Future<void> refreshPermissions() async {
    exactAlarmsAllowed = await nativeBridge.canScheduleExact();
    notificationsAllowed = await nativeBridge.notificationsEnabled();
    notifyListeners();
  }

  Future<void> refreshAll() async {
    final t = today;
    home = await engine.getDashboardHome(t);
    calendar = await engine.getCalendarMonth(calYear, calMonth, t);
    bills = await engine.listBills(
      query: billsQuery,
      filter: billsFilter,
      today: t,
    );
    if (settings.paydaySplit.enabled) {
      paydaySplit = await engine.getPaydaySplit(calYear, calMonth, t);
    } else {
      paydaySplit = null;
    }
    fxStatus = await engine.getFxStatus(
      DateTime.now().toUtc().toIso8601String(),
    );
    if (home != null) {
      unawaited(HomeWidgetSync.sync(
        dashboard: home!,
        settings: settings,
        isLight: tokens.isLight,
      ));
    }
    _safeNotify();
  }

  void setTab(int index) {
    if (tabIndex == index) return;
    tabIndex = index;
    notifyListeners();
  }

  void setPrivacyCurtain(bool active) {
    final next = active && settings.privacyFrost;
    if (privacyCurtainActive == next) return;
    privacyCurtainActive = next;
    notifyListeners();
  }

  void setSystemBrightness(Brightness b) {
    if (systemBrightness == b) return;
    systemBrightness = b;
    if (settings.themeMode == RpThemeMode.system) {
      tokens = RpTokens.resolveAppearance(
        settings.themeMode,
        settings.surfaceStyle,
        settings.glassAccent,
        systemBrightness: systemBrightness,
      );
      unawaited(IconRegistry.prewarmCommonIcons(
        isLight: tokens.isLight,
        fallbackInk: tokens.primaryInk,
      ));
      _safeNotify();
    }
  }

  Future<void> updateSettings(Map<String, dynamic> patch) async {
    final prevLight = tokens.isLight;
    settings = await engine.updateSettings(patch);
    tokens = RpTokens.resolveAppearance(
      settings.themeMode,
      settings.surfaceStyle,
      settings.glassAccent,
      systemBrightness: systemBrightness,
    );
    if (prevLight != tokens.isLight) {
      unawaited(IconRegistry.prewarmCommonIcons(
        isLight: tokens.isLight,
        fallbackInk: tokens.primaryInk,
      ));
      unawaited(UiIcon.prewarm([
        tokens.primaryInk,
        tokens.mutedInk,
        tokens.accentText,
        tokens.primaryCtaInk,
      ]));
    }
    await refreshAll();
    await alarmSync.resync(alertsEnabled: settings.alertsEnabled);
  }

  Future<void> togglePrivacyFrost() =>
      updateSettings({'privacyFrost': !settings.privacyFrost});

  Future<void> setOnboardingStep(OnboardingStep step) async {
    settings = await engine.setOnboardingStep(step.wire);
    notifyListeners();
  }

  Future<void> finishOnboardingAndMaybeAskNotifications() async {
    if (!notificationsAllowed && !kScreenshotSuite) {
      showNotifPrePrompt = true;
    }
    notifyListeners();
  }

  Future<void> dismissNotifPrePrompt({required bool turnOn}) async {
    showNotifPrePrompt = false;
    if (turnOn) {
      final granted = await nativeBridge.requestNotificationPermission();
      await refreshPermissions();
      if (granted) {
        await updateSettings({'alertsEnabled': true});
        return;
      }
    }
    notifyListeners();
  }

  Future<void> loadSamples() async {
    await engine.loadSamples(today);
    settings = await engine.getSettings();
    await refreshAll();
    await finishOnboardingAndMaybeAskNotifications();
  }

  Future<void> clearSamples() async {
    await engine.clearSamples();
    await refreshAll();
    await alarmSync.resync(alertsEnabled: settings.alertsEnabled);
  }

  Future<void> upsertBill(Map<String, dynamic> draft) async {
    final wasFirstBill = settings.onboardingStep == OnboardingStep.firstBill;
    await engine.upsertSub(draft, today);
    settings = await engine.getSettings();
    await refreshAll();
    await alarmSync.resync(alertsEnabled: settings.alertsEnabled);
    if (wasFirstBill && settings.onboardingStep == OnboardingStep.completed) {
      await finishOnboardingAndMaybeAskNotifications();
    }
  }

  Future<void> deleteBill(String id) async {
    await engine.deleteSub(id);
    await refreshAll();
    await alarmSync.resync(alertsEnabled: settings.alertsEnabled);
  }

  Future<void> queueCancel(String id) async {
    await engine.queueCancel(id, today);
    await refreshAll();
    await alarmSync.resync(alertsEnabled: settings.alertsEnabled);
  }

  Future<void> markCancelled(String id) async {
    await engine.markCancelled(id, today);
    await refreshAll();
    await alarmSync.resync(alertsEnabled: settings.alertsEnabled);
  }

  Future<void> reactivateBill(String id) async {
    await engine.reactivateSub(id, today);
    await refreshAll();
    await alarmSync.resync(alertsEnabled: settings.alertsEnabled);
  }

  Future<void> keepTrialFromAlert(SubscriptionItem sub) async {
    await engine.ackAlert(
      action: 'keep',
      subscriptionId: sub.id,
      alertType: 'still_using_keep',
      targetDate: sub.view.nextDueDate,
    );
    await alarmSync.resync(alertsEnabled: settings.alertsEnabled);
    await refreshAll();
  }

  Future<void> prevMonth() async {
    if (calMonth == 1) {
      calYear -= 1;
      calMonth = 12;
    } else {
      calMonth -= 1;
    }
    calendar = await engine.getCalendarMonth(calYear, calMonth, today);
    if (settings.paydaySplit.enabled) {
      paydaySplit = await engine.getPaydaySplit(calYear, calMonth, today);
    }
    notifyListeners();
  }

  Future<void> nextMonth() async {
    if (calMonth == 12) {
      calYear += 1;
      calMonth = 1;
    } else {
      calMonth += 1;
    }
    calendar = await engine.getCalendarMonth(calYear, calMonth, today);
    if (settings.paydaySplit.enabled) {
      paydaySplit = await engine.getPaydaySplit(calYear, calMonth, today);
    }
    notifyListeners();
  }

  Future<void> setBillsFilter({String? query, String? filter}) async {
    billsQuery = query ?? billsQuery;
    billsFilter = filter ?? billsFilter;
    bills = await engine.listBills(
      query: billsQuery,
      filter: billsFilter,
      today: today,
    );
    notifyListeners();
  }

  Future<void> checkForUpdates({bool silent = false}) async {
    final res =
        await updateChecker.check(strictOffline: settings.strictOffline);
    updateResult = res;
    if (!silent || res != null) {
      _safeNotify();
    }
  }

  Future<void> refreshCatalogAndFx() async {
    if (settings.strictOffline) {
      throw RenewpaneException(
        'offline_blocked',
        'Strict Offline Mode is on, so Renewpane did not go online.',
      );
    }
    final fxRes = await netGate.get(
      Uri.parse('https://open.er-api.com/v6/latest/USD'),
      strictOffline: settings.strictOffline,
      maxBytes: 256 * 1024,
    );
    if (fxRes.ok && fxRes.body != null) {
      await engine.applyRemoteFx(
        fxRes.body!,
        DateTime.now().toUtc().toIso8601String(),
      );
    }

    final catRes = await netGate.get(
      Uri.parse(
          'https://raw.githubusercontent.com/Adyr27/renewpane/main/crates/renewpane-core/src/catalog/catalog.json'),
      strictOffline: settings.strictOffline,
      maxBytes: 2 * 1024 * 1024,
    );
    if (catRes.ok && catRes.body != null) {
      try {
        await engine.applyRemoteCatalog(catRes.body!);
      } catch (_) {
        // Ignore stale revision if local embedded revision is already >= remote.
      }
    }
    await refreshAll();
  }

  Future<SubscriptionItem?> findBillById(String id) async {
    final all = await engine.listSubs(today);
    for (final item in all) {
      if (item.id == id) return item;
    }
    return null;
  }

  Future<void> handleLifecycleResume() async {
    setPrivacyCurtain(false);
    await refreshPermissions();
    await alarmSync.resync(alertsEnabled: settings.alertsEnabled);
    await refreshAll();
  }

  Future<void> debugApply(ShotSpec spec) async {
    assert(kScreenshotSuite);
    final desiredFixture = spec.fixture;
    if (_activeFixture != desiredFixture) {
      _activeFixture = desiredFixture;
      await engine.initScreenshot(fixture: desiredFixture, today: today);
    }
    tabIndex = spec.tab;
    billsQuery = '';
    billsFilter = 'all';
    updateResult = spec.fakeUpdate
        ? const UpdateCheckResult(
            status: 'update_available',
            latest: '1.3.1',
            releasePageUrl:
                'https://github.com/Adyr27/renewpane/releases/tag/v1.3.1',
          )
        : null;

    final effMode = spec.preset?.themeMode ?? spec.themeMode;
    final effSurface = spec.preset?.surfaceStyle ?? spec.surfaceStyle;
    await engine.updateSettings({
      'themeMode': effMode.wire,
      'surfaceStyle': effSurface.wire,
      'glassAccent': spec.accent.wire,
      'textScale': spec.largeText ? 'large' : 'normal',
      'privacyFrost': spec.frost,
      'onboardingStep': spec.onboardingStep.wire,
      'paydaySplit': spec.paydaySplit.toJson(),
    });
    settings = await engine.getSettings();
    tokens = RpTokens.resolveAppearance(
      settings.themeMode,
      settings.surfaceStyle,
      settings.glassAccent,
      systemBrightness: systemBrightness,
    );
    await IconRegistry.prewarmCommonIcons(
      isLight: tokens.isLight,
      fallbackInk: tokens.primaryInk,
    );
    await UiIcon.prewarm([
      tokens.primaryInk,
      tokens.mutedInk,
      tokens.accentText,
      tokens.primaryCtaInk,
    ]);
    await refreshAll();
  }
}
