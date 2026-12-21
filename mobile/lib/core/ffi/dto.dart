import '../../theme/rp_tokens.dart';

class RenewpaneException implements Exception {
  RenewpaneException(this.code, this.message);
  final String code;
  final String message;

  @override
  String toString() => 'RenewpaneException($code): $message';
}

class InitResult {
  const InitResult({
    required this.schemaVersion,
    required this.isFreshInstall,
    required this.coreVersion,
    required this.abi,
  });

  factory InitResult.fromJson(Map<String, dynamic> j) => InitResult(
        schemaVersion: (j['schemaVersion'] as num).toInt(),
        isFreshInstall: j['isFreshInstall'] as bool,
        coreVersion: j['coreVersion'] as String,
        abi: (j['abi'] as num).toInt(),
      );

  final int schemaVersion;
  final bool isFreshInstall;
  final String coreVersion;
  final int abi;
}

class Money {
  const Money({
    required this.minor,
    required this.currency,
    required this.text,
  });

  factory Money.fromJson(Map<String, dynamic> j) => Money(
        minor: (j['minor'] as num).toInt(),
        currency: j['currency'] as String,
        text: j['text'] as String,
      );

  final int minor;
  final String currency;
  final String text;
}

class PaydaySplitConfig {
  const PaydaySplitConfig({
    required this.enabled,
    required this.dayA,
    required this.dayB,
  });

  factory PaydaySplitConfig.fromJson(Map<String, dynamic> j) =>
      PaydaySplitConfig(
        enabled: j['enabled'] as bool? ?? false,
        dayA: (j['dayA'] as num?)?.toInt() ?? 15,
        dayB: (j['dayB'] as num?)?.toInt() ?? 30,
      );

  Map<String, dynamic> toJson() => {
        'enabled': enabled,
        'dayA': dayA,
        'dayB': dayB,
      };

  PaydaySplitConfig copyWith({bool? enabled, int? dayA, int? dayB}) =>
      PaydaySplitConfig(
        enabled: enabled ?? this.enabled,
        dayA: dayA ?? this.dayA,
        dayB: dayB ?? this.dayB,
      );

  final bool enabled;
  final int dayA;
  final int dayB;
}

enum OnboardingStep {
  pickCurrency('pick_currency'),
  pickTheme('pick_theme'),
  firstBill('first_bill'),
  completed('completed'),
  skipped('skipped');

  const OnboardingStep(this.wire);
  final String wire;

  bool get isActive =>
      this == pickCurrency || this == pickTheme || this == firstBill;

  static OnboardingStep parse(String raw) => OnboardingStep.values.firstWhere(
        (e) => e.wire == raw,
        orElse: () => OnboardingStep.completed,
      );
}

class AppSettings {
  const AppSettings({
    required this.homeCurrency,
    required this.glassPreset,
    required this.glassAccent,
    this.themeMode = RpThemeMode.dark,
    this.surfaceStyle = SurfaceStyle.liquidGlass,
    required this.largeText,
    required this.strictOffline,
    required this.autoCheckUpdates,
    required this.alertsEnabled,
    required this.quietHoursStart,
    required this.quietHoursEnd,
    required this.onboardingStep,
    required this.paydaySplit,
    required this.stillUsingPrompts,
    required this.privacyFrost,
    this.e2eKeyVerified = false,
    this.syncDeviceId = '',
    this.vaultFolderPath,
    this.webdavUrl,
    this.webdavUsername,
    this.lastSyncAtMs,
    this.supportUrl,
  });

  factory AppSettings.fromJson(Map<String, dynamic> j) {
    final preset =
        GlassPresetId.parse(j['glassPreset'] as String? ?? 'liquid_glass');
    final modeRaw = j['themeMode'] as String?;
    final surfaceRaw = j['surfaceStyle'] as String?;
    return AppSettings(
      homeCurrency: j['homeCurrency'] as String? ?? 'USD',
      glassPreset: preset,
      glassAccent:
          GlassAccentId.parse(j['glassAccent'] as String? ?? 'clear_glass'),
      themeMode:
          modeRaw != null ? RpThemeMode.parse(modeRaw) : preset.themeMode,
      surfaceStyle: surfaceRaw != null
          ? SurfaceStyle.parse(surfaceRaw)
          : preset.surfaceStyle,
      largeText: (j['textScale'] as String? ?? 'normal') == 'large',
      strictOffline: j['strictOffline'] as bool? ?? false,
      autoCheckUpdates: j['autoCheckUpdates'] as bool? ?? true,
      alertsEnabled: j['alertsEnabled'] as bool? ?? false,
      quietHoursStart: j['quietHoursStart'] as String?,
      quietHoursEnd: j['quietHoursEnd'] as String?,
      onboardingStep:
          OnboardingStep.parse(j['onboardingStep'] as String? ?? 'completed'),
      paydaySplit: PaydaySplitConfig.fromJson(
          (j['paydaySplit'] as Map<String, dynamic>?) ?? const {}),
      stillUsingPrompts: j['stillUsingPrompts'] as bool? ?? true,
      privacyFrost: j['privacyFrost'] as bool? ?? false,
      e2eKeyVerified: j['e2eKeyVerified'] as bool? ?? false,
      syncDeviceId: j['syncDeviceId'] as String? ?? '',
      vaultFolderPath: j['vaultFolderPath'] as String?,
      webdavUrl: j['webdavUrl'] as String?,
      webdavUsername: j['webdavUsername'] as String?,
      lastSyncAtMs: (j['lastSyncAtMs'] as num?)?.toInt(),
      supportUrl: j['supportUrl'] as String?,
    );
  }

  AppSettings copyWith({
    String? homeCurrency,
    GlassPresetId? glassPreset,
    GlassAccentId? glassAccent,
    RpThemeMode? themeMode,
    SurfaceStyle? surfaceStyle,
    bool? largeText,
    bool? strictOffline,
    bool? autoCheckUpdates,
    bool? alertsEnabled,
    String? quietHoursStart,
    String? quietHoursEnd,
    OnboardingStep? onboardingStep,
    PaydaySplitConfig? paydaySplit,
    bool? stillUsingPrompts,
    bool? privacyFrost,
    bool? e2eKeyVerified,
    String? syncDeviceId,
    String? vaultFolderPath,
    String? webdavUrl,
    String? webdavUsername,
    int? lastSyncAtMs,
    String? supportUrl,
  }) {
    return AppSettings(
      homeCurrency: homeCurrency ?? this.homeCurrency,
      glassPreset: glassPreset ?? this.glassPreset,
      glassAccent: glassAccent ?? this.glassAccent,
      themeMode: themeMode ?? this.themeMode,
      surfaceStyle: surfaceStyle ?? this.surfaceStyle,
      largeText: largeText ?? this.largeText,
      strictOffline: strictOffline ?? this.strictOffline,
      autoCheckUpdates: autoCheckUpdates ?? this.autoCheckUpdates,
      alertsEnabled: alertsEnabled ?? this.alertsEnabled,
      quietHoursStart: quietHoursStart ?? this.quietHoursStart,
      quietHoursEnd: quietHoursEnd ?? this.quietHoursEnd,
      onboardingStep: onboardingStep ?? this.onboardingStep,
      paydaySplit: paydaySplit ?? this.paydaySplit,
      stillUsingPrompts: stillUsingPrompts ?? this.stillUsingPrompts,
      privacyFrost: privacyFrost ?? this.privacyFrost,
      e2eKeyVerified: e2eKeyVerified ?? this.e2eKeyVerified,
      syncDeviceId: syncDeviceId ?? this.syncDeviceId,
      vaultFolderPath: vaultFolderPath ?? this.vaultFolderPath,
      webdavUrl: webdavUrl ?? this.webdavUrl,
      webdavUsername: webdavUsername ?? this.webdavUsername,
      lastSyncAtMs: lastSyncAtMs ?? this.lastSyncAtMs,
      supportUrl: supportUrl ?? this.supportUrl,
    );
  }

  final String homeCurrency;
  final GlassPresetId glassPreset;
  final GlassAccentId glassAccent;
  final RpThemeMode themeMode;
  final SurfaceStyle surfaceStyle;
  final bool largeText;
  final bool strictOffline;
  final bool autoCheckUpdates;
  final bool alertsEnabled;
  final String? quietHoursStart;
  final String? quietHoursEnd;
  final OnboardingStep onboardingStep;
  final PaydaySplitConfig paydaySplit;
  final bool stillUsingPrompts;
  final bool privacyFrost;
  final bool e2eKeyVerified;
  final String syncDeviceId;
  final String? vaultFolderPath;
  final String? webdavUrl;
  final String? webdavUsername;
  final int? lastSyncAtMs;
  final String? supportUrl;
}

class SubscriptionView {
  const SubscriptionView({
    required this.isSample,
    required this.iconSlug,
    required this.amountText,
    required this.cycleText,
    required this.nextDueDate,
    required this.nextDueText,
    required this.isTrial,
    required this.trialText,
    required this.trialUrgent,
    required this.stillUsingEligible,
  });

  factory SubscriptionView.fromJson(Map<String, dynamic> j) =>
      SubscriptionView(
        isSample: j['isSample'] as bool? ?? false,
        iconSlug: j['iconSlug'] as String? ?? 'icon-wallet',
        amountText: j['amountText'] as String? ?? '',
        cycleText: j['cycleText'] as String? ?? '',
        nextDueDate: j['nextDueDate'] as String? ?? '',
        nextDueText: j['nextDueText'] as String? ?? '',
        isTrial: j['isTrial'] as bool? ?? false,
        trialText: j['trialText'] as String?,
        trialUrgent: j['trialUrgent'] as bool? ?? false,
        stillUsingEligible: j['stillUsingEligible'] as bool? ?? false,
      );

  final bool isSample;
  final String iconSlug;
  final String amountText;
  final String cycleText;
  final String nextDueDate;
  final String nextDueText;
  final bool isTrial;
  final String? trialText;
  final bool trialUrgent;
  final bool stillUsingEligible;
}

class SubscriptionItem {
  const SubscriptionItem({
    required this.id,
    required this.name,
    required this.serviceSlug,
    required this.category,
    required this.amountMinor,
    required this.currencyCode,
    required this.cycle,
    required this.statusKind,
    required this.cancelUrl,
    required this.cancelStepsHint,
    required this.notes,
    required this.brandColor,
    required this.view,
  });

  factory SubscriptionItem.fromJson(Map<String, dynamic> j) {
    final statusMap = j['status'] as Map<String, dynamic>? ?? const {};
    return SubscriptionItem(
      id: j['id'] as String,
      name: j['name'] as String,
      serviceSlug: j['serviceSlug'] as String?,
      category: j['category'] as String? ?? 'other',
      amountMinor: (j['amountMinor'] as num).toInt(),
      currencyCode: j['currencyCode'] as String,
      cycle: (j['cycle'] as Map).cast<String, dynamic>(),
      statusKind: statusMap['kind'] as String? ?? 'active',
      cancelUrl: j['cancelUrl'] as String?,
      cancelStepsHint: j['cancelStepsHint'] as String?,
      notes: j['notes'] as String? ?? '',
      brandColor: j['brandColor'] as String? ?? '#4C93C9',
      view: SubscriptionView.fromJson(
          (j['view'] as Map).cast<String, dynamic>()),
    );
  }

  bool get isCancelQueued => statusKind == 'cancel_queued';

  final String id;
  final String name;
  final String? serviceSlug;
  final String category;
  final int amountMinor;
  final String currencyCode;
  final Map<String, dynamic> cycle;
  final String statusKind;
  final String? cancelUrl;
  final String? cancelStepsHint;
  final String notes;
  final String brandColor;
  final SubscriptionView view;
}

class Next7DayItem {
  const Next7DayItem({required this.sub, required this.amountDue});
  factory Next7DayItem.fromJson(Map<String, dynamic> j) => Next7DayItem(
        sub: SubscriptionItem.fromJson(
            (j['sub'] as Map).cast<String, dynamic>()),
        amountDue: Money.fromJson(
            (j['amountDue'] as Map).cast<String, dynamic>()),
      );
  final SubscriptionItem sub;
  final Money amountDue;
}

class Next7DayGroup {
  const Next7DayGroup({
    required this.dateText,
    required this.date,
    required this.items,
  });

  factory Next7DayGroup.fromJson(Map<String, dynamic> j) => Next7DayGroup(
        dateText: j['dateText'] as String,
        date: j['date'] as String,
        items: (j['items'] as List)
            .map((e) => Next7DayItem.fromJson((e as Map).cast<String, dynamic>()))
            .toList(),
      );

  final String dateText;
  final String date;
  final List<Next7DayItem> items;
}

class HomeDashboard {
  const HomeDashboard({
    required this.monthlyTotal,
    required this.yearlyTotal,
    required this.trialExposure,
    required this.trialAlerts,
    required this.next7Days,
    required this.samplesPresent,
    required this.billCount,
  });

  factory HomeDashboard.fromJson(Map<String, dynamic> j) => HomeDashboard(
        monthlyTotal: Money.fromJson(
            (j['monthlyTotal'] as Map).cast<String, dynamic>()),
        yearlyTotal:
            Money.fromJson((j['yearlyTotal'] as Map).cast<String, dynamic>()),
        trialExposure: Money.fromJson(
            (j['trialExposure'] as Map).cast<String, dynamic>()),
        trialAlerts: (j['trialAlerts'] as List)
            .map((e) =>
                SubscriptionItem.fromJson((e as Map).cast<String, dynamic>()))
            .toList(),
        next7Days: (j['next7Days'] as List)
            .map((e) =>
                Next7DayGroup.fromJson((e as Map).cast<String, dynamic>()))
            .toList(),
        samplesPresent: j['samplesPresent'] as bool? ?? false,
        billCount: (j['billCount'] as num?)?.toInt() ?? 0,
      );

  final Money monthlyTotal;
  final Money yearlyTotal;
  final Money trialExposure;
  final List<SubscriptionItem> trialAlerts;
  final List<Next7DayGroup> next7Days;
  final bool samplesPresent;
  final int billCount;
}

class CalendarItem {
  const CalendarItem({
    required this.id,
    required this.name,
    required this.iconSlug,
    required this.amount,
    required this.isTrial,
  });

  factory CalendarItem.fromJson(Map<String, dynamic> j) => CalendarItem(
        id: j['id'] as String,
        name: j['name'] as String,
        iconSlug: j['iconSlug'] as String,
        amount:
            Money.fromJson((j['amount'] as Map).cast<String, dynamic>()),
        isTrial: j['isTrial'] as bool? ?? false,
      );

  final String id;
  final String name;
  final String iconSlug;
  final Money amount;
  final bool isTrial;
}

class CalendarMonth {
  const CalendarMonth({
    required this.title,
    required this.firstWeekday,
    required this.daysInMonth,
    required this.monthTotal,
    required this.days,
  });

  factory CalendarMonth.fromJson(Map<String, dynamic> j) {
    final map = <int, List<CalendarItem>>{};
    for (final raw in (j['days'] as List)) {
      final d = (raw as Map).cast<String, dynamic>();
      final dayNum = (d['day'] as num).toInt();
      map[dayNum] = (d['items'] as List)
          .map((e) => CalendarItem.fromJson((e as Map).cast<String, dynamic>()))
          .toList();
    }
    return CalendarMonth(
      title: j['title'] as String,
      firstWeekday: (j['firstWeekday'] as num).toInt(),
      daysInMonth: (j['daysInMonth'] as num).toInt(),
      monthTotal:
          Money.fromJson((j['monthTotal'] as Map).cast<String, dynamic>()),
      days: map,
    );
  }

  final String title;
  final int firstWeekday;
  final int daysInMonth;
  final Money monthTotal;
  final Map<int, List<CalendarItem>> days;
}

class BillsCounts {
  const BillsCounts({
    required this.all,
    required this.trials,
    required this.cancelList,
  });

  factory BillsCounts.fromJson(Map<String, dynamic> j) => BillsCounts(
        all: (j['all'] as num?)?.toInt() ?? 0,
        trials: (j['trials'] as num?)?.toInt() ?? 0,
        cancelList: (j['cancelList'] as num?)?.toInt() ?? 0,
      );

  final int all;
  final int trials;
  final int cancelList;
}

class BillsListResult {
  const BillsListResult({required this.items, required this.counts});

  factory BillsListResult.fromJson(Map<String, dynamic> j) => BillsListResult(
        items: (j['items'] as List)
            .map((e) =>
                SubscriptionItem.fromJson((e as Map).cast<String, dynamic>()))
            .toList(),
        counts: BillsCounts.fromJson(
            (j['counts'] as Map).cast<String, dynamic>()),
      );

  final List<SubscriptionItem> items;
  final BillsCounts counts;
}

class PaydayItem {
  const PaydayItem({
    required this.sub,
    required this.dueText,
    required this.amount,
  });

  factory PaydayItem.fromJson(Map<String, dynamic> j) => PaydayItem(
        sub: SubscriptionItem.fromJson(
            (j['sub'] as Map).cast<String, dynamic>()),
        dueText: j['dueText'] as String,
        amount:
            Money.fromJson((j['amount'] as Map).cast<String, dynamic>()),
      );

  final SubscriptionItem sub;
  final String dueText;
  final Money amount;
}

class PaydayBucket {
  const PaydayBucket({
    required this.label,
    required this.rangeText,
    required this.total,
    required this.items,
  });

  factory PaydayBucket.fromJson(Map<String, dynamic> j) => PaydayBucket(
        label: j['label'] as String,
        rangeText: j['rangeText'] as String,
        total: Money.fromJson((j['total'] as Map).cast<String, dynamic>()),
        items: (j['items'] as List)
            .map((e) => PaydayItem.fromJson((e as Map).cast<String, dynamic>()))
            .toList(),
      );

  final String label;
  final String rangeText;
  final Money total;
  final List<PaydayItem> items;
}

class PaydaySplitResult {
  const PaydaySplitResult({
    required this.enabled,
    required this.dayA,
    required this.dayB,
    required this.buckets,
  });

  factory PaydaySplitResult.fromJson(Map<String, dynamic> j) =>
      PaydaySplitResult(
        enabled: j['enabled'] as bool? ?? false,
        dayA: (j['dayA'] as num).toInt(),
        dayB: (j['dayB'] as num).toInt(),
        buckets: (j['buckets'] as List)
            .map((e) =>
                PaydayBucket.fromJson((e as Map).cast<String, dynamic>()))
            .toList(),
      );

  final bool enabled;
  final int dayA;
  final int dayB;
  final List<PaydayBucket> buckets;
}

class CatalogServiceSummary {
  const CatalogServiceSummary({
    required this.slug,
    required this.name,
    required this.category,
    required this.iconSlug,
    required this.fromText,
  });

  factory CatalogServiceSummary.fromJson(Map<String, dynamic> j) =>
      CatalogServiceSummary(
        slug: j['slug'] as String,
        name: j['name'] as String,
        category: j['category'] as String,
        iconSlug: j['iconSlug'] as String,
        fromText: j['fromText'] as String,
      );

  final String slug;
  final String name;
  final String category;
  final String iconSlug;
  final String fromText;
}

class CatalogPlanItem {
  const CatalogPlanItem({
    required this.id,
    required this.label,
    required this.cycle,
    required this.price,
    required this.trialDays,
    required this.trialAutoRenews,
    required this.popular,
  });

  factory CatalogPlanItem.fromJson(Map<String, dynamic> j) => CatalogPlanItem(
        id: j['id'] as String,
        label: j['label'] as String,
        cycle: j['cycle'] as String,
        price: Money.fromJson((j['price'] as Map).cast<String, dynamic>()),
        trialDays: (j['trialDays'] as num?)?.toInt(),
        trialAutoRenews: j['trialAutoRenews'] as bool? ?? true,
        popular: j['popular'] as bool? ?? false,
      );

  final String id;
  final String label;
  final String cycle;
  final Money price;
  final int? trialDays;
  final bool trialAutoRenews;
  final bool popular;
}

class CatalogServiceDetail {
  const CatalogServiceDetail({
    required this.slug,
    required this.name,
    required this.category,
    required this.brandColor,
    required this.cancelUrl,
    required this.cancelStepsHint,
    required this.plans,
  });

  factory CatalogServiceDetail.fromJson(Map<String, dynamic> j) =>
      CatalogServiceDetail(
        slug: j['slug'] as String,
        name: j['name'] as String,
        category: j['category'] as String,
        brandColor: j['brandColor'] as String,
        cancelUrl: j['cancelUrl'] as String? ?? '',
        cancelStepsHint: j['cancelStepsHint'] as String? ?? '',
        plans: (j['plans'] as List)
            .map((e) =>
                CatalogPlanItem.fromJson((e as Map).cast<String, dynamic>()))
            .toList(),
      );

  final String slug;
  final String name;
  final String category;
  final String brandColor;
  final String cancelUrl;
  final String cancelStepsHint;
  final List<CatalogPlanItem> plans;
}

class IconVectorEntry {
  const IconVectorEntry({
    required this.slug,
    required this.viewBox,
    required this.path,
    this.label,
    this.category,
    this.officialHex,
    this.darkHex,
    this.lightHex,
  });

  factory IconVectorEntry.fromJson(Map<String, dynamic> j) => IconVectorEntry(
        slug: j['slug'] as String,
        viewBox: j['viewBox'] as String? ?? '0 0 24 24',
        path: j['path'] as String,
        label: j['label'] as String?,
        category: j['category'] as String?,
        officialHex: j['officialHex'] as String?,
        darkHex: j['darkHex'] as String?,
        lightHex: j['lightHex'] as String?,
      );

  String toSvgString({required String fillHex}) =>
      '<svg viewBox="$viewBox" xmlns="http://www.w3.org/2000/svg" fill="$fillHex"><path d="$path"/></svg>';

  final String slug;
  final String viewBox;
  final String path;
  final String? label;
  final String? category;
  final String? officialHex;
  final String? darkHex;
  final String? lightHex;
}

class CatalogIconBundle {
  const CatalogIconBundle({
    required this.bySlug,
    required this.custom,
    required this.microDark,
    required this.microLight,
    required this.svgDark,
    required this.svgLight,
  });

  factory CatalogIconBundle.fromJson(Map<String, dynamic> j) {
    final map = <String, IconVectorEntry>{};
    for (final raw in (j['brand'] as List)) {
      final entry =
          IconVectorEntry.fromJson((raw as Map).cast<String, dynamic>());
      map[entry.slug] = entry;
    }
    final customList = <IconVectorEntry>[];
    for (final raw in (j['custom'] as List)) {
      final entry =
          IconVectorEntry.fromJson((raw as Map).cast<String, dynamic>());
      map[entry.slug] = entry;
      customList.add(entry);
    }
    final ef = (j['eclipseFold'] as Map).cast<String, dynamic>();
    return CatalogIconBundle(
      bySlug: map,
      custom: customList,
      microDark: ef['microDark'] as String,
      microLight: ef['microLight'] as String,
      svgDark: ef['dark'] as String,
      svgLight: ef['light'] as String,
    );
  }

  final Map<String, IconVectorEntry> bySlug;
  final List<IconVectorEntry> custom;
  final String microDark;
  final String microLight;
  final String svgDark;
  final String svgLight;
}

class CurrencyInfo {
  const CurrencyInfo({
    required this.code,
    required this.name,
    required this.symbol,
    required this.decimals,
    required this.popularRank,
  });

  factory CurrencyInfo.fromJson(Map<String, dynamic> j) => CurrencyInfo(
        code: j['code'] as String,
        name: j['name'] as String,
        symbol: j['symbol'] as String,
        decimals: (j['decimals'] as num).toInt(),
        popularRank: (j['popularRank'] as num?)?.toInt(),
      );

  final String code;
  final String name;
  final String symbol;
  final int decimals;
  final int? popularRank;
}

class FxStatus {
  const FxStatus({
    required this.asOfDate,
    required this.source,
    required this.ageHours,
  });

  factory FxStatus.fromJson(Map<String, dynamic> j) => FxStatus(
        asOfDate: j['asOfDate'] as String,
        source: j['source'] as String,
        ageHours: (j['ageHours'] as num).toInt(),
      );

  final String asOfDate;
  final String source;
  final int ageHours;
}

class BackupExportResult {
  const BackupExportResult({
    required this.json,
    required this.fileName,
    required this.count,
  });

  factory BackupExportResult.fromJson(Map<String, dynamic> j) =>
      BackupExportResult(
        json: j['json'] as String,
        fileName: j['fileName'] as String,
        count: (j['count'] as num).toInt(),
      );

  final String json;
  final String fileName;
  final int count;
}

class BackupImportResult {
  const BackupImportResult({
    required this.total,
    required this.added,
    required this.updated,
  });

  factory BackupImportResult.fromJson(Map<String, dynamic> j) =>
      BackupImportResult(
        total: (j['total'] as num).toInt(),
        added: (j['added'] as num).toInt(),
        updated: (j['updated'] as num).toInt(),
      );

  final int total;
  final int added;
  final int updated;
}

class UpdateCheckResult {
  const UpdateCheckResult({
    required this.status,
    required this.latest,
    required this.releasePageUrl,
  });

  factory UpdateCheckResult.fromJson(Map<String, dynamic> j) =>
      UpdateCheckResult(
        status: j['status'] as String,
        latest: j['latest'] as String,
        releasePageUrl: j['releasePageUrl'] as String?,
      );

  bool get isUpdateAvailable => status == 'update_available';

  final String status;
  final String latest;
  final String? releasePageUrl;
}

class NetCheckResult {
  const NetCheckResult({required this.allowed, required this.reason});
  factory NetCheckResult.fromJson(Map<String, dynamic> j) => NetCheckResult(
        allowed: j['allowed'] as bool,
        reason: j['reason'] as String?,
      );
  final bool allowed;
  final String? reason;
}

class GeneratedKeyResult {
  const GeneratedKeyResult({
    required this.words,
    required this.verifyIndices,
  });

  factory GeneratedKeyResult.fromJson(Map<String, dynamic> j) =>
      GeneratedKeyResult(
        words: (j['words'] as List).map((e) => e as String).toList(),
        verifyIndices:
            (j['verifyIndices'] as List).map((e) => (e as num).toInt()).toList(),
      );

  final List<String> words;
  final List<int> verifyIndices;
}

class KeyValidationResult {
  const KeyValidationResult({required this.valid, this.normalized});

  factory KeyValidationResult.fromJson(Map<String, dynamic> j) =>
      KeyValidationResult(
        valid: j['valid'] as bool? ?? false,
        normalized: j['normalized'] as String?,
      );

  final bool valid;
  final String? normalized;
}

class EncryptedExportResult {
  const EncryptedExportResult({
    required this.bytesBase64,
    required this.fileName,
    required this.count,
  });

  factory EncryptedExportResult.fromJson(Map<String, dynamic> j) =>
      EncryptedExportResult(
        bytesBase64: j['bytesBase64'] as String,
        fileName: j['fileName'] as String,
        count: (j['count'] as num).toInt(),
      );

  final String bytesBase64;
  final String fileName;
  final int count;
}

class VaultImportResult {
  const VaultImportResult({
    required this.format,
    required this.total,
    required this.added,
    required this.updated,
    required this.deleted,
  });

  factory VaultImportResult.fromJson(Map<String, dynamic> j) =>
      VaultImportResult(
        format: j['format'] as String? ?? 'rpnv_v1',
        total: (j['total'] as num?)?.toInt() ?? 0,
        added: (j['added'] as num?)?.toInt() ?? 0,
        updated: (j['updated'] as num?)?.toInt() ?? 0,
        deleted: (j['deleted'] as num?)?.toInt() ?? 0,
      );

  final String format;
  final int total;
  final int added;
  final int updated;
  final int deleted;
}

class WifiHostInfo {
  const WifiHostInfo({
    required this.sessionId,
    required this.uri,
    required this.qrSvg,
    required this.hostIp,
    required this.port,
    required this.expiresAtMs,
  });

  factory WifiHostInfo.fromJson(Map<String, dynamic> j) => WifiHostInfo(
        sessionId: j['sessionId'] as String,
        uri: j['uri'] as String,
        qrSvg: j['qrSvg'] as String,
        hostIp: j['hostIp'] as String,
        port: (j['port'] as num).toInt(),
        expiresAtMs: (j['expiresAtMs'] as num).toInt(),
      );

  final String sessionId;
  final String uri;
  final String qrSvg;
  final String hostIp;
  final int port;
  final int expiresAtMs;
}

class WifiHostStatus {
  const WifiHostStatus({
    required this.state,
    required this.added,
    required this.updated,
    required this.deleted,
    this.error,
  });

  factory WifiHostStatus.fromJson(Map<String, dynamic> j) => WifiHostStatus(
        state: j['state'] as String? ?? 'waiting',
        added: (j['added'] as num?)?.toInt() ?? 0,
        updated: (j['updated'] as num?)?.toInt() ?? 0,
        deleted: (j['deleted'] as num?)?.toInt() ?? 0,
        error: j['error'] as String?,
      );

  final String state;
  final int added;
  final int updated;
  final int deleted;
  final String? error;
}

class WifiJoinResult {
  const WifiJoinResult({
    required this.added,
    required this.updated,
    required this.deleted,
    required this.total,
  });

  factory WifiJoinResult.fromJson(Map<String, dynamic> j) => WifiJoinResult(
        added: (j['added'] as num?)?.toInt() ?? 0,
        updated: (j['updated'] as num?)?.toInt() ?? 0,
        deleted: (j['deleted'] as num?)?.toInt() ?? 0,
        total: (j['total'] as num?)?.toInt() ?? 0,
      );

  final int added;
  final int updated;
  final int deleted;
  final int total;
}

class FolderMergeResult {
  const FolderMergeResult({
    required this.mergedBytesBase64,
    required this.added,
    required this.updated,
    required this.deleted,
    required this.changed,
  });

  factory FolderMergeResult.fromJson(Map<String, dynamic> j) =>
      FolderMergeResult(
        mergedBytesBase64: j['mergedBytesBase64'] as String,
        added: (j['added'] as num?)?.toInt() ?? 0,
        updated: (j['updated'] as num?)?.toInt() ?? 0,
        deleted: (j['deleted'] as num?)?.toInt() ?? 0,
        changed: j['changed'] as bool? ?? false,
      );

  final String mergedBytesBase64;
  final int added;
  final int updated;
  final int deleted;
  final bool changed;
}

class WebDavValidateResult {
  const WebDavValidateResult({
    required this.allowed,
    this.normalizedUrl,
    this.reason,
  });

  factory WebDavValidateResult.fromJson(Map<String, dynamic> j) =>
      WebDavValidateResult(
        allowed: j['allowed'] as bool? ?? false,
        normalizedUrl: j['normalizedUrl'] as String?,
        reason: j['reason'] as String?,
      );

  final bool allowed;
  final String? normalizedUrl;
  final String? reason;
}

class WebDavSyncResult {
  const WebDavSyncResult({
    required this.added,
    required this.updated,
    required this.deleted,
    required this.total,
    required this.syncedAtMs,
  });

  factory WebDavSyncResult.fromJson(Map<String, dynamic> j) =>
      WebDavSyncResult(
        added: (j['added'] as num?)?.toInt() ?? 0,
        updated: (j['updated'] as num?)?.toInt() ?? 0,
        deleted: (j['deleted'] as num?)?.toInt() ?? 0,
        total: (j['total'] as num?)?.toInt() ?? 0,
        syncedAtMs: (j['syncedAtMs'] as num?)?.toInt() ?? 0,
      );

  final int added;
  final int updated;
  final int deleted;
  final int total;
  final int syncedAtMs;
}
