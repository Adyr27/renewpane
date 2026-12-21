import 'dart:ui' as ui;
import 'package:flutter/material.dart';
import 'rp_tokens.dart';

/// Toggle for Strategy A vs Strategy B scrolling glass benchmark.
/// Strategy A (default): zero-blur scrolling cards + directional specular rim.
/// Strategy B: single pre-blurred 0.5x ambient backdrop ui.Image sampled by cards.
enum GlassRenderStrategy {
  strategyA,
  strategyB,
}

const String _kStrategyEnv =
    String.fromEnvironment('GLASS_STRATEGY', defaultValue: 'A');

/// Active strategy controlled at compile-time (GLASS_STRATEGY=A|B) or runtime.
GlassRenderStrategy kActiveGlassStrategy = _kStrategyEnv.toUpperCase() == 'B'
    ? GlassRenderStrategy.strategyB
    : GlassRenderStrategy.strategyA;

class SharedGlassBackdropData {
  const SharedGlassBackdropData({
    required this.image,
    required this.logicalSize,
  });

  final ui.Image image;
  final Size logicalSize;
}

class SharedGlassBackdropScope extends InheritedWidget {
  const SharedGlassBackdropScope({
    super.key,
    required this.data,
    required super.child,
  });

  final SharedGlassBackdropData? data;

  static SharedGlassBackdropData? maybeOf(BuildContext context) {
    return context
        .dependOnInheritedWidgetOfExactType<SharedGlassBackdropScope>()
        ?.data;
  }

  @override
  bool updateShouldNotify(SharedGlassBackdropScope oldWidget) =>
      oldWidget.data?.image != data?.image ||
      oldWidget.data?.logicalSize != data?.logicalSize;
}

/// Subtle warm-neutral 2-orb ambient backdrop for Liquid Glass (zero neon).
/// Paints solid scaffold color when Clean Matte is active.
class AmbientBackdrop extends StatefulWidget {
  const AmbientBackdrop({
    super.key,
    required this.tokens,
    required this.child,
    this.strategy,
  });

  final RpTokens tokens;
  final Widget child;
  final GlassRenderStrategy? strategy;

  @override
  State<AmbientBackdrop> createState() => _AmbientBackdropState();
}

class _AmbientBackdropState extends State<AmbientBackdrop> {
  ui.Image? _blurredImage;
  Size _cachedSize = Size.zero;
  bool? _cachedIsLight;
  GlassAccentId? _cachedAccent;
  bool _building = false;

  GlassRenderStrategy get _strategy => widget.strategy ?? kActiveGlassStrategy;

  @override
  void dispose() {
    _blurredImage?.dispose();
    super.dispose();
  }

  void _ensureBlurredImage(Size size) {
    if (!widget.tokens.isLiquidGlass || _strategy != GlassRenderStrategy.strategyB) {
      return;
    }
    if (size.isEmpty) return;
    if (_blurredImage != null &&
        _cachedSize == size &&
        _cachedIsLight == widget.tokens.isLight &&
        _cachedAccent == widget.tokens.accent) {
      return;
    }
    if (_building) return;
    _building = true;

    final tokens = widget.tokens;
    final w = (size.width * 0.5).clamp(160.0, 720.0).round();
    final h = (size.height * 0.5).clamp(240.0, 1280.0).round();

    final recorder = ui.PictureRecorder();
    final canvas = Canvas(recorder);
    canvas.scale(w / size.width, h / size.height);
    _AmbientBackdropPainter(tokens: tokens).paint(canvas, size);
    final picture = recorder.endRecording();

    // Paint blurred copy once at 0.5x resolution (zero per-frame blur!)
    final blurRecorder = ui.PictureRecorder();
    final blurCanvas = Canvas(blurRecorder);
    final blurPaint = Paint()
      ..imageFilter = ui.ImageFilter.blur(sigmaX: 11, sigmaY: 11);
    blurCanvas.saveLayer(Rect.fromLTWH(0, 0, w.toDouble(), h.toDouble()), blurPaint);
    blurCanvas.drawPicture(picture);
    blurCanvas.restore();
    final blurPic = blurRecorder.endRecording();

    blurPic.toImage(w, h).then((img) {
      picture.dispose();
      blurPic.dispose();
      if (!mounted) {
        img.dispose();
        return;
      }
      final prev = _blurredImage;
      setState(() {
        _blurredImage = img;
        _cachedSize = size;
        _cachedIsLight = tokens.isLight;
        _cachedAccent = tokens.accent;
        _building = false;
      });
      prev?.dispose();
    }).catchError((_) {
      picture.dispose();
      blurPic.dispose();
      _building = false;
    });
  }

  @override
  Widget build(BuildContext context) {
    final tokens = widget.tokens;
    if (!tokens.isLiquidGlass) {
      return ColoredBox(color: tokens.scaffold, child: widget.child);
    }

    return LayoutBuilder(
      builder: (context, constraints) {
        final size = Size(
          constraints.maxWidth.isFinite ? constraints.maxWidth : 412,
          constraints.maxHeight.isFinite ? constraints.maxHeight : 915,
        );
        if (_strategy == GlassRenderStrategy.strategyB) {
          WidgetsBinding.instance.addPostFrameCallback((_) {
            if (mounted) _ensureBlurredImage(size);
          });
        }
        final sharedData = (_strategy == GlassRenderStrategy.strategyB &&
                _blurredImage != null)
            ? SharedGlassBackdropData(
                image: _blurredImage!,
                logicalSize: size,
              )
            : null;
        return SharedGlassBackdropScope(
          data: sharedData,
          child: Stack(
            fit: StackFit.expand,
            children: [
              RepaintBoundary(
                child: CustomPaint(
                  painter: _AmbientBackdropPainter(tokens: tokens),
                ),
              ),
              widget.child,
            ],
          ),
        );
      },
    );
  }
}

class _AmbientBackdropPainter extends CustomPainter {
  const _AmbientBackdropPainter({required this.tokens});

  final RpTokens tokens;

  @override
  void paint(Canvas canvas, Size size) {
    final rect = Offset.zero & size;
    canvas.drawRect(rect, Paint()..color = tokens.scaffold);

    if (!tokens.isLiquidGlass) return;

    // Orb A — subtle warm stone/graphite top-left depth
    final orbACenter = Offset(size.width * 0.16, size.height * 0.14);
    final orbARadius = size.longestSide * 0.56;
    canvas.drawCircle(
      orbACenter,
      orbARadius,
      Paint()
        ..shader = ui.Gradient.radial(
          orbACenter,
          orbARadius,
          [tokens.ambientOrbA, tokens.ambientOrbA.withValues(alpha: 0)],
        ),
    );

    // Orb B — soft counterbalance bottom-right
    final orbBCenter = Offset(size.width * 0.88, size.height * 0.78);
    final orbBRadius = size.longestSide * 0.52;
    canvas.drawCircle(
      orbBCenter,
      orbBRadius,
      Paint()
        ..shader = ui.Gradient.radial(
          orbBCenter,
          orbBRadius,
          [tokens.ambientOrbB, tokens.ambientOrbB.withValues(alpha: 0)],
        ),
    );

    // Extra whisper of subtle glass hue only when user picks a tinted accent
    final accentColor = tokens.accent.color;
    if (accentColor != null) {
      final tintCenter = Offset(size.width * 0.78, size.height * 0.10);
      final tintRadius = size.longestSide * 0.42;
      final tintAlpha = tokens.isLight ? 0.14 : 0.10;
      canvas.drawCircle(
        tintCenter,
        tintRadius,
        Paint()
          ..shader = ui.Gradient.radial(
            tintCenter,
            tintRadius,
            [
              accentColor.withValues(alpha: tintAlpha),
              accentColor.withValues(alpha: 0),
            ],
          ),
      );
    }
  }

  @override
  bool shouldRepaint(covariant _AmbientBackdropPainter oldDelegate) {
    return oldDelegate.tokens.scaffold != tokens.scaffold ||
        oldDelegate.tokens.ambientOrbA != tokens.ambientOrbA ||
        oldDelegate.tokens.ambientOrbB != tokens.ambientOrbB ||
        oldDelegate.tokens.accent != tokens.accent ||
        oldDelegate.tokens.isLiquidGlass != tokens.isLiquidGlass;
  }
}
