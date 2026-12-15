import 'package:flutter/material.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:renewpane/app.dart';
import 'package:renewpane/core/ffi/engine.dart';
import 'package:renewpane/core/native/native_bridge.dart';
import 'package:renewpane/icons/brand_icon.dart';
import 'package:renewpane/state/app_controller.dart';
import 'package:renewpane/theme/rp_tokens.dart';

void main() {
  testWidgets('Stress fixture renders without overflow at 360x800 and textScale 1.3', (tester) async {
    tester.view.physicalSize = const Size(360, 800);
    tester.view.devicePixelRatio = 1.0;
    tester.platformDispatcher.textScaleFactorTestValue = 1.3;
    addTearDown(() {
      tester.view.resetPhysicalSize();
      tester.view.resetDevicePixelRatio();
      tester.platformDispatcher.clearTextScaleFactorTestValue();
    });

    final engine = FfiEngine();
    final ctrl = AppController(
      engine: engine,
      nativeBridge: const NoopNativeBridge(),
      todayOverride: '2026-12-15',
    );
    IconRegistry.install(await engine.getCatalogIcons());
    ctrl.currencies = await engine.listCurrencies();
    ctrl.initResult = await engine.initScreenshot(fixture: 'stress', today: '2026-12-15');
    await engine.updateSettings({'textScale': 'large'});
    ctrl.settings = await engine.getSettings();
    ctrl.tokens = RpTokens.resolve(ctrl.settings.glassPreset, ctrl.settings.glassAccent);
    ctrl.initialized = true;
    await ctrl.refreshAll();

    await tester.pumpWidget(RenewpaneApp(controller: ctrl));
    await tester.pumpAndSettle();

    // Home (scroll to Next 7 days so the 80-char name renders inside the 360x800 viewport)
    await tester.scrollUntilVisible(
      find.textContaining('Super Long Streaming'),
      200,
      scrollable: find.byType(Scrollable).first,
    );
    expect(find.textContaining('Super Long Streaming'), findsWidgets);

    // Calendar (12 bills on day 18 -> +10 badge)
    ctrl.setTab(1);
    await tester.pumpAndSettle();
    expect(find.text('+10'), findsOneWidget);

    // Bills
    ctrl.setTab(2);
    await tester.pumpAndSettle();
    expect(find.text('Search your bills'), findsOneWidget);

    await engine.close();
  });
}
