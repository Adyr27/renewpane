import 'dart:convert';
import '../../theme/rp_tokens.dart';
import 'dto.dart';
import 'engine.dart';

class FakeEngine implements EngineApi {
  FakeEngine({
    AppSettings? initialSettings,
    List<SubscriptionItem>? initialSubs,
  })  : _settings = initialSettings ??
            const AppSettings(
              homeCurrency: 'USD',
              glassPreset: GlassPresetId.liquidGlass,
              glassAccent: GlassAccentId.liquidGlass,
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
            ),
        _subs = List<SubscriptionItem>.from(initialSubs ?? const []);

  AppSettings _settings;
  final List<SubscriptionItem> _subs;
  bool samplesLoaded = false;

  @override
  Future<Map<String, dynamic>> abiVersion() async =>
      {'abi': 1, 'coreVersion': '1.3.0'};

  @override
  Future<void> ackAlert({
    required String action,
    required String subscriptionId,
    required String alertType,
    required String targetDate,
  }) async {}

  @override
  Future<int> applyRemoteCatalog(String rawJson) async => 1;

  @override
  Future<void> applyRemoteFx(String rawJson, String fetchedAt) async {}

  @override
  Future<int> clearSamples() async {
    final before = _subs.length;
    _subs.removeWhere((s) => s.view.isSample);
    samplesLoaded = false;
    return before - _subs.length;
  }

  @override
  Future<void> close() async {}

  @override
  Future<SubscriptionItem> convertTrial(String id, String today) async =>
      _subs.firstWhere((s) => s.id == id);

  @override
  Future<bool> deleteSub(String id) async {
    final before = _subs.length;
    _subs.removeWhere((s) => s.id == id);
    return _subs.length < before;
  }

  @override
  Future<BackupExportResult> exportBackup(
      String exportedAt, String today) async {
    return BackupExportResult(
      json: jsonEncode({'schemaVersion': 2, 'app': 'renewpane', 'subscriptions': []}),
      fileName: 'renewpane-backup-$today.json',
      count: _subs.where((s) => !s.view.isSample).length,
    );
  }

  @override
  Future<CalendarMonth> getCalendarMonth(
          int year, int month, String today) async =>
      const CalendarMonth(
        title: 'December 2026',
        firstWeekday: 2,
        daysInMonth: 31,
        monthTotal: Money(minor: 1799, currency: 'USD', text: '\$17.99'),
        days: {},
      );

  @override
  Future<CatalogIconBundle> getCatalogIcons() async => const CatalogIconBundle(
        bySlug: {
          'netflix': IconVectorEntry(
              slug: 'netflix',
              viewBox: '0 0 24 24',
              path: 'M5 3H9V21H5Z',
              officialHex: '#E50914'),
          'icon-wallet': IconVectorEntry(
              slug: 'icon-wallet',
              viewBox: '0 0 24 24',
              path: 'M3 6H21V18H3Z',
              label: 'Wallet'),
        },
        custom: [
          IconVectorEntry(
              slug: 'icon-wallet',
              viewBox: '0 0 24 24',
              path: 'M3 6H21V18H3Z',
              label: 'Wallet'),
        ],
        microDark:
            '<svg viewBox="0 0 64 64" xmlns="http://www.w3.org/2000/svg"><circle cx="32" cy="32" r="20" fill="#F3F1EC"/></svg>',
        microLight:
            '<svg viewBox="0 0 64 64" xmlns="http://www.w3.org/2000/svg"><circle cx="32" cy="32" r="20" fill="#1F1E1C"/></svg>',
        svgDark:
            '<svg viewBox="0 0 64 64" xmlns="http://www.w3.org/2000/svg"><circle cx="32" cy="32" r="20" fill="#F3F1EC"/></svg>',
        svgLight:
            '<svg viewBox="0 0 64 64" xmlns="http://www.w3.org/2000/svg"><circle cx="32" cy="32" r="20" fill="#1F1E1C"/></svg>',
      );

  @override
  Future<CatalogServiceDetail> getCatalogService(String slug) async =>
      CatalogServiceDetail(
        slug: slug,
        name: 'Netflix',
        category: 'streaming',
        brandColor: '#E50914',
        cancelUrl: 'https://www.netflix.com/cancelplan',
        cancelStepsHint: '',
        plans: const [
          CatalogPlanItem(
            id: 'standard',
            label: 'Standard',
            cycle: 'monthly',
            price: Money(minor: 1799, currency: 'USD', text: '\$17.99'),
            trialDays: null,
            trialAutoRenews: true,
            popular: true,
          ),
        ],
      );

  @override
  Future<HomeDashboard> getDashboardHome(String today) async {
    return HomeDashboard(
      monthlyTotal: const Money(minor: 1799, currency: 'USD', text: '\$17.99'),
      yearlyTotal: const Money(minor: 21588, currency: 'USD', text: '\$215.88'),
      trialExposure: const Money(minor: 0, currency: 'USD', text: '\$0.00'),
      trialAlerts: _subs.where((s) => s.view.isTrial).toList(),
      next7Days: const [],
      samplesPresent: _subs.any((s) => s.view.isSample),
      billCount: _subs.length,
    );
  }

  @override
  Future<FxStatus> getFxStatus(String nowUtc) async => const FxStatus(
        asOfDate: '2026-12-15',
        source: 'bundled_offline',
        ageHours: 0,
      );

  @override
  Future<PaydaySplitResult> getPaydaySplit(
          int year, int month, String today) async =>
      PaydaySplitResult(
        enabled: _settings.paydaySplit.enabled,
        dayA: _settings.paydaySplit.dayA,
        dayB: _settings.paydaySplit.dayB,
        buckets: [
          PaydayBucket(
            label: 'Paycheck on the ${_settings.paydaySplit.dayA}th',
            rangeText: 'Dec 15 to Dec 29',
            total: const Money(minor: 1799, currency: 'USD', text: '\$17.99'),
            items: _subs
                .map((s) => PaydayItem(
                      sub: s,
                      dueText: 'Thu, Dec 18',
                      amount: const Money(
                          minor: 1799, currency: 'USD', text: '\$17.99'),
                    ))
                .toList(),
          ),
          PaydayBucket(
            label: 'Paycheck on the ${_settings.paydaySplit.dayB}th',
            rangeText: 'Dec 30 to Jan 14',
            total: const Money(minor: 0, currency: 'USD', text: '\$0.00'),
            items: const [],
          ),
        ],
      );

  @override
  Future<AppSettings> getSettings() async => _settings;

  @override
  Future<BackupImportResult> importBackup(String rawJson) async =>
      const BackupImportResult(total: 0, added: 0, updated: 0);

  @override
  Future<InitResult> initFile(
          {required String dbPath, String? catalogCachePath}) async =>
      const InitResult(
          schemaVersion: 4,
          isFreshInstall: false,
          coreVersion: '1.3.0',
          abi: 1);

  @override
  Future<InitResult> initScreenshot(
          {required String fixture, required String today}) async =>
      const InitResult(
          schemaVersion: 4,
          isFreshInstall: false,
          coreVersion: '1.3.0',
          abi: 1);

  @override
  Future<BillsListResult> listBills(
      {required String query,
      required String filter,
      required String today}) async {
    return BillsListResult(
      items: _subs,
      counts: BillsCounts(
        all: _subs.length,
        trials: _subs.where((s) => s.view.isTrial).length,
        cancelList: _subs.where((s) => s.isCancelQueued).length,
      ),
    );
  }

  @override
  Future<List<CurrencyInfo>> listCurrencies() async => const [
        CurrencyInfo(
            code: 'USD',
            name: 'US Dollar',
            symbol: '\$',
            decimals: 2,
            popularRank: 1),
        CurrencyInfo(
            code: 'PHP',
            name: 'Philippine Peso',
            symbol: '₱',
            decimals: 2,
            popularRank: 2),
        CurrencyInfo(
            code: 'EUR',
            name: 'Euro',
            symbol: '€',
            decimals: 2,
            popularRank: 3),
        CurrencyInfo(
            code: 'GBP',
            name: 'British Pound',
            symbol: '£',
            decimals: 2,
            popularRank: 4),
        CurrencyInfo(
            code: 'JPY',
            name: 'Japanese Yen',
            symbol: '¥',
            decimals: 0,
            popularRank: 5),
        CurrencyInfo(
            code: 'SGD',
            name: 'Singapore Dollar',
            symbol: 'S\$',
            decimals: 2,
            popularRank: 6),
        CurrencyInfo(
            code: 'AUD',
            name: 'Australian Dollar',
            symbol: 'A\$',
            decimals: 2,
            popularRank: 7),
        CurrencyInfo(
            code: 'CAD',
            name: 'Canadian Dollar',
            symbol: 'C\$',
            decimals: 2,
            popularRank: 8),
      ];

  @override
  Future<List<SubscriptionItem>> listSubs(String today) async => _subs;

  @override
  Future<List<SubscriptionItem>> loadSamples(String today) async {
    samplesLoaded = true;
    _settings = _settings.copyWith(onboardingStep: OnboardingStep.completed);
    return const [];
  }

  @override
  Future<SubscriptionItem> markCancelled(String id, String today) async =>
      _subs.firstWhere((s) => s.id == id);

  @override
  Future<NetCheckResult> netCheck(String url) async =>
      const NetCheckResult(allowed: true, reason: null);

  @override
  Future<UpdateCheckResult> parseUpdateLocation(String location) async =>
      const UpdateCheckResult(
          status: 'up_to_date', latest: '1.3.0', releasePageUrl: null);

  @override
  Future<String> planAlertsRaw(
          {required String nowLocal,
          int horizonDays = 120,
          int maxAlarms = 64}) async =>
      '{"version":1,"alarms":[]}';

  @override
  Future<SubscriptionItem> queueCancel(String id, String today) async =>
      _subs.firstWhere((s) => s.id == id);

  @override
  Future<SubscriptionItem> reactivateSub(String id, String today) async =>
      _subs.firstWhere((s) => s.id == id);

  @override
  Future<List<CatalogServiceSummary>> searchCatalog(
          {required String query, required String category}) async =>
      const [];

  @override
  Future<AppSettings> setOnboardingStep(String step) async {
    _settings = _settings.copyWith(onboardingStep: OnboardingStep.parse(step));
    return _settings;
  }

  @override
  Future<AppSettings> updateSettings(Map<String, dynamic> patch) async {
    _settings = _settings.copyWith(
      homeCurrency: patch['homeCurrency'] as String?,
      glassPreset: patch['glassPreset'] != null
          ? GlassPresetId.parse(patch['glassPreset'] as String)
          : null,
      glassAccent: patch['glassAccent'] != null
          ? GlassAccentId.parse(patch['glassAccent'] as String)
          : null,
      largeText: patch['textScale'] != null
          ? (patch['textScale'] == 'large')
          : null,
      privacyFrost: patch['privacyFrost'] as bool?,
      onboardingStep: patch['onboardingStep'] != null
          ? OnboardingStep.parse(patch['onboardingStep'] as String)
          : null,
      paydaySplit: patch['paydaySplit'] != null
          ? PaydaySplitConfig.fromJson(
              (patch['paydaySplit'] as Map).cast<String, dynamic>())
          : null,
    );
    return _settings;
  }

  @override
  Future<SubscriptionItem> upsertSub(
      Map<String, dynamic> draft, String today) async {
    final item = SubscriptionItem(
      id: (draft['id'] as String?) ?? 'sub-1',
      name: draft['name'] as String,
      serviceSlug: draft['serviceSlug'] as String?,
      category: draft['category'] as String? ?? 'other',
      amountMinor: (draft['amountMinor'] as num).toInt(),
      currencyCode: draft['currencyCode'] as String,
      cycle: (draft['cycle'] as Map).cast<String, dynamic>(),
      statusKind: 'active',
      cancelUrl: draft['cancelUrl'] as String?,
      cancelStepsHint: draft['cancelStepsHint'] as String?,
      notes: draft['notes'] as String? ?? '',
      brandColor: draft['brandColor'] as String? ?? '#4C93C9',
      view: const SubscriptionView(
        isSample: false,
        iconSlug: 'netflix',
        amountText: '\$17.99',
        cycleText: 'every month',
        nextDueDate: '2026-12-18',
        nextDueText: 'Thu, Dec 18',
        isTrial: false,
        trialText: null,
        trialUrgent: false,
        stillUsingEligible: true,
      ),
    );
    _subs.add(item);
    return item;
  }

  @override
  Future<String> validateCancelUrl(String url) async => url;
}
