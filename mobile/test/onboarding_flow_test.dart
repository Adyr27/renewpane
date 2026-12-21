import 'package:flutter_test/flutter_test.dart';
import 'package:renewpane/app.dart';
import 'package:renewpane/core/ffi/dto.dart';
import 'package:renewpane/core/ffi/fake_engine.dart';
import 'package:renewpane/core/native/native_bridge.dart';
import 'package:renewpane/state/app_controller.dart';
import 'package:renewpane/theme/rp_tokens.dart';

void main() {
  testWidgets('Onboarding 3-step flow navigates and loads sample bills', (tester) async {
    final fake = FakeEngine(
      initialSettings: const AppSettings(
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
        onboardingStep: OnboardingStep.pickCurrency,
        paydaySplit: PaydaySplitConfig(enabled: false, dayA: 15, dayB: 30),
        stillUsingPrompts: true,
        privacyFrost: false,
      ),
    );
    final ctrl = AppController(
      engine: fake,
      nativeBridge: const NoopNativeBridge(),
      todayOverride: '2026-12-15',
      dbPathOverride: 'fake.db',
    );
    await ctrl.boot();

    await tester.pumpWidget(RenewpaneApp(controller: ctrl));
    await tester.pumpAndSettle();

    expect(find.text('Step 1 of 3'), findsOneWidget);
    expect(find.text('Which money do you use?'), findsOneWidget);

    await tester.tap(find.text('Next'));
    await tester.pumpAndSettle();

    expect(find.text('Step 2 of 3'), findsOneWidget);
    expect(find.text('Pick a look'), findsOneWidget);

    await tester.tap(find.text('Next'));
    await tester.pumpAndSettle();

    expect(find.text('Step 3 of 3'), findsOneWidget);
    expect(find.text('Add your first bill'), findsOneWidget);

    await tester.tap(find.text('Load 3 sample bills'));
    await tester.pumpAndSettle();

    expect(fake.samplesLoaded, isTrue);
    expect(ctrl.settings.onboardingStep, OnboardingStep.completed);
  });
}
