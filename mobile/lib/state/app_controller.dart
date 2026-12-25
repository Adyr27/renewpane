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
import '../theme/glass_card_shader.dart';
import '../theme/liquid_glass_shader.dart';
import '../theme/rp_tokens.dart';
import '../theme/sheet_backdrop.dart';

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
  List<CatalogServiceSummary> allCatalogServices = const [];
  FxStatus? fxStatus;
  UpdateCheckResult? updateResult;

  bool exactAlarmsAllowed = true;
  bool notificationsAllowed = false;
  bool privacyCurtainActive = false;
  bool showNotifPrePrompt = false;
  bool showFpsOverlay = false;
  final ValueNotifier<int> tabNotifier = ValueNotifier<int>(0);
  final ValueNotifier<int> modalDepthNotifier = ValueNotifier<int>(0);
  int get tabIndex => tabNotifier.value;
  set tabIndex(int value) => tabNotifier.value = value;

  void enterModal() {
    modalDepthNotifier.value = modalDepthNotifier.value + 1;
    if (modalDepthNotifier.value == 1) {
      unawaited(SheetBackdropCapture.captureForModal(
        shouldKeepFrozen: () => !_disposed && modalDepthNotifier.value > 0,
      ));
    }
  }

  void exitModal() {
    final next = (modalDepthNotifier.value - 1).clamp(0, 99);
    modalDepthNotifier.value = next;
    if (next == 0) {
      SheetBackdropCapture.clearFrozenShell();
      SheetBackdropCapture.clearPrimed();
    }
  }
  String _activeFixture = 'rich';
  bool _disposed = false;

  static const Set<String> _visualOnlySettingKeys = {
    'themeMode',
    'surfaceStyle',
    'glassAccent',
    'glassPreset',
    'textScale',
    'privacyFrost',
  };

  void _safeNotify() {
    if (!_disposed) notifyListeners();
  }

  @override
  void dispose() {
    _disposed = true;
    tabNotifier.dispose();
    modalDepthNotifier.dispose();
    super.dispose();
  }

  Future<void> boot() async {
    await Future.wait([
      LiquidGlassShader.warmUp(),
      GlassCardShader.warmUp(),
    ]);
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
    // Load all 87 catalog services ONCE into memory for <0.05ms sync filtering.
    allCatalogServices = await engine.searchCatalog(query: '', category: 'all');
    initialized = true;

    // Aggressively pre-rasterize BOTH Light & Dark GPU icon bitmaps in
    // non-blocking 6-icon chunks (active mode first, then opposite mode)
    // so scrolling & theme toggling pay 0.0ms icon rasterization cost!
    // Skip unawaited bulk prewarm under host FLUTTER_TEST (icons load on-demand
    // there without racing flutter_tester isolate teardown).
    if (!Platform.environment.containsKey('FLUTTER_TEST')) {
      final darkTokens = RpTokens.resolveAppearance(
        RpThemeMode.dark,
        SurfaceStyle.liquidGlass,
        settings.glassAccent,
      );
      final lightTokens = RpTokens.resolveAppearance(
        RpThemeMode.light,
        SurfaceStyle.liquidGlass,
        settings.glassAccent,
      );
      unawaited(IconRegistry.prewarmAllBrandIconsBothModes(
        darkInk: darkTokens.primaryInk,
        lightInk: lightTokens.primaryInk,
        startWithLight: tokens.isLight,
      ));
      unawaited(UiIcon.prewarm([
        tokens.primaryInk,
        tokens.mutedInk,
        tokens.accentText,
        tokens.primaryCtaInk,
        darkTokens.primaryInk,
        darkTokens.mutedInk,
        darkTokens.accentText,
        darkTokens.primaryCtaInk,
        lightTokens.primaryInk,
        lightTokens.mutedInk,
        lightTokens.accentText,
        lightTokens.primaryCtaInk,
      ]));
    }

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
    if (tabNotifier.value == index) return;
    tabNotifier.value = index;
  }

  void setShowFpsOverlay(bool value) {
    if (showFpsOverlay == value) return;
    showFpsOverlay = value;
    _safeNotify();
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
      SheetBackdropCapture.clearFrozenShell();
      SheetBackdropCapture.clearPrimed();
      _safeNotify();
    }
  }

  Future<void> updateSettings(Map<String, dynamic> patch) async {
    final prevLight = tokens.isLight;
    final prevSurface = tokens.surfaceStyle;
    final prevAccent = tokens.accent;
    final prevFrost = settings.privacyFrost;
    final isVisualOnly = patch.isNotEmpty &&
        patch.keys.every(_visualOnlySettingKeys.contains);

    settings = await engine.updateSettings(patch);
    tokens = RpTokens.resolveAppearance(
      settings.themeMode,
      settings.surfaceStyle,
      settings.glassAccent,
      systemBrightness: systemBrightness,
    );

    if (prevLight != tokens.isLight ||
        prevSurface != tokens.surfaceStyle ||
        prevAccent != tokens.accent) {
      SheetBackdropCapture.clearFrozenShell();
      SheetBackdropCapture.clearPrimed();
    }

    if (isVisualOnly) {
      // Pure visual change (Light/Dark, Surface, Accent, Text size, Privacy Frost):
      // skip 5-query refreshAll() and alarm resync for 0ms instant theme switching!
      if ((prevLight != tokens.isLight || prevFrost != settings.privacyFrost) &&
          home != null) {
        unawaited(HomeWidgetSync.sync(
          dashboard: home!,
          settings: settings,
          isLight: tokens.isLight,
        ));
      }
      _safeNotify();
      return;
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
        allCatalogServices =
            await engine.searchCatalog(query: '', category: 'all');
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
    allCatalogServices = await engine.searchCatalog(query: '', category: 'all');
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
