import 'package:flutter/material.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:renewpane/privacy/frost_money.dart';
import 'package:renewpane/privacy/privacy_overlay.dart';
import 'package:renewpane/theme/rp_tokens.dart';

void main() {
  testWidgets('FrostMoney shows text when unfrosted and Price hidden when frosted', (tester) async {
    final tokens = RpTokens.resolve(
      GlassPresetId.liquidGlass,
      GlassAccentId.clearGlass,
    );

    await tester.pumpWidget(
      MaterialApp(
        home: Scaffold(
          body: Column(
            children: [
              FrostMoney('\$17.99', tokens: tokens, frost: false),
              FrostMoney('\$17.99', tokens: tokens, frost: true, hero: false),
              FrostMoney('\$99.00', tokens: tokens, frost: true, hero: true),
            ],
          ),
        ),
      ),
    );

    expect(find.text('\$17.99'), findsOneWidget);
    expect(find.bySemanticsLabel('Price hidden'), findsNWidgets(2));
    // Both hero AND per-service frosted prices use real ImageFiltered blur (never solid white box!)
    expect(find.byType(ImageFiltered), findsNWidgets(2));
  });

  testWidgets('PrivacyOverlay renders Renewpane and Prices hidden', (tester) async {
    final tokens = RpTokens.resolve(
      GlassPresetId.liquidGlass,
      GlassAccentId.clearGlass,
    );
    await tester.pumpWidget(
      MaterialApp(
        home: Stack(
          children: [
            PrivacyOverlay(tokens: tokens),
          ],
        ),
      ),
    );

    expect(find.text('Renewpane'), findsOneWidget);
    expect(find.text('Prices hidden'), findsOneWidget);
  });

  testWidgets('FrostTrialText masks renewal price when Privacy Frost is on',
      (tester) async {
    final tokens = RpTokens.resolve(
      GlassPresetId.liquidGlass,
      GlassAccentId.clearGlass,
    );
    const trialText = 'Ends in 2 days, then \$59.99 a month';

    await tester.pumpWidget(
      MaterialApp(
        home: Scaffold(
          body: Column(
            children: [
              FrostTrialText(
                trialText,
                tokens: tokens,
                frost: false,
                amountText: '\$59.99',
              ),
              FrostTrialText(
                trialText,
                tokens: tokens,
                frost: true,
                amountText: '\$59.99',
              ),
            ],
          ),
        ),
      ),
    );

    // Only the unfrosted instance exposes '$59.99' in plain text; the frosted
    // instance replaces it with a FrostMoney pill.
    expect(find.textContaining('\$59.99'), findsOneWidget);
    expect(
      find.descendant(
        of: find.byType(FrostTrialText).last,
        matching: find.byType(FrostMoney),
      ),
      findsOneWidget,
    );
  });
}
