import 'package:flutter/material.dart';
import 'package:flutter/services.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:integration_test/integration_test.dart';
import 'package:renewpane/app.dart';
import 'package:renewpane/core/ffi/engine.dart';
import 'package:renewpane/core/native/native_bridge.dart';
import 'package:renewpane/icons/brand_icon.dart';
import 'package:renewpane/screenshot/screenshot_mode.dart';
import 'package:renewpane/sheets/sync_sheet.dart';
import 'package:renewpane/state/app_controller.dart';
import 'package:renewpane/theme/ambient_backdrop.dart';
import 'package:renewpane/theme/glass.dart';
import 'package:renewpane/theme/rp_tokens.dart';

void main() {
  final binding = IntegrationTestWidgetsFlutterBinding.ensureInitialized();

  testWidgets('capture all 17 Phase 2 v2.0.0 Android screenshots', (tester) async {
    assert(kScreenshotSuite,
        'Run with --dart-define=RENEWPANE_SCREENSHOT_SUITE=true');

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
      await Future<void>.delayed(const Duration(milliseconds: 120));
      await tester.pumpAndSettle();
      await binding.takeScreenshot(name);
    }

    // 01: Home Dark Liquid Glass (full hero + bills gliding directly behind floating nav bar!)
    await ctrl.debugApply(const ShotSpec(
      themeMode: RpThemeMode.dark,
      surfaceStyle: SurfaceStyle.liquidGlass,
      accent: GlassAccentId.clearGlass,
      tab: 0,
    ));
    await tester.pumpAndSettle();
    await snap('01-home-dark-glass');

    // 02: Home Light Liquid Glass (scrolled so colorful icons refract behind floating nav bar!)
    await ctrl.debugApply(const ShotSpec(
      themeMode: RpThemeMode.light,
      surfaceStyle: SurfaceStyle.liquidGlass,
      accent: GlassAccentId.clearGlass,
      tab: 0,
    ));
    await tester.pumpAndSettle();
    await snap('02-home-light-glass');

    // 03: Home Dark Clean Matte
    await ctrl.debugApply(const ShotSpec(
      themeMode: RpThemeMode.dark,
      surfaceStyle: SurfaceStyle.cleanMatte,
      accent: GlassAccentId.clearGlass,
      tab: 0,
    ));
    await snap('03-home-dark-matte');

    // 04: Home Light Clean Matte
    await ctrl.debugApply(const ShotSpec(
      themeMode: RpThemeMode.light,
      surfaceStyle: SurfaceStyle.cleanMatte,
      accent: GlassAccentId.clearGlass,
      tab: 0,
    ));
    await snap('04-home-light-matte');

    // 05: Calendar Dark Liquid Glass
    await ctrl.debugApply(const ShotSpec(
      themeMode: RpThemeMode.dark,
      surfaceStyle: SurfaceStyle.liquidGlass,
      accent: GlassAccentId.clearGlass,
      tab: 1,
    ));
    await snap('05-calendar-dark-glass');

    // 06: Calendar Light Liquid Glass
    await ctrl.debugApply(const ShotSpec(
      themeMode: RpThemeMode.light,
      surfaceStyle: SurfaceStyle.liquidGlass,
      accent: GlassAccentId.clearGlass,
      tab: 1,
    ));
    await snap('06-calendar-light-glass');

    // 07: Add Service Sheet Dark
    await ctrl.debugApply(const ShotSpec(
      themeMode: RpThemeMode.dark,
      surfaceStyle: SurfaceStyle.liquidGlass,
      accent: GlassAccentId.clearGlass,
      tab: 0,
    ));
    await tester.pumpAndSettle();
    await tester.tap(find.byTooltip('Add bill'));
    await snap('07-add-service-sheet-dark');
    await tester.tap(find.byTooltip('Close').last);
    await tester.pumpAndSettle();

    // 08: Add Service Sheet Light
    await ctrl.debugApply(const ShotSpec(
      themeMode: RpThemeMode.light,
      surfaceStyle: SurfaceStyle.liquidGlass,
      accent: GlassAccentId.clearGlass,
      tab: 0,
    ));
    await tester.pumpAndSettle();
    await tester.tap(find.byTooltip('Add bill'));
    await snap('08-add-service-sheet-light');
    await tester.tap(find.byTooltip('Close').last);
    await tester.pumpAndSettle();

    // 09: Settings Dark Liquid Glass
    await ctrl.debugApply(const ShotSpec(
      themeMode: RpThemeMode.dark,
      surfaceStyle: SurfaceStyle.liquidGlass,
      accent: GlassAccentId.clearGlass,
      tab: 3,
    ));
    await snap('09-settings-dark-glass');

    // 10: Settings Light Liquid Glass
    await ctrl.debugApply(const ShotSpec(
      themeMode: RpThemeMode.light,
      surfaceStyle: SurfaceStyle.liquidGlass,
      accent: GlassAccentId.clearGlass,
      tab: 3,
    ));
    await snap('10-settings-light-glass');

    // 20 & 21: Settings Expanded (BOTH Advanced & For Tech Folks open, Dark & Light, zero grey box!)
    await ctrl.debugApply(const ShotSpec(
      themeMode: RpThemeMode.dark,
      surfaceStyle: SurfaceStyle.liquidGlass,
      accent: GlassAccentId.clearGlass,
      tab: 3,
    ));
    await tester.pumpAndSettle();
    final settingsList = find.byKey(const PageStorageKey('settings_list'));
    await tester.drag(settingsList, const Offset(0, -900));
    await tester.pumpAndSettle();
    await tester.drag(settingsList, const Offset(0, -900));
    await tester.pumpAndSettle();
    await tester.tap(find.text('Advanced'));
    await tester.pumpAndSettle();
    await tester.drag(settingsList, const Offset(0, -500));
    await tester.pumpAndSettle();
    await tester.tap(find.text('For Tech Folks'));
    await tester.pumpAndSettle();
    await tester.drag(settingsList, const Offset(0, -350));
    await tester.pumpAndSettle();
    expect(find.byType(ErrorWidget), findsNothing);
    await snap('20-settings-expanded-dark');

    await ctrl.debugApply(const ShotSpec(
      themeMode: RpThemeMode.light,
      surfaceStyle: SurfaceStyle.liquidGlass,
      accent: GlassAccentId.clearGlass,
      tab: 3,
    ));
    await tester.pumpAndSettle();
    expect(find.byType(ErrorWidget), findsNothing);
    await snap('21-settings-expanded-light');

    // 11: Accent Coral Dark
    await ctrl.debugApply(const ShotSpec(
      themeMode: RpThemeMode.dark,
      surfaceStyle: SurfaceStyle.liquidGlass,
      accent: GlassAccentId.coral,
      tab: 0,
    ));
    await snap('11-accent-coral-dark');

    // 12: Accent Sage Light
    await ctrl.debugApply(const ShotSpec(
      themeMode: RpThemeMode.light,
      surfaceStyle: SurfaceStyle.liquidGlass,
      accent: GlassAccentId.sage,
      tab: 0,
    ));
    await snap('12-accent-sage-light');

    // 13: Accent Sky Dark
    await ctrl.debugApply(const ShotSpec(
      themeMode: RpThemeMode.dark,
      surfaceStyle: SurfaceStyle.liquidGlass,
      accent: GlassAccentId.sky,
      tab: 0,
    ));
    await snap('13-accent-sky-dark');

    // 14: Accent Amber Light
    await ctrl.debugApply(const ShotSpec(
      themeMode: RpThemeMode.light,
      surfaceStyle: SurfaceStyle.liquidGlass,
      accent: GlassAccentId.amber,
      tab: 0,
    ));
    await snap('14-accent-amber-light');

    // 15: Sync & Lock E2E Sheet Dark
    await ctrl.debugApply(const ShotSpec(
      themeMode: RpThemeMode.dark,
      surfaceStyle: SurfaceStyle.liquidGlass,
      accent: GlassAccentId.clearGlass,
      tab: 3,
    ));
    await tester.pumpAndSettle();
    final ctx = tester.element(find.text('Settings').first);
    showSyncSheet(ctx);
    await snap('15-sync-e2e-dark');
    await tester.tap(find.byTooltip('Close').last);
    await tester.pumpAndSettle();

    // 18 & 19: Privacy Frost (verify per-service numbers are real Gaussian blur, not white boxes!)
    await ctrl.debugApply(const ShotSpec(
      themeMode: RpThemeMode.light,
      surfaceStyle: SurfaceStyle.liquidGlass,
      accent: GlassAccentId.clearGlass,
      tab: 0,
      frost: true,
    ));
    await snap('18-home-privacy-frost-light');

    await ctrl.debugApply(const ShotSpec(
      themeMode: RpThemeMode.dark,
      surfaceStyle: SurfaceStyle.liquidGlass,
      accent: GlassAccentId.clearGlass,
      tab: 0,
      frost: true,
    ));
    await snap('19-home-privacy-frost-dark');

    // 16 & 17: 87-icon Contact Sheets (Dark & Light Liquid Glass)
    final darkTokens = RpTokens.resolveAppearance(
      RpThemeMode.dark,
      SurfaceStyle.liquidGlass,
      GlassAccentId.clearGlass,
    );
    final lightTokens = RpTokens.resolveAppearance(
      RpThemeMode.light,
      SurfaceStyle.liquidGlass,
      GlassAccentId.clearGlass,
    );
    await IconRegistry.prewarmAllBrandIconsBothModes(
      darkInk: darkTokens.primaryInk,
      lightInk: lightTokens.primaryInk,
    );
    final allSlugs = IconRegistry.allBrandSlugs();

    await tester.pumpWidget(
      MaterialApp(
        debugShowCheckedModeBanner: false,
        home: _BrandContactSheet(
          tokens: darkTokens,
          slugs: allSlugs,
          title: 'Renewpane v2.0.1 Brand Icons (${allSlugs.length}) - Dark Glass',
        ),
      ),
    );
    await snap('16-brand-icons-contact-sheet-dark');

    await tester.pumpWidget(
      MaterialApp(
        debugShowCheckedModeBanner: false,
        home: _BrandContactSheet(
          tokens: lightTokens,
          slugs: allSlugs,
          title: 'Renewpane v2.0.1 Brand Icons (${allSlugs.length}) - Light Glass',
        ),
      ),
    );
    await snap('17-brand-icons-contact-sheet-light');

    await engine.close();
  });
}

class _BrandContactSheet extends StatelessWidget {
  const _BrandContactSheet({
    required this.tokens,
    required this.slugs,
    required this.title,
  });

  final RpTokens tokens;
  final List<String> slugs;
  final String title;

  @override
  Widget build(BuildContext context) {
    final overlayStyle = SystemUiOverlayStyle(
      statusBarColor: Colors.transparent,
      statusBarIconBrightness:
          tokens.isLight ? Brightness.dark : Brightness.light,
      statusBarBrightness:
          tokens.isLight ? Brightness.light : Brightness.dark,
      systemNavigationBarColor: Colors.transparent,
      systemNavigationBarIconBrightness:
          tokens.isLight ? Brightness.dark : Brightness.light,
      systemNavigationBarContrastEnforced: false,
      systemStatusBarContrastEnforced: false,
    );
    return AnnotatedRegion<SystemUiOverlayStyle>(
      value: overlayStyle,
      child: Scaffold(
        backgroundColor: tokens.scaffold,
        body: AmbientBackdrop(
          tokens: tokens,
          child: SafeArea(
            child: Padding(
              padding: const EdgeInsets.fromLTRB(10, 10, 10, 10),
              child: Column(
                crossAxisAlignment: CrossAxisAlignment.stretch,
                children: [
                  Text(
                    title,
                    textAlign: TextAlign.center,
                    style: TextStyle(
                      fontSize: 13,
                      fontWeight: FontWeight.w700,
                      color: tokens.primaryInk,
                    ),
                  ),
                  const SizedBox(height: 8),
                  Expanded(
                    child: GridView.builder(
                      physics: const NeverScrollableScrollPhysics(),
                      itemCount: slugs.length,
                      gridDelegate:
                          const SliverGridDelegateWithFixedCrossAxisCount(
                        crossAxisCount: 9,
                        crossAxisSpacing: 4,
                        mainAxisSpacing: 4,
                        childAspectRatio: 0.72,
                      ),
                      itemBuilder: (ctx, i) {
                        final slug = slugs[i];
                        final shortLabel = slug
                            .replaceAll('-postpaid', '')
                            .replaceAll('-unlimited', '')
                            .replaceAll('-premium', '')
                            .replaceAll('-plus', '+')
                            .replaceAll('openai-', '')
                            .replaceAll('anthropic-', '');
                        return GlassCard(
                          tokens: tokens,
                          showShadow: false,
                          borderRadius: 8,
                          padding: const EdgeInsets.symmetric(
                              horizontal: 2, vertical: 3),
                          child: Column(
                            mainAxisAlignment: MainAxisAlignment.center,
                            children: [
                              BrandIcon(
                                slug: slug,
                                tokens: tokens,
                                size: 24,
                              ),
                              const SizedBox(height: 2),
                              Text(
                                shortLabel,
                                maxLines: 1,
                                overflow: TextOverflow.clip,
                                textAlign: TextAlign.center,
                                style: TextStyle(
                                  fontSize: 6.5,
                                  height: 1.0,
                                  color: tokens.mutedInk,
                                ),
                              ),
                            ],
                          ),
                        );
                      },
                    ),
                  ),
                ],
              ),
            ),
          ),
        ),
      ),
    );
  }
}
