import 'package:flutter/material.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:renewpane/app.dart';
import 'package:renewpane/core/ffi/dto.dart';
import 'package:renewpane/core/ffi/fake_engine.dart';
import 'package:renewpane/core/native/native_bridge.dart';
import 'package:renewpane/state/app_controller.dart';
import 'package:renewpane/theme/ambient_backdrop.dart';
import 'package:renewpane/theme/liquid_glass_shader.dart';
import 'package:renewpane/theme/rp_tokens.dart';
import 'package:renewpane/theme/sheet_backdrop.dart';

void main() {
  test('Strategy B is the default Liquid Glass backdrop strategy', () {
    expect(kActiveGlassStrategy, equals(GlassRenderStrategy.strategyB));
  });

  testWidgets('LiquidGlassShader & LiquidGlassLens gracefully fall back in flutter_test',
      (tester) async {
    await LiquidGlassShader.warmUp();
    final darkGlass = RpTokens.resolveAppearance(
      RpThemeMode.dark,
      SurfaceStyle.liquidGlass,
      GlassAccentId.clearGlass,
    );
    final lightMatte = RpTokens.resolveAppearance(
      RpThemeMode.light,
      SurfaceStyle.cleanMatte,
      GlassAccentId.coral,
    );

    await tester.pumpWidget(
      MaterialApp(
        home: Scaffold(
          body: Column(
            children: [
              SizedBox(
                width: 240,
                height: 60,
                child: LiquidGlassLens(
                  tokens: darkGlass,
                  child: const Center(child: Text('Glass Lens')),
                ),
              ),
              SizedBox(
                width: 240,
                height: 60,
                child: LiquidGlassLens(
                  tokens: lightMatte,
                  child: const Center(child: Text('Matte Lens')),
                ),
              ),
            ],
          ),
        ),
      ),
    );
    await tester.pumpAndSettle();

    expect(find.text('Glass Lens'), findsOneWidget);
    expect(find.text('Matte Lens'), findsOneWidget);
    expect(tester.takeException(), isNull);
  });

  testWidgets('SheetBackdropCapture returns null safely when rootKey is unmounted',
      (tester) async {
    BuildContext? capturedCtx;
    await tester.pumpWidget(
      MaterialApp(
        home: Builder(
          builder: (ctx) {
            capturedCtx = ctx;
            return const SizedBox.shrink();
          },
        ),
      ),
    );
    final snap = await SheetBackdropCapture.captureBlurredScene(capturedCtx!);
    expect(snap, isNull);
  });

  testWidgets('CalendarScreen renders live bill agenda and filters by tapped day',
      (tester) async {
    tester.view.physicalSize = const Size(412, 915);
    tester.view.devicePixelRatio = 1.0;
    addTearDown(() {
      tester.view.resetPhysicalSize();
      tester.view.resetDevicePixelRatio();
    });

    final fake = FakeEngine(
      initialSubs: const [
        SubscriptionItem(
          id: 'sub-netflix',
          name: 'Netflix',
          serviceSlug: 'netflix',
          category: 'streaming',
          amountMinor: 1799,
          currencyCode: 'USD',
          cycle: {'kind': 'monthly', 'dayOfMonth': 18, 'anchorDate': '2026-12-18'},
          statusKind: 'active',
          cancelUrl: null,
          cancelStepsHint: null,
          notes: '',
          brandColor: '#E50914',
          view: SubscriptionView(
            isSample: false,
            iconSlug: 'netflix',
            amountText: '\$17.99',
            cycleText: 'every month',
            nextDueDate: '2026-12-18',
            nextDueText: 'Fri, Dec 18',
            isTrial: false,
            trialText: null,
            trialUrgent: false,
            stillUsingEligible: true,
          ),
        ),
      ],
    );
    final ctrl = AppController(
      engine: fake,
      nativeBridge: const NoopNativeBridge(),
      todayOverride: '2026-12-15',
      dbPathOverride: 'fake.db',
    );
    await ctrl.boot();
    ctrl.setTab(1);

    await tester.pumpWidget(RenewpaneApp(controller: ctrl));
    await tester.pumpAndSettle();

    // Default agenda lists all month bills (no dead space below calendar!)
    expect(find.text('Bills in December (1)'), findsOneWidget);
    expect(find.text('Netflix'), findsOneWidget);
    expect(find.text('Dec 18'), findsOneWidget);

    // Tap an empty day (day 10) -> instant inline empty state + Show all chip
    await tester.tap(find.text('10').first);
    await tester.pumpAndSettle();
    expect(find.text('Dec 10'), findsOneWidget);
    expect(find.text('Nothing due on Dec 10.'), findsOneWidget);
    expect(find.text('Show all'), findsOneWidget);

    // Tap Show all -> restores full month agenda
    await tester.tap(find.text('Show all'));
    await tester.pumpAndSettle();
    expect(find.text('Bills in December (1)'), findsOneWidget);
    expect(find.text('Netflix'), findsOneWidget);
    expect(tester.takeException(), isNull);
  });
}
