import 'package:flutter/material.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:renewpane/app.dart';
import 'package:renewpane/core/ffi/fake_engine.dart';
import 'package:renewpane/core/native/native_bridge.dart';
import 'package:renewpane/state/app_controller.dart';

void main() {
  testWidgets(
    'Settings ExpansionTiles (Advanced & For Tech Folks) expand cleanly in Light & Dark mode without PageStorageKey type clash',
    (tester) async {
      tester.view.physicalSize = const Size(1080, 2400);
      tester.view.devicePixelRatio = 2.625;
      addTearDown(() {
        tester.view.resetPhysicalSize();
        tester.view.resetDevicePixelRatio();
      });

      final ctrl = AppController(
        engine: FakeEngine(),
        nativeBridge: const NoopNativeBridge(),
        todayOverride: '2026-12-15',
        dbPathOverride: 'fake.db',
      );
      await ctrl.boot();
      ctrl.setTab(3); // Settings

      await tester.pumpWidget(RenewpaneApp(controller: ctrl));
      await tester.pumpAndSettle();
      expect(tester.takeException(), isNull);
      expect(find.byType(ErrorWidget), findsNothing);

      final list = find.byKey(const PageStorageKey('settings_list'));
      expect(list, findsOneWidget);

      // Scroll all the way down to Advanced & For Tech Folks.
      await tester.drag(list, const Offset(0, -1000));
      await tester.pumpAndSettle();
      await tester.drag(list, const Offset(0, -1000));
      await tester.pumpAndSettle();
      expect(tester.takeException(), isNull);
      expect(find.byType(ErrorWidget), findsNothing);

      // Expand Advanced.
      expect(find.text('Advanced'), findsOneWidget);
      await tester.tap(find.text('Advanced'));
      await tester.pumpAndSettle();
      expect(find.text('Strict Offline Mode'), findsOneWidget);
      expect(tester.takeException(), isNull);
      expect(find.byType(ErrorWidget), findsNothing);

      // Scroll further down and expand For Tech Folks.
      await tester.drag(list, const Offset(0, -500));
      await tester.pumpAndSettle();
      expect(find.text('For Tech Folks'), findsOneWidget);
      await tester.tap(find.text('For Tech Folks'));
      await tester.pumpAndSettle();
      expect(find.text('Core version'), findsOneWidget);
      expect(tester.takeException(), isNull);
      expect(find.byType(ErrorWidget), findsNothing);

      // Scroll back up to Mode controls and switch Light -> Dark -> Light.
      await tester.drag(list, const Offset(0, 1200));
      await tester.pumpAndSettle();
      await tester.drag(list, const Offset(0, 1200));
      await tester.pumpAndSettle();
      expect(find.text('Light'), findsOneWidget);

      await tester.tap(find.text('Light'));
      await tester.pumpAndSettle();
      expect(ctrl.tokens.isLight, isTrue);
      expect(tester.takeException(), isNull);
      expect(find.byType(ErrorWidget), findsNothing);

      // Scroll back down in Light mode to verify both ExpansionTiles survive
      // scroll recycling + theme switch with zero ErrorWidget.
      await tester.drag(list, const Offset(0, -1000));
      await tester.pumpAndSettle();
      await tester.drag(list, const Offset(0, -1000));
      await tester.pumpAndSettle();
      expect(find.text('Strict Offline Mode'), findsOneWidget);
      expect(find.text('Core version'), findsOneWidget);
      expect(tester.takeException(), isNull);
      expect(find.byType(ErrorWidget), findsNothing);

      // Scroll back up and switch to Dark mode, then back down.
      await tester.drag(list, const Offset(0, 1200));
      await tester.pumpAndSettle();
      await tester.drag(list, const Offset(0, 1200));
      await tester.pumpAndSettle();
      await tester.tap(find.text('Dark'));
      await tester.pumpAndSettle();
      expect(ctrl.tokens.isLight, isFalse);

      await tester.drag(list, const Offset(0, -1000));
      await tester.pumpAndSettle();
      await tester.drag(list, const Offset(0, -1000));
      await tester.pumpAndSettle();
      expect(find.text('Strict Offline Mode'), findsOneWidget);
      expect(find.text('Core version'), findsOneWidget);
      expect(tester.takeException(), isNull);
      expect(find.byType(ErrorWidget), findsNothing);
    },
  );
}
