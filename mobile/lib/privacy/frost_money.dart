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

    if (hero) {
      return Semantics(
        label: 'Price hidden',
        excludeSemantics: true,
        child: ImageFiltered(
          imageFilter: ImageFilter.blur(sigmaX: 10, sigmaY: 10),
          child: Text(
            text,
            style: effectiveStyle,
            textAlign: textAlign,
            maxLines: 1,
            overflow: TextOverflow.ellipsis,
          ),
        ),
      );
    }

    final fontSize = effectiveStyle.fontSize ?? 16.0;
    final painter = TextPainter(
      text: TextSpan(text: text, style: effectiveStyle),
      textDirection: Directionality.of(context),
      maxLines: 1,
    )..layout();
    final measuredWidth = painter.width.clamp(44.0, 140.0);

    return Semantics(
      label: 'Price hidden',
      child: SizedBox(
        width: measuredWidth,
        height: fontSize * 1.25,
        child: DecoratedBox(
          decoration: BoxDecoration(
            color: tokens.elevatedGlass,
            borderRadius: BorderRadius.circular(8),
            border: Border.all(color: tokens.hairline, width: 1),
          ),
        ),
      ),
    );
  }
}
