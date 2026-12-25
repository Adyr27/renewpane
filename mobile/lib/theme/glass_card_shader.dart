import 'dart:async';
import 'dart:io' show Platform;
import 'dart:typed_data';
import 'dart:ui' as ui;
import 'package:flutter/material.dart';

/// Manages the single-pass `shaders/glass_card.frag` GPU fragment shader used by
/// `_GlassCardPainter` to replace 4-6 overdraw `drawRRect` passes per `GlassCard`
/// with one `canvas.drawRect` shader draw.
///
/// Reuses one `ui.FragmentShader` instance and one `Paint` with zero per-card
/// heap allocations: Flutter's `ReusableFragmentShader::shader` copies uniform
/// bytes and sampler handles into the DisplayList on each `drawRect`.
class GlassCardShader {
  GlassCardShader._();

  static const String assetPath = 'shaders/glass_card.frag';
  static final bool _isFlutterTest = Platform.environment.containsKey(
    'FLUTTER_TEST',
  );

  static ui.FragmentProgram? _program;
  static ui.FragmentShader? _shader;
  static ui.Image? _dummyImage;
  static Future<void>? _loading;
  static bool _failed = false;

  static final Paint _paint = Paint()..style = PaintingStyle.fill;

  static bool get isLoaded => _program != null;
  static bool get isReady =>
      !_isFlutterTest && _shader != null && _dummyImage != null;

  static Future<void> warmUp() {
    if (_isFlutterTest || isReady || _failed) return Future.value();
    if (_loading != null) return _loading!;
    _loading = _loadInternal();
    return _loading!;
  }

  static Future<void> _loadInternal() async {
    try {
      final results = await Future.wait<Object>([
        ui.FragmentProgram.fromAsset(assetPath),
        _createDummyImage(),
      ]);
      final program = results[0] as ui.FragmentProgram;
      final dummy = results[1] as ui.Image;
      _program = program;
      _shader = program.fragmentShader();
      _dummyImage = dummy;
    } catch (_) {
      _failed = true;
    } finally {
      _loading = null;
    }
  }

  static Future<ui.Image> _createDummyImage() {
    final completer = Completer<ui.Image>();
    final pixels = Uint8List(4); // 1x1 transparent RGBA8888
    ui.decodeImageFromPixels(
      pixels,
      1,
      1,
      ui.PixelFormat.rgba8888,
      completer.complete,
    );
    return completer.future;
  }

  static void _setPremulColor(ui.FragmentShader s, int start, Color c) {
    final a = c.a;
    s.setFloat(start, c.r * a);
    s.setFloat(start + 1, c.g * a);
    s.setFloat(start + 2, c.b * a);
    s.setFloat(start + 3, a);
  }

  /// Draws a complete Liquid Glass card in ONE GPU fragment pass.
  /// Caller must ensure [isReady] is true.
  static void drawCard(
    Canvas canvas,
    Rect rect, {
    required double radius,
    required Color fillTop,
    required Color fillBottom,
    required Color tint,
    required Color rimTopLeft,
    required Color rimBottomRight,
    required double rimMidAlphaTL,
    required double rimMidAlphaBR,
    required Color bevel,
    required double strokeWidth,
    required bool useSolidBorder,
    ui.Image? backdropImage,
    Offset backdropUvOrigin = Offset.zero,
    Size backdropUvScale = Size.zero,
  }) {
    final s = _shader;
    final dummy = _dummyImage;
    if (s == null || dummy == null) return;

    final hasBackdrop = backdropImage != null;

    // 0..1: u_rect_origin
    s.setFloat(0, rect.left);
    s.setFloat(1, rect.top);
    // 2..3: u_rect_size
    s.setFloat(2, rect.width);
    s.setFloat(3, rect.height);
    // 4: u_radius
    s.setFloat(4, radius);
    // 5..6: u_backdrop_uv_origin
    s.setFloat(5, backdropUvOrigin.dx);
    s.setFloat(6, backdropUvOrigin.dy);
    // 7..8: u_backdrop_uv_scale
    s.setFloat(7, backdropUvScale.width);
    s.setFloat(8, backdropUvScale.height);
    // 9: u_has_backdrop
    s.setFloat(9, hasBackdrop ? 1.0 : 0.0);
    // 10..13: u_fill_top (premultiplied)
    _setPremulColor(s, 10, fillTop);
    // 14..17: u_fill_bottom (premultiplied)
    _setPremulColor(s, 14, fillBottom);
    // 18..21: u_tint (premultiplied)
    _setPremulColor(s, 18, tint);
    // 22..25: u_rim_tl (premultiplied)
    _setPremulColor(s, 22, rimTopLeft);
    // 26..29: u_rim_br (premultiplied)
    _setPremulColor(s, 26, rimBottomRight);
    // 30..31: u_rim_mid_ratio (scales premul rim color to mid-stop alpha)
    final tlA = rimTopLeft.a;
    final brA = rimBottomRight.a;
    s.setFloat(30, tlA > 0.0001 ? (rimMidAlphaTL / tlA) : 0.0);
    s.setFloat(31, brA > 0.0001 ? (rimMidAlphaBR / brA) : 0.0);
    // 32..35: u_bevel (premultiplied)
    _setPremulColor(s, 32, bevel);
    // 36: u_stroke_w
    s.setFloat(36, strokeWidth);
    // 37: u_use_solid_border
    s.setFloat(37, useSolidBorder ? 1.0 : 0.0);

    // sampler 0: u_backdrop (always bound)
    if (hasBackdrop) {
      s.setImageSampler(0, backdropImage, filterQuality: FilterQuality.low);
    } else {
      s.setImageSampler(0, dummy, filterQuality: FilterQuality.none);
    }

    _paint.shader = s;
    canvas.drawRect(rect, _paint);
    _paint.shader = null;
  }
}
