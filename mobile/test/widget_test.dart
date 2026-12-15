import 'package:flutter_test/flutter_test.dart';
import 'package:renewpane/app.dart';
import 'package:renewpane/core/ffi/fake_engine.dart';
import 'package:renewpane/core/native/native_bridge.dart';
import 'package:renewpane/state/app_controller.dart';

void main() {
  testWidgets('RenewpaneApp boots with FakeEngine', (tester) async {
    final ctrl = AppController(
      engine: FakeEngine(),
      nativeBridge: const NoopNativeBridge(),
      todayOverride: '2026-12-15',
      dbPathOverride: 'fake.db',
    );
    await ctrl.boot();
    await tester.pumpWidget(RenewpaneApp(controller: ctrl));
    await tester.pumpAndSettle();

    expect(find.text('Renewpane'), findsOneWidget);
    expect(find.text('This month'), findsOneWidget);
    expect(find.text('\$17.99'), findsOneWidget);
  });
}
