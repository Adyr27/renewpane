import 'package:flutter/material.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:renewpane/app.dart';
import 'package:renewpane/core/ffi/engine.dart';
import 'package:renewpane/core/native/native_bridge.dart';
import 'package:renewpane/icons/brand_icon.dart';
import 'package:renewpane/sheets/add_bill_sheet.dart';
import 'package:renewpane/sheets/sync_sheet.dart';
import 'package:renewpane/state/app_controller.dart';
import 'package:renewpane/theme/rp_tokens.dart';

void main() {
  testWidgets('All 4 tabs and modals render without overflow at 360x800 and textScale 1.3', (tester) async {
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
    ctrl.initResult =
        await engine.initScreenshot(fixture: 'stress', today: '2026-12-15');
    await engine.updateSettings({
      'textScale': 'large',
      'paydaySplit': {'enabled': true, 'dayA': 15, 'dayB': 30},
    });
    ctrl.settings = await engine.getSettings();
    ctrl.tokens = RpTokens.resolveAppearance(
      ctrl.settings.themeMode,
      ctrl.settings.surfaceStyle,
      ctrl.settings.glassAccent,
    );
    ctrl.initialized = true;
    await ctrl.refreshAll();

    await tester.pumpWidget(RenewpaneApp(controller: ctrl));
    await tester.pumpAndSettle();

    // 1. Home tab (Privacy Frost eye button sits beside "This month")
    expect(find.text('This month'), findsOneWidget);
    expect(find.byTooltip('Hide prices'), findsOneWidget);
    await tester.scrollUntilVisible(
      find.textContaining('Super Long Streaming'),
      200,
      scrollable: find.byType(Scrollable).first,
    );
    expect(find.textContaining('Super Long Streaming'), findsWidgets);

    // 2. Calendar tab (rounded squares; 12 bills on day 18 -> +11 badge)
    ctrl.setTab(1);
    await tester.pumpAndSettle();
    expect(find.text('+11'), findsOneWidget);

    // 3. Bills tab (Split by payday enabled at 360dp + textScale 1.3!)
    ctrl.setTab(2);
    await tester.pumpAndSettle();
    expect(find.text('Search your bills'), findsOneWidget);
    expect(find.text('Paydays: 15 & 30 (Change)'), findsOneWidget);

    // 4. Settings tab (Mode, Surface, Glass Accent, stacked Text size!)
    ctrl.setTab(3);
    await tester.pumpAndSettle();
    expect(find.text('Mode'), findsOneWidget);
    expect(find.text('Surface'), findsOneWidget);
    expect(find.text('Text size'), findsOneWidget);

    // 5. Add Bill Sheet modal
    final ctx = tester.element(find.text('Mode'));
    showAddBillSheet(ctx);
    await tester.pumpAndSettle();
    expect(find.text('Add a bill or trial'), findsOneWidget);
    await tester.tap(find.byTooltip('Close'));
    await tester.pumpAndSettle();

    // 6. Sync & Lock Sheet modal
    showSyncSheet(ctx);
    await tester.pumpAndSettle();
    expect(find.text('Sync & Lock'), findsWidgets);
    await tester.tap(find.byTooltip('Close'));
    await tester.pumpAndSettle();

    expect(tester.takeException(), isNull);
    await engine.close();
  });
}
