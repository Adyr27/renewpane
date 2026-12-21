import 'dart:math' as math;
import 'dart:ui';
import 'package:flutter/material.dart';
import 'package:flutter/scheduler.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:integration_test/integration_test.dart';
import 'package:renewpane/app.dart';
import 'package:renewpane/core/ffi/engine.dart';
import 'package:renewpane/core/native/native_bridge.dart';
import 'package:renewpane/screenshot/screenshot_mode.dart';
import 'package:renewpane/state/app_controller.dart';
import 'package:renewpane/theme/rp_tokens.dart';

class _FlowStats {
  _FlowStats({
    required this.name,
    required this.timings,
    required this.wallMs,
  });

  final String name;
  final List<FrameTiming> timings;
  final int wallMs;

  static double _percentile(List<double> sorted, double p) {
    if (sorted.isEmpty) return 0.0;
    final idx = ((sorted.length - 1) * p).clamp(0.0, (sorted.length - 1).toDouble());
    final lo = idx.floor();
    final hi = idx.ceil();
    if (lo == hi) return sorted[lo];
    final t = idx - lo;
    return sorted[lo] * (1.0 - t) + sorted[hi] * t;
  }

  Map<String, dynamic> toSummary() {
    final builds = timings
        .map((t) => t.buildDuration.inMicroseconds / 1000.0)
        .toList()
      ..sort();
    final rasters = timings
        .map((t) => t.rasterDuration.inMicroseconds / 1000.0)
        .toList()
      ..sort();
    final totals = timings
        .map((t) => t.totalSpan.inMicroseconds / 1000.0)
        .toList()
      ..sort();

    int jankBuildOrRaster = 0;
    int jankTotal = 0;
    int totalVsyncSlots = 0;
    for (final t in timings) {
      final b = t.buildDuration.inMicroseconds / 1000.0;
      final r = t.rasterDuration.inMicroseconds / 1000.0;
      final tot = t.totalSpan.inMicroseconds / 1000.0;
      if (b > 16.667 || r > 16.667) jankBuildOrRaster++;
      if (tot > 16.667) jankTotal++;
      final frameCost = math.max(b, r);
      totalVsyncSlots += math.max(1, (frameCost / 16.667).ceil());
    }
    final count = timings.length;
    final jankPct = count == 0 ? 0.0 : (jankBuildOrRaster * 100.0 / count);
    final totalJankPct = count == 0 ? 0.0 : (jankTotal * 100.0 / count);
    final effFps = count == 0 ? 0.0 : (60.0 * count / math.max(1, totalVsyncSlots));

    return {
      'name': name,
      'frames': count,
      'wallMs': wallMs,
      'build_p50': _percentile(builds, 0.50),
      'build_p90': _percentile(builds, 0.90),
      'build_p95': _percentile(builds, 0.95),
      'build_max': builds.isEmpty ? 0.0 : builds.last,
      'raster_p50': _percentile(rasters, 0.50),
      'raster_p90': _percentile(rasters, 0.90),
      'raster_p95': _percentile(rasters, 0.95),
      'raster_max': rasters.isEmpty ? 0.0 : rasters.last,
      'total_p50': _percentile(totals, 0.50),
      'total_p90': _percentile(totals, 0.90),
      'total_p95': _percentile(totals, 0.95),
      'total_max': totals.isEmpty ? 0.0 : totals.last,
      'jank_br_pct': jankPct,
      'jank_total_pct': totalJankPct,
      'eff_fps': effFps,
    };
  }

  String formatLine() {
    final s = toSummary();
    String f(String k) => (s[k] as double).toStringAsFixed(2);
    return '[PERF] ${s['name']} | frames=${s['frames']} | wall=${s['wallMs']}ms | '
        'build(p50/p90/p95/max)=${f('build_p50')}/${f('build_p90')}/${f('build_p95')}/${f('build_max')}ms | '
        'raster(p50/p90/p95/max)=${f('raster_p50')}/${f('raster_p90')}/${f('raster_p95')}/${f('raster_max')}ms | '
        'total(p50/p90/p95/max)=${f('total_p50')}/${f('total_p90')}/${f('total_p95')}/${f('total_max')}ms | '
        'jank(>16.6ms br/tot)=${f('jank_br_pct')}%/${f('jank_total_pct')}% | '
        'effFPS=${f('eff_fps')}';
  }
}

void main() {
  final binding = IntegrationTestWidgetsFlutterBinding.ensureInitialized();

  testWidgets('Renewpane Android 6-flow FrameTiming performance benchmark', (tester) async {
    final List<FrameTiming> activeBucket = [];
    bool recording = false;

    void onTimings(List<FrameTiming> timings) {
      if (recording) {
        activeBucket.addAll(timings);
      }
    }

    SchedulerBinding.instance.addTimingsCallback(onTimings);
    addTearDown(() {
      SchedulerBinding.instance.removeTimingsCallback(onTimings);
    });

    final engine = FfiEngine();
    final ctrl = AppController(
      engine: engine,
      nativeBridge: const NoopNativeBridge(),
      todayOverride: '2026-12-15',
    );
    await ctrl.boot();

    // Load stress fixture (many bills + trials) in Dark Liquid Glass.
    await ctrl.debugApply(const ShotSpec(
      themeMode: RpThemeMode.dark,
      surfaceStyle: SurfaceStyle.liquidGlass,
      accent: GlassAccentId.clearGlass,
      tab: 0,
      fixture: 'stress',
    ));

    await tester.pumpWidget(RenewpaneApp(controller: ctrl));
    await tester.pumpAndSettle();
    // Allow boot prewarm & tiny 0.25x backdrop cache to settle before benchmarking.
    await Future<void>.delayed(const Duration(milliseconds: 1000));
    await tester.pumpAndSettle();

    final results = <_FlowStats>[];

    Future<void> runFlow(String name, Future<void> Function() body) async {
      await tester.pumpAndSettle();
      await Future<void>.delayed(const Duration(milliseconds: 180));
      activeBucket.clear();
      recording = true;
      final sw = Stopwatch()..start();
      await body();
      await tester.pumpAndSettle();
      sw.stop();
      // Let engine flush final FrameTiming callbacks.
      await Future<void>.delayed(const Duration(milliseconds: 220));
      recording = false;
      final stats = _FlowStats(
        name: name,
        timings: List<FrameTiming>.from(activeBucket),
        wallMs: sw.elapsedMilliseconds,
      );
      results.add(stats);
      // ignore: avoid_print
      print(stats.formatLine());
    }

    // Helper: smooth real-time pump while fling animation runs
    Future<void> flingAndPump(Finder target, Offset offset, double speed) async {
      final center = tester.getCenter(target);
      await tester.flingFrom(center, offset, speed);
      for (int i = 0; i < 30; i++) {
        await tester.pump(const Duration(milliseconds: 16));
      }
      await tester.pumpAndSettle();
    }

    Future<void> tapTab(String label) async {
      await tester.tap(find.text(label).last, warnIfMissed: false);
    }

    // ------------------------------------------------------------------
    // FLOW 1: Home fast fling scroll (up & down)
    // ------------------------------------------------------------------
    await runFlow('1_Home_FastFling', () async {
      final homeList = find.byKey(const PageStorageKey('home_list'));
      expect(homeList, findsOneWidget);
      for (int i = 0; i < 3; i++) {
        await flingAndPump(homeList, const Offset(0, -650), 2600);
        await flingAndPump(homeList, const Offset(0, 650), 2600);
      }
    });

    // ------------------------------------------------------------------
    // FLOW 2: Calendar fast scroll + tapping 4 different days
    // ------------------------------------------------------------------
    await tapTab('Calendar');
    await tester.pumpAndSettle();
    await runFlow('2_Calendar_ScrollAndDays', () async {
      final calList = find.byKey(const PageStorageKey('calendar_list'));
      expect(calList, findsOneWidget);
      await flingAndPump(calList, const Offset(0, -600), 2400);
      await flingAndPump(calList, const Offset(0, 600), 2400);

      for (final day in ['5', '12', '18', '24']) {
        final dayFinder = find.text(day);
        if (dayFinder.evaluate().isNotEmpty) {
          await tester.tap(dayFinder.first, warnIfMissed: false);
          await tester.pumpAndSettle();
        }
      }
      final showAll = find.text('Show all');
      if (showAll.evaluate().isNotEmpty) {
        await tester.tap(showAll.first, warnIfMissed: false);
        await tester.pumpAndSettle();
      }
      await flingAndPump(calList, const Offset(0, -500), 2200);
      await flingAndPump(calList, const Offset(0, 500), 2200);
    });

    // ------------------------------------------------------------------
    // FLOW 3: Bills fast scroll
    // ------------------------------------------------------------------
    await tapTab('Bills');
    await tester.pumpAndSettle();
    await runFlow('3_Bills_FastScroll', () async {
      final billsList = find.byKey(const PageStorageKey('bills_list'));
      expect(billsList, findsOneWidget);
      for (int i = 0; i < 3; i++) {
        await flingAndPump(billsList, const Offset(0, -700), 3000);
        await flingAndPump(billsList, const Offset(0, 700), 3000);
      }
    });

    // ------------------------------------------------------------------
    // FLOW 4: Settings fast scroll + expanding Advanced & For Tech Folks
    //         + switching Light/Dark + 3 accents
    // ------------------------------------------------------------------
    await tapTab('Settings');
    await tester.pumpAndSettle();
    await runFlow('4_Settings_ScrollExpandThemes', () async {
      final settingsList = find.byKey(const PageStorageKey('settings_list'));
      expect(settingsList, findsOneWidget);

      await flingAndPump(settingsList, const Offset(0, -700), 2600);
      await flingAndPump(settingsList, const Offset(0, -700), 2600);

      final adv = find.text('Advanced');
      if (adv.evaluate().isNotEmpty) {
        await tester.ensureVisible(adv.first);
        await tester.tap(adv.first, warnIfMissed: false);
        await tester.pumpAndSettle();
      }
      await flingAndPump(settingsList, const Offset(0, -450), 1800);
      final tech = find.text('For Tech Folks');
      if (tech.evaluate().isNotEmpty) {
        await tester.ensureVisible(tech.first);
        await tester.tap(tech.first, warnIfMissed: false);
        await tester.pumpAndSettle();
      }
      expect(find.byType(ErrorWidget), findsNothing);

      // Scroll back to top for Mode & Accent switches
      await flingAndPump(settingsList, const Offset(0, 900), 3200);
      await flingAndPump(settingsList, const Offset(0, 900), 3200);

      for (final label in ['Light', 'Coral', 'Sage', 'Sky', 'Dark', 'Clear']) {
        final target = find.text(label);
        if (target.evaluate().isNotEmpty) {
          await tester.tap(target.first, warnIfMissed: false);
          await tester.pumpAndSettle();
        }
      }
    });

    // ------------------------------------------------------------------
    // FLOW 5: Rapid tab switching (Home -> Calendar -> Bills -> Settings x 4)
    // ------------------------------------------------------------------
    await tapTab('Home');
    await tester.pumpAndSettle();
    await runFlow('5_RapidTabSwitching_4x4', () async {
      const tabs = ['Home', 'Calendar', 'Bills', 'Settings'];
      for (int loop = 0; loop < 4; loop++) {
        for (final label in tabs) {
          await tapTab(label);
          for (int f = 0; f < 6; f++) {
            await tester.pump(const Duration(milliseconds: 16));
          }
        }
      }
      await tester.pumpAndSettle();
    });

    // ------------------------------------------------------------------
    // FLOW 6: AddBillSheet open + fast scrolling 87 services + search query
    // ------------------------------------------------------------------
    await tapTab('Home');
    await tester.pumpAndSettle();
    await runFlow('6_AddBillSheet_87Services_Search', () async {
      await tester.tap(find.byTooltip('Add bill'), warnIfMissed: false);
      await tester.pumpAndSettle();

      // Fast scroll through the 87-service ListView.builder inside the sheet
      final sheetList = find.descendant(
        of: find.byType(BottomSheet),
        matching: find.byWidgetPredicate(
          (w) => w is ListView && w.scrollDirection == Axis.vertical,
        ),
      );
      expect(sheetList, findsOneWidget);
      await flingAndPump(sheetList, const Offset(0, -800), 3400);
      await flingAndPump(sheetList, const Offset(0, -800), 3400);
      await flingAndPump(sheetList, const Offset(0, 800), 3400);

      // Type search queries
      final searchField = find.descendant(
        of: find.byType(BottomSheet),
        matching: find.byType(TextField),
      );
      expect(searchField, findsOneWidget);
      await tester.enterText(searchField, 'net');
      await tester.pump(const Duration(milliseconds: 150));
      await tester.pumpAndSettle();
      await tester.enterText(searchField, 'spot');
      await tester.pump(const Duration(milliseconds: 150));
      await tester.pumpAndSettle();
      await tester.enterText(searchField, '');
      await tester.pump(const Duration(milliseconds: 150));
      await tester.pumpAndSettle();

      await tester.tap(find.byTooltip('Close').last, warnIfMissed: false);
      await tester.pumpAndSettle();
    });

    // Aggregate summary across all 6 flows
    final allTimings = <FrameTiming>[
      for (final r in results) ...r.timings,
    ];
    final totalWall = results.fold<int>(0, (a, b) => a + b.wallMs);
    final agg = _FlowStats(
      name: 'ALL_6_FLOWS_COMBINED',
      timings: allTimings,
      wallMs: totalWall,
    );
    // ignore: avoid_print
    print(agg.formatLine());

    binding.reportData = {
      'flows': [for (final r in results) r.toSummary()],
      'combined': agg.toSummary(),
    };

    expect(tester.takeException(), isNull);
    expect(find.byType(ErrorWidget), findsNothing);
    await engine.close();
  });
}
