import 'dart:ui';
import 'package:flutter/material.dart';
import '../theme/rp_tokens.dart';

class FrostMoney extends StatelessWidget {
  const FrostMoney(
    this.text, {
    super.key,
    required this.tokens,
    required this.frost,
    this.hero = false,
    this.style,
    this.textAlign,
  });

  final String text;
  final RpTokens tokens;
  final bool frost;
  final bool hero;
  final TextStyle? style;
  final TextAlign? textAlign;

  static final RegExp _digitPattern = RegExp(r'\d');
  static final ImageFilter _heroBlur = ImageFilter.blur(
    sigmaX: 10.0,
    sigmaY: 10.0,
    tileMode: TileMode.decal,
  );
  static final ImageFilter _rowBlur = ImageFilter.blur(
    sigmaX: 6.5,
    sigmaY: 6.5,
    tileMode: TileMode.decal,
  );

  @override
  Widget build(BuildContext context) {
    final effectiveStyle =
        style ?? Theme.of(context).textTheme.bodyLarge ?? const TextStyle();
    if (!frost) {
      return Text(
        text,
        style: effectiveStyle,
        textAlign: textAlign,
        maxLines: 1,
        overflow: TextOverflow.ellipsis,
      );
    }

    // Mask actual digits before blurring so neither the accessibility tree nor
    // deblurring attacks can recover real amounts, while preserving exact width,
    // ink color, and genuine frosted Gaussian blur for BOTH hero and row prices!
    final masked = text.replaceAll(_digitPattern, '8');

    return Semantics(
      label: 'Price hidden',
      excludeSemantics: true,
      child: ImageFiltered(
        imageFilter: hero ? _heroBlur : _rowBlur,
        child: Padding(
          padding: EdgeInsets.symmetric(
            horizontal: hero ? 4.0 : 3.0,
            vertical: hero ? 2.0 : 1.0,
          ),
          child: Text(
            masked,
            style: effectiveStyle,
            textAlign: textAlign,
            maxLines: 1,
            overflow: TextOverflow.ellipsis,
          ),
        ),
      ),
    );
  }
}

class FrostTrialText extends StatelessWidget {
  const FrostTrialText(
    this.text, {
    super.key,
    required this.tokens,
    required this.frost,
    this.amountText,
    this.style,
    this.maxLines,
    this.overflow,
  });

  final String text;
  final RpTokens tokens;
  final bool frost;
  final String? amountText;
  final TextStyle? style;
  final int? maxLines;
  final TextOverflow? overflow;

  static final RegExp _currencyAmountPattern = RegExp(
    r'(?:[$€£¥₱₹₩₫฿₴₦₲₵₡]|(?:USD|PHP|EUR|GBP|JPY|CAD|AUD|SGD|KRW)\s?)\s*\d[\d,]*(?:\.\d+)?',
  );

  @override
  Widget build(BuildContext context) {
    final effectiveStyle =
        style ?? Theme.of(context).textTheme.bodySmall ?? const TextStyle();
    if (!frost) {
      return Text(
        text,
        style: effectiveStyle,
        maxLines: maxLines,
        overflow: overflow,
      );
    }

    String? priceToken;
    int matchStart = -1;
    if (amountText != null && amountText!.isNotEmpty) {
      final idx = text.indexOf(amountText!);
      if (idx >= 0) {
        priceToken = amountText;
        matchStart = idx;
      }
    }
    if (priceToken == null) {
      final m = _currencyAmountPattern.firstMatch(text);
      if (m != null) {
        priceToken = m.group(0);
        matchStart = m.start;
      }
    }

    if (priceToken == null || matchStart < 0) {
      return Text(
        text,
        style: effectiveStyle,
        maxLines: maxLines,
        overflow: overflow,
      );
    }

    final before = text.substring(0, matchStart);
    final after = text.substring(matchStart + priceToken.length);
    return Text.rich(
      TextSpan(
        style: effectiveStyle,
        children: [
          if (before.isNotEmpty) TextSpan(text: before),
          WidgetSpan(
            alignment: PlaceholderAlignment.middle,
            child: FrostMoney(
              priceToken,
              tokens: tokens,
              frost: true,
              style: effectiveStyle,
            ),
          ),
          if (after.isNotEmpty) TextSpan(text: after),
        ],
      ),
      maxLines: maxLines,
      overflow: overflow ?? TextOverflow.clip,
    );
  }
}
