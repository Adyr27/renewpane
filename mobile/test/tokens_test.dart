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

  test('dark Liquid Glass active pill uses solid Paper with Graphite ink >= 12:1', () {
    final tokens = RpTokens.resolve(
      GlassPresetId.liquidGlass,
      GlassAccentId.liquidGlass,
    );
    expect(tokens.accentFill, RpPalette.paper50);
    expect(tokens.accentText, RpPalette.graphite900);
    final ratio = _contrast(tokens.accentFill, tokens.accentText);
    expect(ratio, greaterThanOrEqualTo(12.0));
  });

  test('all 4 presets x 5 accents resolve without error', () {
    for (final preset in GlassPresetId.values) {
      for (final accent in GlassAccentId.values) {
        final t = RpTokens.resolve(preset, accent);
        expect(t.toThemeData().scaffoldBackgroundColor, t.scaffold);
      }
    }
  });
}
