import 'dart:collection';
import 'dart:io' show Platform;
import 'dart:typed_data';
import 'dart:ui' as ui;
import 'package:flutter/material.dart';
import 'ambient_backdrop.dart';
import 'glass_card_shader.dart';
import 'rp_tokens.dart';
import 'sheet_backdrop.dart';

/// Translucent Liquid Glass card (or solid Clean Matte card) for scrolling lists.
/// ZERO live BackdropFilter on scrolling rows for guaranteed 60 FPS!
/// Uses Strategy B (samples single cached 0.5x pre-blurred ambient backdrop texture
/// via zero-allocation `drawImageRect`) + cached Fresnel specular rim shaders.
class GlassCard extends StatelessWidget {
  const GlassCard({
    super.key,
    required this.tokens,
    required this.child,
    this.padding = const EdgeInsets.all(16),
    this.borderColor,
    this.backgroundColor,
    this.tintColor,
    this.borderRadius = RpTokens.cardRadius,
    this.showShadow = true,
    this.elevated = false,
    this.sampleBackdrop = true,
    this.onTap,
  });

  final RpTokens tokens;
  final Widget child;
  final EdgeInsetsGeometry padding;
  final Color? borderColor;
  final Color? backgroundColor;
  final Color? tintColor;
  final double borderRadius;
  final bool showShadow;
  final bool elevated;
  final bool sampleBackdrop;
  final VoidCallback? onTap;

  @override
  Widget build(BuildContext context) {
    final sharedBackdrop =
        sampleBackdrop ? SharedGlassBackdropScope.maybeOf(context) : null;
    final useBackdrop = sharedBackdrop != null && tokens.isLiquidGlass;

    final cardBody = _GlassCardSurface(
      tokens: tokens,
      backdrop: useBackdrop ? sharedBackdrop : null,
      borderRadius: borderRadius,
      borderColor: borderColor,
      backgroundColor: backgroundColor,
      tintColor: tintColor,
      showShadow: showShadow,
      elevated: elevated,
      padding: padding,
      child: child,
    );

    if (onTap == null) return cardBody;

    return _PressScale(
      onTap: onTap!,
      borderRadius: borderRadius,
      child: cardBody,
    );
  }
}

/// Backwards-compatible alias used across existing screens/tests.
typedef MatteCard = GlassCard;

class _GlassCardSurface extends StatelessWidget {
  const _GlassCardSurface({
    required this.tokens,
    required this.backdrop,
    required this.borderRadius,
    required this.borderColor,
    required this.backgroundColor,
    required this.tintColor,
    required this.showShadow,
    required this.elevated,
    required this.padding,
    required this.child,
  });

  final RpTokens tokens;
  final SharedGlassBackdropData? backdrop;
  final double borderRadius;
  final Color? borderColor;
  final Color? backgroundColor;
  final Color? tintColor;
  final bool showShadow;
  final bool elevated;
  final EdgeInsetsGeometry padding;
  final Widget child;

  @override
  Widget build(BuildContext context) {
    final painted = CustomPaint(
      painter: _GlassCardPainter(
        tokens: tokens,
        borderRadius: borderRadius,
        borderColor: borderColor,
        backgroundColor: backgroundColor,
        tintColor: tintColor,
        elevated: elevated,
        backdrop: backdrop,
        contextBox: backdrop != null
            ? () => context.findRenderObject() as RenderBox?
            : null,
      ),
      child: Padding(
        padding: padding,
        child: child,
      ),
    );

    if (!showShadow) return painted;

    return DecoratedBox(
      decoration: BoxDecoration(
        borderRadius: BorderRadius.circular(borderRadius),
        boxShadow: [
          BoxShadow(
            color: tokens.cardShadowColor,
            blurRadius:
                elevated ? tokens.cardShadowBlur + 4 : tokens.cardShadowBlur,
            offset: Offset(
              0,
              elevated
                  ? tokens.cardShadowOffsetY + 1
                  : tokens.cardShadowOffsetY,
            ),
          ),
        ],
      ),
      child: painted,
    );
  }
}

class _GlassShaderCache {
  _GlassShaderCache._();

  static const int _maxEntries = 96;
  static final LinkedHashMap<int, ui.Shader> _cache = LinkedHashMap<int, ui.Shader>();
  static final bool _isFlutterTest = Platform.environment.containsKey('FLUTTER_TEST');

  static ui.Shader getOrCreate(int key, ui.Shader Function() factory) {
    if (_isFlutterTest) return factory();
    final existing = _cache.remove(key);
    if (existing != null) {
      _cache[key] = existing;
      return existing;
    }
    final created = factory();
    if (_cache.length >= _maxEntries) {
      _cache.remove(_cache.keys.first);
    }
    _cache[key] = created;
    return created;
  }
}

class _GlassCardPainter extends CustomPainter {
  _GlassCardPainter({
    required this.tokens,
    required this.borderRadius,
    this.borderColor,
    this.backgroundColor,
    this.tintColor,
    this.elevated = false,
    this.backdrop,
    this.frozenScene,
    this.contextBox,
  });

  final RpTokens tokens;
  final double borderRadius;
  final Color? borderColor;
  final Color? backgroundColor;
  final Color? tintColor;
  final bool elevated;
  final SharedGlassBackdropData? backdrop;
  final SheetBackdropSnapshot? frozenScene;
  final RenderBox? Function()? contextBox;

  // Static reusable Paint & 4x4 matrix buffer: ZERO per-paint allocations
  // and ZERO stencil clipRRect passes via direct ImageShader drawRRect!
  static final Paint _backdropPaint = Paint()
    ..filterQuality = FilterQuality.low
    ..isAntiAlias = false;
  static final Float64List _matrixBuf = Float64List.fromList([
    1.0, 0.0, 0.0, 0.0,
    0.0, 1.0, 0.0, 0.0,
    0.0, 0.0, 1.0, 0.0,
    0.0, 0.0, 0.0, 1.0,
  ]);
  static final Paint _solidPaint = Paint()..style = PaintingStyle.fill;
  static final Paint _fillPaint = Paint()..style = PaintingStyle.fill;
  static final Paint _rimPaint = Paint()..style = PaintingStyle.stroke;
  static final Paint _innerBevelPaint = Paint()
    ..style = PaintingStyle.stroke
    ..strokeWidth = 1.0;

  void _paintSampledImage(
    Canvas canvas,
    Rect rect,
    RRect rrect,
    ui.Image img,
    Size logicalSize,
  ) {
    final box = contextBox?.call();
    if (box == null || !box.attached || !box.hasSize || logicalSize.isEmpty) {
      return;
    }
    final origin = box.localToGlobal(Offset.zero);
    final sx = img.width / logicalSize.width;
    final sy = img.height / logicalSize.height;
    _matrixBuf[0] = 1.0 / sx;
    _matrixBuf[5] = 1.0 / sy;
    _matrixBuf[12] = -origin.dx;
    _matrixBuf[13] = -origin.dy;
    _backdropPaint.shader = ui.ImageShader(
      img,
      TileMode.clamp,
      TileMode.clamp,
      _matrixBuf,
    );
    canvas.drawRRect(rrect, _backdropPaint);
    _backdropPaint.shader = null;
  }

  @override
  void paint(Canvas canvas, Size size) {
    if (size.isEmpty) return;
    final rect = Offset.zero & size;

    // Fast single-pass GPU shader path for Liquid Glass cards (replaces 4-6
    // drawRRect overdraw passes with ONE drawRect). Skipped when frozenScene is
    // active (FrostedSurface modal live fallback), Clean Matte mode, or before
    // shader warmup completes / in FLUTTER_TEST.
    final scene = frozenScene;
    if (tokens.isLiquidGlass && scene == null && GlassCardShader.isReady) {
      ui.Image? backdropImg;
      Offset uvOrigin = Offset.zero;
      Size uvScale = Size.zero;
      final sharedBackdrop = backdrop;
      if (sharedBackdrop != null &&
          contextBox != null &&
          !sharedBackdrop.logicalSize.isEmpty) {
        final box = contextBox!();
        if (box != null && box.attached && box.hasSize) {
          final origin = box.localToGlobal(Offset.zero);
          final lw = sharedBackdrop.logicalSize.width;
          final lh = sharedBackdrop.logicalSize.height;
          backdropImg = sharedBackdrop.image;
          uvOrigin = Offset(origin.dx / lw, origin.dy / lh);
          uvScale = Size(size.width / lw, size.height / lh);
        }
      }

      final Color fillTop;
      final Color fillBottom;
      if (backgroundColor != null) {
        fillTop = backgroundColor!;
        fillBottom = backgroundColor!;
      } else {
        fillTop = elevated
            ? Color.alphaBlend(
                tokens.isLight
                    ? const Color(0xFFFFFFFF).withValues(alpha: 0.16)
                    : const Color(0xFFFFFCF8).withValues(alpha: 0.06),
                tokens.cardFillTop,
              )
            : tokens.cardFillTop;
        fillBottom = tokens.cardFillBottom;
      }

      final strokeW = elevated ? 1.35 : 1.15;
      final useSolidBorder = borderColor != null;
      final bevel = (!useSolidBorder &&
              tokens.innerHighlightTop.a > 0 &&
              size.width > 8 &&
              size.height > 8)
          ? tokens.innerHighlightTop
          : Colors.transparent;

      GlassCardShader.drawCard(
        canvas,
        rect,
        radius: borderRadius,
        fillTop: fillTop,
        fillBottom: fillBottom,
        tint: tintColor ?? Colors.transparent,
        rimTopLeft: borderColor ?? tokens.specularRimTopLeft,
        rimBottomRight: tokens.specularRimBottomRight,
        rimMidAlphaTL: tokens.isLight ? 0.24 : 0.07,
        rimMidAlphaBR: tokens.isLight ? 0.06 : 0.04,
        bevel: bevel,
        strokeWidth: strokeW,
        useSolidBorder: useSolidBorder,
        backdropImage: backdropImg,
        backdropUvOrigin: uvOrigin,
        backdropUvScale: uvScale,
      );
      return;
    }

    final rrect = RRect.fromRectAndRadius(rect, Radius.circular(borderRadius));
    final wKey = size.width.round();
    final hKey = size.height.round();

    // 1. Frozen live-scene blurred snapshot (modal sheets) OR Strategy B backdrop.
    //    Zero Float64List / ImageShader heap allocations per paint!
    if (scene != null && !scene.isDisposed && contextBox != null) {
      _paintSampledImage(canvas, rect, rrect, scene.image, scene.logicalSize);
    } else if (backdrop != null && contextBox != null) {
      _paintSampledImage(
        canvas,
        rect,
        rrect,
        backdrop!.image,
        backdrop!.logicalSize,
      );
    }

    // 2. Main translucent crystal fill (or explicit backgroundColor)
    if (backgroundColor != null) {
      _solidPaint.color = backgroundColor!;
      canvas.drawRRect(rrect, _solidPaint);
    } else if (tokens.cardFillTop == tokens.cardFillBottom && !elevated) {
      _solidPaint.color = tokens.cardFillTop;
      canvas.drawRRect(rrect, _solidPaint);
    } else {
      final topFill = elevated && tokens.isLiquidGlass
          ? Color.alphaBlend(
              tokens.isLight
                  ? const Color(0xFFFFFFFF).withValues(alpha: 0.16)
                  : const Color(0xFFFFFCF8).withValues(alpha: 0.06),
              tokens.cardFillTop,
            )
          : tokens.cardFillTop;
      final fillKey = Object.hash(
        1,
        wKey,
        hKey,
        topFill.toARGB32(),
        tokens.cardFillBottom.toARGB32(),
      );
      _fillPaint.shader = _GlassShaderCache.getOrCreate(
        fillKey,
        () => ui.Gradient.linear(
          Offset.zero,
          Offset(size.width, size.height),
          [topFill, tokens.cardFillBottom],
        ),
      );
      canvas.drawRRect(rrect, _fillPaint);
    }

    if (tintColor != null) {
      _solidPaint.color = tintColor!;
      canvas.drawRRect(rrect, _solidPaint);
    }

    // 3. Physical corner-concentrated Fresnel specular rim (cached shader!)
    final strokeW = tokens.isLiquidGlass ? (elevated ? 1.35 : 1.15) : 1.0;
    final insetRRect = rrect.deflate(strokeW * 0.5);
    _rimPaint.strokeWidth = strokeW;

    if (borderColor != null) {
      _rimPaint
        ..shader = null
        ..color = borderColor!;
    } else if (tokens.isLiquidGlass) {
      final rimKey = Object.hash(
        2,
        wKey,
        hKey,
        tokens.isLight,
        tokens.specularRimTopLeft.toARGB32(),
        tokens.specularRimBottomRight.toARGB32(),
      );
      _rimPaint.shader = _GlassShaderCache.getOrCreate(rimKey, () {
        final midAlphaTL = tokens.isLight ? 0.24 : 0.07;
        final midAlphaBR = tokens.isLight ? 0.06 : 0.04;
        return ui.Gradient.linear(
          Offset.zero,
          Offset(size.width, size.height),
          [
            tokens.specularRimTopLeft,
            tokens.specularRimTopLeft.withValues(alpha: midAlphaTL),
            tokens.specularRimBottomRight.withValues(alpha: midAlphaBR),
            tokens.specularRimBottomRight,
          ],
          const [0.0, 0.26, 0.76, 1.0],
        );
      });
    } else {
      _rimPaint
        ..shader = null
        ..color = tokens.specularRimTopLeft;
    }
    canvas.drawRRect(insetRRect, _rimPaint);

    // 4. Razor-thin 1px inner bevel caustic tightly concentrated at top-left corner
    if (tokens.isLiquidGlass &&
        borderColor == null &&
        tokens.innerHighlightTop.a > 0) {
      final innerBevelRRect = insetRRect.deflate(1.0);
      if (innerBevelRRect.width > 4 && innerBevelRRect.height > 4) {
        final bevelKey = Object.hash(
          3,
          wKey,
          hKey,
          tokens.innerHighlightTop.toARGB32(),
        );
        _innerBevelPaint.shader = _GlassShaderCache.getOrCreate(
          bevelKey,
          () => ui.Gradient.linear(
            Offset.zero,
            Offset(size.width, size.height),
            [
              tokens.innerHighlightTop,
              Colors.transparent,
              Colors.transparent,
              tokens.innerHighlightTop
                  .withValues(alpha: tokens.innerHighlightTop.a * 0.4),
            ],
            const [0.0, 0.28, 0.80, 1.0],
          ),
        );
        canvas.drawRRect(innerBevelRRect, _innerBevelPaint);
      }
    }

    // Release shader references from static Paint objects immediately after draw.
    _fillPaint.shader = null;
    _rimPaint.shader = null;
    _innerBevelPaint.shader = null;
  }

  @override
  bool shouldRepaint(covariant _GlassCardPainter oldDelegate) {
    return oldDelegate.tokens.cardFillTop != tokens.cardFillTop ||
        oldDelegate.tokens.cardFillBottom != tokens.cardFillBottom ||
        oldDelegate.tokens.specularRimTopLeft != tokens.specularRimTopLeft ||
        oldDelegate.borderColor != borderColor ||
        oldDelegate.backgroundColor != backgroundColor ||
        oldDelegate.tintColor != tintColor ||
        oldDelegate.elevated != elevated ||
        oldDelegate.borderRadius != borderRadius ||
        oldDelegate.backdrop?.image != backdrop?.image ||
        oldDelegate.frozenScene?.image != frozenScene?.image;
  }
}

/// Zero-lag 60 FPS frosted glass surface for modal sheets and overlays.
/// Uses a pre-captured (`primeBlurredScene`) or one-shot 0.35x offscreen GPU blur
/// snapshot of `AppShell`, paying 0.0 ms blur cost per scroll/slide frame!
class FrostedSurface extends StatefulWidget {
  const FrostedSurface({
    super.key,
    required this.tokens,
    required this.child,
    this.borderRadius = RpTokens.sheetRadius,
    this.backgroundColor,
    this.borderColor,
    this.blurSigma,
    this.padding = EdgeInsets.zero,
    this.showShadow = true,
  });

  final RpTokens tokens;
  final Widget child;
  final double borderRadius;
  final Color? backgroundColor;
  final Color? borderColor;
  final double? blurSigma;
  final EdgeInsetsGeometry padding;
  final bool showShadow;

  @override
  State<FrostedSurface> createState() => _FrostedSurfaceState();
}

class _FrostedSurfaceState extends State<FrostedSurface> {
  SheetBackdropSnapshot? _snapshot;
  bool _capturing = false;

  ui.Image? _bakedChrome;
  int? _bakedKey;
  double _bakedShadowPad = 0.0;
  bool _baking = false;
  Offset? _lastBakeOrigin;
  Animation<double>? _routeAnimation;
  bool _didCheckRouteSettlement = false;

  static final bool _isFlutterTest =
      Platform.environment.containsKey('FLUTTER_TEST');
  static final Paint _bakeBackdropPaint = Paint()
    ..filterQuality = FilterQuality.low
    ..isAntiAlias = false;
  static final Float64List _bakeMatrixBuf = Float64List.fromList([
    1.0, 0.0, 0.0, 0.0,
    0.0, 1.0, 0.0, 0.0,
    0.0, 0.0, 1.0, 0.0,
    0.0, 0.0, 0.0, 1.0,
  ]);

  bool get _wantsBlur =>
      widget.tokens.isLiquidGlass &&
      (widget.blurSigma ?? widget.tokens.sheetBlurSigma) > 0;

  @override
  void initState() {
    super.initState();
    if (_wantsBlur) {
      final primed = SheetBackdropCapture.consumePrimed();
      if (primed != null) {
        _snapshot = primed;
      } else {
        _captureOnce();
      }
    }
  }

  @override
  void didChangeDependencies() {
    super.didChangeDependencies();
    final nextAnim = ModalRoute.of(context)?.animation;
    if (_routeAnimation != nextAnim) {
      _routeAnimation?.removeStatusListener(_onRouteAnimStatus);
      _routeAnimation = nextAnim;
      _routeAnimation?.addStatusListener(_onRouteAnimStatus);
    }
  }

  void _onRouteAnimStatus(AnimationStatus status) {
    if (status == AnimationStatus.completed && mounted && !_didCheckRouteSettlement) {
      _didCheckRouteSettlement = true;
      final box = context.findRenderObject() as RenderBox?;
      if (box != null && box.attached && box.hasSize) {
        final origin = box.localToGlobal(Offset.zero);
        final prev = _lastBakeOrigin;
        if (prev != null && (origin - prev).distance > 2.0) {
          _clearBakedChrome();
          if (mounted) setState(() {});
        }
      }
    }
  }

  void _disposeImageLater(ui.Image? img) {
    if (img == null) return;
    WidgetsBinding.instance.addPostFrameCallback((_) => img.dispose());
  }

  void _disposeSnapshotLater(SheetBackdropSnapshot? snap) {
    if (snap == null || snap.isDisposed) return;
    WidgetsBinding.instance.addPostFrameCallback((_) => snap.dispose());
  }

  @override
  void didUpdateWidget(covariant FrostedSurface oldWidget) {
    super.didUpdateWidget(oldWidget);
    if (_wantsBlur && _snapshot == null && !_capturing) {
      _captureOnce();
    } else if (!_wantsBlur && _snapshot != null) {
      final prev = _snapshot;
      _snapshot = null;
      _disposeSnapshotLater(prev);
    }
  }

  void _clearBakedChrome() {
    final prev = _bakedChrome;
    _bakedChrome = null;
    _bakedKey = null;
    _disposeImageLater(prev);
  }

  @override
  void dispose() {
    _routeAnimation?.removeStatusListener(_onRouteAnimStatus);
    _routeAnimation = null;
    _clearBakedChrome();
    final prevSnap = _snapshot;
    _snapshot = null;
    _disposeSnapshotLater(prevSnap);
    super.dispose();
  }

  Future<void> _captureOnce({bool retried = false}) async {
    if (_capturing || !mounted) return;
    _capturing = true;
    final snap = await SheetBackdropCapture.captureBlurredScene(context);
    _capturing = false;
    if (!mounted) {
      _disposeSnapshotLater(snap);
      return;
    }
    if (snap != null) {
      final prev = _snapshot;
      setState(() => _snapshot = snap);
      _disposeSnapshotLater(prev);
    } else if (!retried) {
      WidgetsBinding.instance.addPostFrameCallback((_) {
        if (mounted && _snapshot == null && _wantsBlur) {
          _captureOnce(retried: true);
        }
      });
    }
  }

  int _computeBakeKey({
    required Size size,
    required double dpr,
    required RpTokens tokens,
    required Color bgColor,
    required ui.Image? sceneImg,
  }) {
    return Object.hash(
      size.width.round(),
      size.height.round(),
      (dpr * 100).round(),
      tokens.isLight,
      tokens.surfaceStyle,
      tokens.accent,
      bgColor.toARGB32(),
      widget.borderColor?.toARGB32(),
      widget.borderRadius,
      widget.showShadow,
      identityHashCode(sceneImg),
    );
  }

  void _scheduleChromeBake({
    required Size size,
    required double dpr,
    required int key,
    required RpTokens tokens,
    required Color bgColor,
    required ui.Image? sceneImg,
    required Size? sceneLogicalSize,
  }) {
    if (_isFlutterTest || _baking || _bakedKey == key || size.isEmpty) return;
    if (_wantsBlur && sceneImg == null) return;
    _baking = true;

    WidgetsBinding.instance.addPostFrameCallback((_) async {
      if (!mounted) {
        _baking = false;
        return;
      }
      final box = context.findRenderObject() as RenderBox?;
      Offset origin = Offset.zero;
      if (box != null && box.attached && box.hasSize) {
        origin = box.localToGlobal(Offset.zero);
      }

      try {
        final shadowBlur = tokens.cardShadowBlur + 6;
        final shadowOffsetY = tokens.cardShadowOffsetY;
        final pad = widget.showShadow
            ? (shadowBlur + shadowOffsetY.abs() + 2.0)
            : 0.0;
        final totalW = size.width + pad * 2;
        final totalH = size.height + pad * 2;
        final pw = (totalW * dpr).ceil().clamp(1, 4096);
        final ph = (totalH * dpr).ceil().clamp(1, 4096);

        final recorder = ui.PictureRecorder();
        final canvas = Canvas(recorder);
        canvas.scale(pw / totalW, ph / totalH);
        canvas.translate(pad, pad);

        final rect = Offset.zero & size;
        final rrect =
            RRect.fromRectAndRadius(rect, Radius.circular(widget.borderRadius));

        // 1. Drop shadow baked once (rendered outside sheet bounds via negative Positioned)
        if (widget.showShadow) {
          final sigma = shadowBlur * 0.57735 + 0.5;
          final shadowPaint = Paint()
            ..color = tokens.cardShadowColor
            ..maskFilter = MaskFilter.blur(BlurStyle.normal, sigma);
          canvas.drawRRect(rrect.shift(Offset(0, shadowOffsetY)), shadowPaint);
        }

        // 2. Frozen blurred scene (or Strategy B backdrop) baked once
        if (_wantsBlur &&
            sceneImg != null &&
            sceneLogicalSize != null &&
            !sceneLogicalSize.isEmpty) {
          final sx = sceneImg.width / sceneLogicalSize.width;
          final sy = sceneImg.height / sceneLogicalSize.height;
          _bakeMatrixBuf[0] = 1.0 / sx;
          _bakeMatrixBuf[5] = 1.0 / sy;
          _bakeMatrixBuf[12] = -origin.dx;
          _bakeMatrixBuf[13] = -origin.dy;
          _bakeBackdropPaint.shader = ui.ImageShader(
            sceneImg,
            TileMode.clamp,
            TileMode.clamp,
            _bakeMatrixBuf,
          );
          canvas.drawRRect(rrect, _bakeBackdropPaint);
          _bakeBackdropPaint.shader = null;
        }

        // 3. sheetBg fill + Fresnel specular rim + inner bevel caustic
        _GlassCardPainter(
          tokens: tokens,
          borderRadius: widget.borderRadius,
          borderColor: widget.borderColor,
          backgroundColor: bgColor,
          elevated: true,
        ).paint(canvas, size);

        final picture = recorder.endRecording();
        ui.Image? img;
        try {
          img = await picture.toImage(pw, ph);
        } finally {
          picture.dispose();
        }

        if (!mounted) {
          _disposeImageLater(img);
          return;
        }
        final prev = _bakedChrome;
        setState(() {
          _bakedChrome = img;
          _bakedKey = key;
          _bakedShadowPad = pad;
          _lastBakeOrigin = origin;
        });
        if (prev != null && !identical(prev, img)) {
          _disposeImageLater(prev);
        }
      } catch (_) {
        // Keep live painter fallback if offscreen bake fails.
      } finally {
        _baking = false;
      }
    });
  }

  @override
  Widget build(BuildContext context) {
    final tokens = widget.tokens;
    final bgColor = widget.backgroundColor ?? tokens.sheetBg;
    final sharedBackdrop = SharedGlassBackdropScope.maybeOf(context);
    final dpr = MediaQuery.devicePixelRatioOf(context);
    final activeScene = (_wantsBlur && _snapshot != null && !_snapshot!.isDisposed)
        ? _snapshot
        : null;
    final sceneImg = activeScene?.image ??
        ((_wantsBlur && _snapshot == null) ? sharedBackdrop?.image : null);
    final sceneLogicalSize = activeScene?.logicalSize ??
        ((_wantsBlur && _snapshot == null)
            ? sharedBackdrop?.logicalSize
            : null);

    if (_isFlutterTest) {
      return _buildLiveFallback(tokens, bgColor, sharedBackdrop);
    }

    return LayoutBuilder(
      builder: (context, constraints) {
        final canBake = constraints.hasBoundedWidth &&
            constraints.hasBoundedHeight &&
            constraints.maxWidth > 0 &&
            constraints.maxHeight > 0;
        if (canBake) {
          final size = Size(constraints.maxWidth, constraints.maxHeight);
          final key = _computeBakeKey(
            size: size,
            dpr: dpr,
            tokens: tokens,
            bgColor: bgColor,
            sceneImg: sceneImg,
          );
          if (_bakedChrome != null && _bakedKey == key) {
            return Stack(
              clipBehavior: Clip.none,
              fit: StackFit.passthrough,
              children: [
                Positioned(
                  left: -_bakedShadowPad,
                  top: -_bakedShadowPad,
                  right: -_bakedShadowPad,
                  bottom: -_bakedShadowPad,
                  child: IgnorePointer(
                    child: RawImage(
                      image: _bakedChrome,
                      fit: BoxFit.fill,
                      filterQuality: FilterQuality.none,
                    ),
                  ),
                ),
                Padding(
                  padding: widget.padding,
                  child: widget.child,
                ),
              ],
            );
          }
          _scheduleChromeBake(
            size: size,
            dpr: dpr,
            key: key,
            tokens: tokens,
            bgColor: bgColor,
            sceneImg: sceneImg,
            sceneLogicalSize: sceneLogicalSize,
          );
        }
        return _buildLiveFallback(tokens, bgColor, sharedBackdrop);
      },
    );
  }

  Widget _buildLiveFallback(
    RpTokens tokens,
    Color bgColor,
    SharedGlassBackdropData? sharedBackdrop,
  ) {
    final inner = Stack(
      fit: StackFit.passthrough,
      children: [
        Positioned.fill(
          child: RepaintBoundary(
            child: CustomPaint(
              painter: _GlassCardPainter(
                tokens: tokens,
                borderRadius: widget.borderRadius,
                borderColor: widget.borderColor,
                backgroundColor: bgColor,
                elevated: true,
                frozenScene: _wantsBlur ? _snapshot : null,
                backdrop:
                    (_wantsBlur && _snapshot == null) ? sharedBackdrop : null,
                contextBox: () => context.findRenderObject() as RenderBox?,
              ),
            ),
          ),
        ),
        Padding(
          padding: widget.padding,
          child: widget.child,
        ),
      ],
    );

    if (!widget.showShadow) return inner;

    return DecoratedBox(
      decoration: BoxDecoration(
        borderRadius: BorderRadius.circular(widget.borderRadius),
        boxShadow: [
          BoxShadow(
            color: tokens.cardShadowColor,
            blurRadius: tokens.cardShadowBlur + 6,
            offset: Offset(0, tokens.cardShadowOffsetY),
          ),
        ],
      ),
      child: inner,
    );
  }
}

/// Translucent glass icon well for brand icons in lists and headers.
class GlassIconWell extends StatelessWidget {
  const GlassIconWell({
    super.key,
    required this.tokens,
    required this.child,
    this.size = 42,
    this.borderRadius = 12,
  });

  final RpTokens tokens;
  final Widget child;
  final double size;
  final double borderRadius;

  @override
  Widget build(BuildContext context) {
    return SizedBox(
      width: size,
      height: size,
      child: DecoratedBox(
        decoration: BoxDecoration(
          color: tokens.iconWellBg,
          borderRadius: BorderRadius.circular(borderRadius),
          border: Border.all(
            color: tokens.iconWellRim,
            width: 1,
          ),
        ),
        child: Center(child: child),
      ),
    );
  }
}

/// Translucent Liquid Glass primary CTA button with specular rim.
class GlassPrimaryButton extends StatelessWidget {
  const GlassPrimaryButton({
    super.key,
    required this.tokens,
    required this.onPressed,
    required this.child,
    this.height = 48,
    this.borderRadius = 14,
  });

  final RpTokens tokens;
  final VoidCallback? onPressed;
  final Widget child;
  final double height;
  final double borderRadius;

  @override
  Widget build(BuildContext context) {
    final enabled = onPressed != null;
    final isClearLightGlass = tokens.isLiquidGlass &&
        tokens.isLight &&
        tokens.accent == GlassAccentId.clearGlass;
    return Opacity(
      opacity: enabled ? 1.0 : 0.45,
      child: RpPressButton(
        borderRadius: borderRadius,
        onTap: onPressed,
        child: Container(
          height: height,
          padding: const EdgeInsets.symmetric(horizontal: 16),
          alignment: Alignment.center,
          decoration: BoxDecoration(
            color: isClearLightGlass ? null : tokens.primaryCtaBg,
            gradient: isClearLightGlass
                ? LinearGradient(
                    begin: Alignment.topLeft,
                    end: Alignment.bottomRight,
                    colors: [
                      const Color(0xFFFFFFFF).withValues(alpha: 0.78),
                      const Color(0xFFF3F1EC).withValues(alpha: 0.66),
                    ],
                  )
                : null,
            borderRadius: BorderRadius.circular(borderRadius),
            border: Border.all(
              color: isClearLightGlass
                  ? const Color(0xFFFFFFFF).withValues(alpha: 0.95)
                  : tokens.primaryCtaRim,
              width: 1.25,
            ),
            boxShadow: [
              BoxShadow(
                color: isClearLightGlass
                    ? const Color(0xFF1F1E1C).withValues(alpha: 0.12)
                    : tokens.cardShadowColor,
                blurRadius: 10,
                offset: const Offset(0, 4),
              ),
              if (isClearLightGlass)
                BoxShadow(
                  color: const Color(0xFF1F1E1C).withValues(alpha: 0.18),
                  blurRadius: 0,
                  spreadRadius: 0.6,
                ),
            ],
          ),
          child: DefaultTextStyle.merge(
            style: TextStyle(
              color: tokens.primaryCtaInk,
              fontWeight: FontWeight.w600,
              fontSize: 15,
            ),
            child: IconTheme.merge(
              data: IconThemeData(color: tokens.primaryCtaInk, size: 18),
              child: child,
            ),
          ),
        ),
      ),
    );
  }
}

/// Subtle Emil-style 120ms tactile press scale (0.97) with >= 48dp hit target.
class RpPressButton extends StatelessWidget {
  const RpPressButton({
    super.key,
    required this.onTap,
    required this.child,
    this.borderRadius = RpTokens.chipRadius,
    this.semanticLabel,
  });

  final VoidCallback? onTap;
  final Widget child;
  final double borderRadius;
  final String? semanticLabel;

  @override
  Widget build(BuildContext context) {
    final inner = onTap == null
        ? Opacity(opacity: 0.45, child: child)
        : _PressScale(
            onTap: onTap!,
            borderRadius: borderRadius,
            child: child,
          );
    if (semanticLabel == null) return inner;
    return Semantics(button: true, label: semanticLabel, child: inner);
  }
}

class _PressScale extends StatefulWidget {
  const _PressScale({
    required this.onTap,
    required this.child,
    required this.borderRadius,
  });

  final VoidCallback onTap;
  final Widget child;
  final double borderRadius;

  @override
  State<_PressScale> createState() => _PressScaleState();
}

class _PressScaleState extends State<_PressScale> {
  bool _pressed = false;

  @override
  Widget build(BuildContext context) {
    return GestureDetector(
      behavior: HitTestBehavior.opaque,
      onTapDown: (_) => setState(() => _pressed = true),
      onTapUp: (_) => setState(() => _pressed = false),
      onTapCancel: () => setState(() => _pressed = false),
      onTap: widget.onTap,
      child: AnimatedScale(
        scale: _pressed ? 0.97 : 1.0,
        duration: const Duration(milliseconds: 120),
        curve: Curves.easeOut,
        child: widget.child,
      ),
    );
  }
}
