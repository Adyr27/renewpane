import 'package:flutter_test/flutter_test.dart';
import 'package:integration_test/integration_test.dart';
import 'package:renewpane/app.dart';
import 'package:renewpane/core/ffi/dto.dart';
import 'package:renewpane/core/ffi/engine.dart';
import 'package:renewpane/core/native/native_bridge.dart';
import 'package:renewpane/screenshot/screenshot_mode.dart';
import 'package:renewpane/state/app_controller.dart';
import 'package:renewpane/theme/rp_tokens.dart';

void main() {
  final binding = IntegrationTestWidgetsFlutterBinding.ensureInitialized();

  testWidgets('capture all 18 Android screenshots', (tester) async {
    assert(kScreenshotSuite, 'Run with --dart-define=RENEWPANE_SCREENSHOT_SUITE=true');

    final engine = FfiEngine();
    final ctrl = AppController(
      engine: engine,
      nativeBridge: const NoopNativeBridge(),
      todayOverride: '2026-12-15',
    );
    await ctrl.boot();

    await tester.pumpWidget(RenewpaneApp(controller: ctrl));
    await tester.pumpAndSettle();

    await binding.convertFlutterSurfaceToImage();
    await tester.pumpAndSettle();

    Future<void> snap(String name) async {
      await tester.pumpAndSettle();
      await binding.takeScreenshot(name);
    }

    // 01: Home Liquid Glass Dark
    await ctrl.debugApply(const ShotSpec(
      preset: GlassPresetId.liquidGlass,
      accent: GlassAccentId.liquidGlass,
      tab: 0,
    ));
    await snap('01-home-liquid-glass-dark');

    // 02: Home Warm Paper Light + Coral
    await ctrl.debugApply(const ShotSpec(
      preset: GlassPresetId.warmPaper,
      accent: GlassAccentId.coral,
      tab: 0,
    ));
    await snap('02-home-warm-paper-light');

    // 03: Home Smoked Obsidian + Sage
    await ctrl.debugApply(const ShotSpec(
      preset: GlassPresetId.smokedObsidian,
      accent: GlassAccentId.sage,
      tab: 0,
    ));
    await snap('03-home-smoked-obsidian');

    // 04: Calendar Liquid Glass
    await ctrl.debugApply(const ShotSpec(
      preset: GlassPresetId.liquidGlass,
      accent: GlassAccentId.liquidGlass,
      tab: 1,
    ));
    await snap('04-calendar');

    // 05: Calendar day sheet (day 18 has bills in rich fixture — or day 17/18; let's tap day 18)
    await tester.tap(find.text('18').first);
    await snap('05-calendar-day-sheet');
    await tester.tap(find.byTooltip('Close'));
    await tester.pumpAndSettle();

    // 06: Bills all Stone Studio + Sky
    await ctrl.debugApply(const ShotSpec(
      preset: GlassPresetId.stoneStudio,
      accent: GlassAccentId.sky,
      tab: 2,
    ));
    await snap('06-bills-all');

    // 07: Bills payday split 15/30
    await ctrl.debugApply(const ShotSpec(
      preset: GlassPresetId.liquidGlass,
      accent: GlassAccentId.liquidGlass,
      tab: 2,
      paydaySplit: PaydaySplitConfig(enabled: true, dayA: 15, dayB: 30),
    ));
    await snap('07-bills-payday-split');

    // 08: Settings
    await ctrl.debugApply(const ShotSpec(
      preset: GlassPresetId.liquidGlass,
      accent: GlassAccentId.liquidGlass,
      tab: 3,
    ));
    await snap('08-settings');

    // 09: Add bill sheet
    await ctrl.debugApply(const ShotSpec(
      preset: GlassPresetId.liquidGlass,
      accent: GlassAccentId.liquidGlass,
      tab: 0,
    ));
    await tester.pumpAndSettle();
    await tester.tap(find.byTooltip('Add bill'));
    await snap('09-add-bill-sheet');

    // 10: Bill form (tap Netflix -> Standard plan)
    await tester.tap(find.text('Netflix').first);
    await tester.pumpAndSettle();
    await tester.tap(find.text('Standard').first);
    await snap('10-bill-form');
    await tester.tap(find.byTooltip('Close').last);
    await tester.pumpAndSettle();
    await tester.tap(find.byTooltip('Close').last);
    await tester.pumpAndSettle();
    await tester.tap(find.byTooltip('Close').last);
    await tester.pumpAndSettle();

    // 11: Onboarding 1 currency
    await ctrl.debugApply(const ShotSpec(
      onboardingStep: OnboardingStep.pickCurrency,
    ));
    await snap('11-onboarding-1-currency');

    // 12: Onboarding 2 theme
    await ctrl.debugApply(const ShotSpec(
      onboardingStep: OnboardingStep.pickTheme,
    ));
    await snap('12-onboarding-2-theme');

    // 13: Onboarding 3 first bill
    await ctrl.debugApply(const ShotSpec(
      onboardingStep: OnboardingStep.firstBill,
    ));
    await snap('13-onboarding-3-first-bill');

    // 14: Privacy frost home
    await ctrl.debugApply(const ShotSpec(
      preset: GlassPresetId.liquidGlass,
      accent: GlassAccentId.liquidGlass,
      tab: 0,
      frost: true,
    ));
    await snap('14-privacy-frost-home');

    // 15: Stress home
    await ctrl.debugApply(const ShotSpec(
      fixture: 'stress',
      tab: 0,
    ));
    await snap('15-stress-home');

    // 16: Stress calendar (12-bill day)
    await ctrl.debugApply(const ShotSpec(
      fixture: 'stress',
      tab: 1,
    ));
    await snap('16-stress-calendar');

    // 17: Stress bills (textScale Large)
    await ctrl.debugApply(const ShotSpec(
      fixture: 'stress',
      tab: 2,
      largeText: true,
    ));
    await snap('17-stress-bills');

    // 18: Update banner
    await ctrl.debugApply(const ShotSpec(
      fixture: 'rich',
      tab: 0,
      fakeUpdate: true,
    ));
    await snap('18-update-banner');

    await engine.close();
  });
}
