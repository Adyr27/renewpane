import 'dart:io';
import 'dart:math' as math;
import 'package:flutter/material.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:renewpane/theme/rp_palette.dart';
import 'package:renewpane/theme/rp_tokens.dart';

double _linearize(double c) =>
    c <= 0.03928 ? c / 12.92 : math.pow((c + 0.055) / 1.055, 2.4).toDouble();

double _luminance(Color color) {
  final r = _linearize(color.r);
  final g = _linearize(color.g);
  final b = _linearize(color.b);
  return 0.2126 * r + 0.7152 * g + 0.0722 * b;
}

double _contrast(Color a, Color b) {
  final la = _luminance(a);
  final lb = _luminance(b);
  final hi = math.max(la, lb);
  final lo = math.min(la, lb);
  return (hi + 0.05) / (lo + 0.05);
}

void main() {
  test('zero 3A4FD1 and zero middots anywhere in mobile/lib', () {
    final libDir = Directory('lib');
    expect(libDir.existsSync(), isTrue);
    final dartFiles = libDir
        .listSync(recursive: true)
        .whereType<File>()
        .where((f) => f.path.endsWith('.dart'));

    for (final file in dartFiles) {
      final content = file.readAsStringSync();
      expect(
        content.toUpperCase().contains('3A4FD1'),
        isFalse,
        reason: 'Forbidden Cobalt/Indigo hex 3A4FD1 found in ${file.path}',
      );
      expect(
        content.contains('·'),
        isFalse,
        reason: 'Forbidden middot character found in ${file.path}',
      );
    }
  });

  test('Dark and Light Liquid Glass use real translucent pills (never solid white accent fill) with >= 12:1 contrast', () {
    for (final accent in GlassAccentId.values) {
      final dark = RpTokens.resolveAppearance(
        RpThemeMode.dark,
        SurfaceStyle.liquidGlass,
        accent,
      );
      expect(dark.accentFill.a, lessThan(0.5),
          reason: 'Dark ${accent.label} pill must be translucent glass');
      expect(dark.accentFill, isNot(equals(RpPalette.paper50)));
      final darkPillComposite = Color.alphaBlend(dark.accentFill, dark.navBg);
      final darkCompositeOverScaffold =
          Color.alphaBlend(darkPillComposite, dark.scaffold);
      final darkRatio = _contrast(darkCompositeOverScaffold, dark.accentText);
      expect(darkRatio, greaterThanOrEqualTo(12.0),
          reason: 'Dark ${accent.label} pill contrast was $darkRatio');

      final light = RpTokens.resolveAppearance(
        RpThemeMode.light,
        SurfaceStyle.liquidGlass,
        accent,
      );
      expect(light.accentFill.a, lessThan(0.9),
          reason: 'Light ${accent.label} pill must be translucent glass');
      final lightPillComposite =
          Color.alphaBlend(light.accentFill, light.navBg);
      final lightCompositeOverScaffold =
          Color.alphaBlend(lightPillComposite, light.scaffold);
      final lightRatio =
          _contrast(lightCompositeOverScaffold, light.accentText);
      expect(lightRatio, greaterThanOrEqualTo(12.0),
          reason: 'Light ${accent.label} pill contrast was $lightRatio');

      // Crystal-clear Liquid Glass navBar alpha + inactive mutedInk contrast >= 4.5:1
      expect(dark.navBg.a, lessThanOrEqualTo(0.25),
          reason: 'Dark Liquid Glass navBg must stay crystal-clear');
      expect(light.navBg.a, lessThanOrEqualTo(0.42),
          reason: 'Light Liquid Glass navBg must stay crystal-clear');
      expect(dark.cardFillTop.a, lessThan(0.6),
          reason: 'Dark Liquid Glass cardFillTop must be translucent');
      expect(light.cardFillTop.a, lessThan(0.75),
          reason: 'Light Liquid Glass cardFillTop must be translucent');

      final darkNavOverScaffold = Color.alphaBlend(dark.navBg, dark.scaffold);
      expect(_contrast(darkNavOverScaffold, dark.mutedInk),
          greaterThanOrEqualTo(4.5),
          reason: 'Dark nav mutedInk contrast must be >= 4.5:1');
      final lightNavOverScaffold =
          Color.alphaBlend(light.navBg, light.scaffold);
      expect(_contrast(lightNavOverScaffold, light.mutedInk),
          greaterThanOrEqualTo(4.5),
          reason: 'Light nav mutedInk contrast must be >= 4.5:1');
    }
  });

  test('Clean Matte disables live blur while Liquid Glass enables it', () {
    final darkGlass = RpTokens.resolveAppearance(
      RpThemeMode.dark,
      SurfaceStyle.liquidGlass,
      GlassAccentId.clearGlass,
    );
    final darkMatte = RpTokens.resolveAppearance(
      RpThemeMode.dark,
      SurfaceStyle.cleanMatte,
      GlassAccentId.clearGlass,
    );
    expect(darkGlass.blurSigma, greaterThan(0));
    expect(darkMatte.blurSigma, equals(0));
    expect(darkMatte.sheetBlurSigma, equals(0));
  });

  test('all Mode x Surface x Glass Accent combinations resolve without error', () {
    for (final mode in RpThemeMode.values) {
      for (final surface in SurfaceStyle.values) {
        for (final accent in GlassAccentId.values) {
          final t = RpTokens.resolveAppearance(mode, surface, accent);
          expect(t.toThemeData().scaffoldBackgroundColor, t.scaffold);
        }
      }
    }
  });
}
