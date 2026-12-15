import 'package:flutter/material.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:renewpane/privacy/frost_money.dart';
import 'package:renewpane/privacy/privacy_overlay.dart';
import 'package:renewpane/theme/rp_tokens.dart';

void main() {
  testWidgets('FrostMoney shows text when unfrosted and Price hidden when frosted', (tester) async {
    final tokens = RpTokens.resolve(
      GlassPresetId.liquidGlass,
      GlassAccentId.liquidGlass,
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
  });

  testWidgets('PrivacyOverlay renders Renewpane and Prices hidden', (tester) async {
    final tokens = RpTokens.resolve(
      GlassPresetId.liquidGlass,
      GlassAccentId.liquidGlass,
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
}
