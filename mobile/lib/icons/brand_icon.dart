import 'package:flutter/material.dart';
import 'package:flutter_svg/flutter_svg.dart';
import '../core/ffi/dto.dart';
import '../theme/rp_tokens.dart';

class IconRegistry {
  IconRegistry._();

  static CatalogIconBundle? bundle;
  static final Map<String, String> _svgCache = {};

  static void install(CatalogIconBundle data) {
    bundle = data;
    _svgCache.clear();
  }

  static String? svgFor(
    String slug, {
    required bool isLight,
    required Color fallbackInk,
  }) {
    final b = bundle;
    if (b == null) return null;
    final entry = b.bySlug[slug] ?? b.bySlug['icon-wallet'];
    if (entry == null) return null;

    var hex = entry.officialHex;
    if (hex != null && !isLight && _isVeryDarkHex(hex)) {
      hex = _colorToHex(fallbackInk);
    }
    hex ??= _colorToHex(fallbackInk);

    final key = '$slug|$hex';
    return _svgCache.putIfAbsent(key, () => entry.toSvgString(fillHex: hex!));
  }

  static bool _isVeryDarkHex(String hex) {
    final clean = hex.replaceFirst('#', '');
    if (clean.length != 6) return false;
    final r = int.tryParse(clean.substring(0, 2), radix: 16) ?? 255;
    final g = int.tryParse(clean.substring(2, 4), radix: 16) ?? 255;
    final b = int.tryParse(clean.substring(4, 6), radix: 16) ?? 255;
    return (0.299 * r + 0.587 * g + 0.114 * b) < 42;
  }

  static String _colorToHex(Color c) =>
      '#${c.toARGB32().toRadixString(16).padLeft(8, '0').substring(2).toUpperCase()}';
}

class BrandIcon extends StatelessWidget {
  const BrandIcon({
    super.key,
    required this.slug,
    required this.tokens,
    this.size = 32,
    this.color,
  });

  final String slug;
  final RpTokens tokens;
  final double size;
  final Color? color;

  @override
  Widget build(BuildContext context) {
    final svg = IconRegistry.svgFor(
      slug,
      isLight: tokens.isLight,
      fallbackInk: color ?? tokens.primaryInk,
    );
    if (svg == null) {
      return SizedBox(width: size, height: size);
    }
    return SvgPicture.string(
      svg,
      width: size,
      height: size,
    );
  }
}

class EclipseFoldLogo extends StatelessWidget {
  const EclipseFoldLogo({
    super.key,
    required this.tokens,
    this.size = 28,
    this.micro = true,
  });

  final RpTokens tokens;
  final double size;
  final bool micro;

  @override
  Widget build(BuildContext context) {
    final b = IconRegistry.bundle;
    if (b == null) {
      return SizedBox(width: size, height: size);
    }
    final svg = micro
        ? (tokens.isLight ? b.microLight : b.microDark)
        : (tokens.isLight ? b.svgLight : b.svgDark);
    return SvgPicture.string(
      svg,
      width: size,
      height: size,
    );
  }
}
