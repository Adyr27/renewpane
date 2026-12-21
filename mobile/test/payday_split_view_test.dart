import 'package:flutter/material.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:renewpane/app.dart';
import 'package:renewpane/core/ffi/dto.dart';
import 'package:renewpane/core/ffi/fake_engine.dart';
import 'package:renewpane/core/native/native_bridge.dart';
import 'package:renewpane/state/app_controller.dart';
import 'package:renewpane/theme/glass.dart';

void main() {
  testWidgets('Payday split toggle and Change paydays validation', (tester) async {
    final fake = FakeEngine(
      initialSubs: const [
        SubscriptionItem(
          id: 'sub-1',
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
            nextDueText: 'Thu, Dec 18',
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
    ctrl.setTab(2);

    await tester.pumpWidget(RenewpaneApp(controller: ctrl));
    await tester.pumpAndSettle();

    expect(find.text('Split by payday'), findsOneWidget);
    await tester.tap(find.byType(Switch).first);
    await tester.pumpAndSettle();

    expect(find.text('Paycheck on the 15th: Dec 15 to Dec 29'), findsOneWidget);
    expect(find.text('Paydays: 15 & 30 (Change)'), findsOneWidget);

    await tester.tap(find.text('Paydays: 15 & 30 (Change)'));
    await tester.pumpAndSettle();

    expect(find.text('First payday: Pick a day'), findsOneWidget);
    // Tap day 30 for first payday (which makes dayA == 30 >= dayB == 30 -> Save disabled)
    await tester.tap(find.text('30').first);
    await tester.pumpAndSettle();

    expect(find.text('Pick a second payday after the first one.'), findsOneWidget);
    final saveBtn = tester.widget<GlassPrimaryButton>(
      find.widgetWithText(GlassPrimaryButton, 'Save'),
    );
    expect(saveBtn.onPressed, isNull);
  });
}
