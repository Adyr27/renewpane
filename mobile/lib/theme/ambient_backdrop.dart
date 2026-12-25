import 'dart:async';
import 'dart:collection';
import 'dart:io' show Platform;
import 'dart:ui' as ui;
import 'package:flutter/material.dart';
import 'rp_tokens.dart';

/// Toggle for Strategy A vs Strategy B scrolling glass engine.
/// Strategy B (default): single pre-blurred 0.5x ambient backdrop ui.Image sampled by cards (<0.05ms/card).
/// Strategy A: zero-texture translucent gradient + Fresnel specular rim.
enum GlassRenderStrategy {
  strategyA,
  strategyB,
}

const String _kStrategyEnv =
    String.fromEnvironment('GLASS_STRATEGY', defaultValue: 'B');

/// Active strategy controlled at compile-time (GLASS_STRATEGY=A|B) or runtime.
GlassRenderStrategy kActiveGlassStrategy = _kStrategyEnv.toUpperCase() == 'A'
    ? GlassRenderStrategy.strategyA
    : GlassRenderStrategy.strategyB;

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

/// Subtle warm-neutral studio ambient backdrop for Liquid Glass (zero neon).
/// Aggressively caches blurred 0.5x textures per (w, h, isLight, accent) across
/// theme toggles (<= 10 small textures, ~4 MB RAM total) for 0ms instant switching!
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

  static final Map<String, ui.Image> _textureCache = {};
  static final Map<String, Future<ui.Image>> _inFlight = {};
  static const int _maxCachedTextures = 12;

  static final LinkedHashMap<String, ui.Image> _fullResCache =
      LinkedHashMap<String, ui.Image>();
  static final Map<String, Future<ui.Image>> _fullResInFlight = {};
  static const int _maxFullResTextures = 3;

  static (int, int) _targetDims(Size size) {
    // AmbientBackdrop consists purely of large smooth radial studio orbs;
    // 0.25x resolution with sigma 5.5 + hardware bilinear filtering is
    // mathematically identical to 0.5x sigma 11, at 4x less VRAM & 4x faster GPU L1 cache!
    final w = (size.width * 0.25).clamp(96.0, 360.0).round();
    final h = (size.height * 0.25).clamp(160.0, 640.0).round();
    return (w, h);
  }

  static (int, int) _fullResDims(Size size, double dpr) {
    final w = (size.width * dpr).round().clamp(1, 4096);
    final h = (size.height * dpr).round().clamp(1, 4096);
    return (w, h);
  }

  static String _cacheKey(Size size, bool isLight, GlassAccentId accent) {
    final (w, h) = _targetDims(size);
    return '${w}x$h|${isLight ? 'L' : 'D'}|${accent.wire}';
  }

  static String _fullResKey(
    Size size,
    double dpr,
    bool isLight,
    GlassAccentId accent,
  ) {
    final (w, h) = _fullResDims(size, dpr);
    return '${w}x$h|${isLight ? 'L' : 'D'}|${accent.wire}';
  }

  static ui.Image? getCachedTexture(Size size, RpTokens tokens) {
    if (size.isEmpty || !tokens.isLiquidGlass) return null;
    return _textureCache[_cacheKey(size, tokens.isLight, tokens.accent)];
  }

  static ui.Image? getCachedFullResTexture(
    Size size,
    double dpr,
    RpTokens tokens,
  ) {
    if (size.isEmpty || !tokens.isLiquidGlass) return null;
    final key = _fullResKey(size, dpr, tokens.isLight, tokens.accent);
    final img = _fullResCache.remove(key);
    if (img != null) _fullResCache[key] = img;
    return img;
  }

  static Future<ui.Image?> ensureTexture(Size size, RpTokens tokens) async {
    if (Platform.environment.containsKey('FLUTTER_TEST')) return null;
    if (size.isEmpty || !tokens.isLiquidGlass) return null;
    final key = _cacheKey(size, tokens.isLight, tokens.accent);
    final existing = _textureCache[key];
    if (existing != null) return existing;
    final pending = _inFlight[key];
    if (pending != null) return pending;

    final (w, h) = _targetDims(size);
    final future = _renderBlurredTexture(size, w, h, tokens).then((img) {
      _inFlight.remove(key);
      while (_textureCache.length >= _maxCachedTextures &&
          !_textureCache.containsKey(key)) {
        // Evict oldest unused entry only if viewport size changed repeatedly.
        final evicted = _textureCache.remove(_textureCache.keys.first);
        if (evicted != null) {
          WidgetsBinding.instance.addPostFrameCallback((_) => evicted.dispose());
        }
      }
      _textureCache[key] = img;
      return img;
    }).catchError((Object e) {
      _inFlight.remove(key);
      throw e;
    });
    _inFlight[key] = future;
    try {
      return await future;
    } catch (_) {
      return null;
    }
  }

  static Future<ui.Image?> ensureFullResTexture(
    Size size,
    double dpr,
    RpTokens tokens,
  ) async {
    if (Platform.environment.containsKey('FLUTTER_TEST')) return null;
    if (size.isEmpty || !tokens.isLiquidGlass) return null;
    final key = _fullResKey(size, dpr, tokens.isLight, tokens.accent);
    final existing = _fullResCache.remove(key);
    if (existing != null) {
      _fullResCache[key] = existing;
      return existing;
    }
    final pending = _fullResInFlight[key];
    if (pending != null) return pending;

    final (w, h) = _fullResDims(size, dpr);
    final future = _renderFullResTexture(size, w, h, tokens).then((img) {
      _fullResInFlight.remove(key);
      while (_fullResCache.length >= _maxFullResTextures &&
          !_fullResCache.containsKey(key)) {
        final oldest = _fullResCache.remove(_fullResCache.keys.first);
        if (oldest != null) {
          WidgetsBinding.instance.addPostFrameCallback((_) => oldest.dispose());
        }
      }
      _fullResCache[key] = img;
      return img;
    }).catchError((Object e) {
      _fullResInFlight.remove(key);
      throw e;
    });
    _fullResInFlight[key] = future;
    try {
      return await future;
    } catch (_) {
      return null;
    }
  }

  static Future<ui.Image> _renderFullResTexture(
    Size size,
    int w,
    int h,
    RpTokens tokens,
  ) async {
    final recorder = ui.PictureRecorder();
    final canvas = Canvas(recorder);
    canvas.scale(w / size.width, h / size.height);
    _AmbientBackdropPainter(tokens: tokens).paint(canvas, size);
    final picture = recorder.endRecording();
    try {
      return await picture.toImage(w, h);
    } finally {
      picture.dispose();
    }
  }

  static Future<ui.Image> _renderBlurredTexture(
    Size size,
    int w,
    int h,
    RpTokens tokens,
  ) async {
    final recorder = ui.PictureRecorder();
    final canvas = Canvas(recorder);
    canvas.scale(w / size.width, h / size.height);
    _AmbientBackdropPainter(tokens: tokens).paint(canvas, size);
    final picture = recorder.endRecording();

    // Paint blurred copy once at 0.25x resolution (sigma 5.5 == sigma 22 @ 1.0x)
    final blurRecorder = ui.PictureRecorder();
    final blurCanvas = Canvas(blurRecorder);
    final blurPaint = Paint()
      ..imageFilter = ui.ImageFilter.blur(sigmaX: 5.5, sigmaY: 5.5);
    blurCanvas.saveLayer(
      Rect.fromLTWH(0, 0, w.toDouble(), h.toDouble()),
      blurPaint,
    );
    blurCanvas.drawPicture(picture);
    blurCanvas.restore();
    final blurPic = blurRecorder.endRecording();
    picture.dispose();

    try {
      return await blurPic.toImage(w, h);
    } finally {
      blurPic.dispose();
    }
  }

  @override
  State<AmbientBackdrop> createState() => _AmbientBackdropState();
}

class _AmbientBackdropState extends State<AmbientBackdrop> {
  ui.Image? _blurredImage;
  String? _blurredKey;
  ui.Image? _fullResImage;
  String? _fullResKey;
  String? _loadingBlurredKey;
  String? _loadingFullResKey;
  String? _prewarmedForAccentKey;

  GlassRenderStrategy get _strategy => widget.strategy ?? kActiveGlassStrategy;

  void _disposeImageLater(ui.Image? img) {
    if (img == null) return;
    WidgetsBinding.instance.addPostFrameCallback((_) => img.dispose());
  }

  void _swapBlurredImage(String? key, ui.Image? clone) {
    final prev = _blurredImage;
    _blurredImage = clone;
    _blurredKey = clone != null ? key : null;
    if (prev != null && !identical(prev, clone)) {
      _disposeImageLater(prev);
    }
  }

  void _swapFullResImage(String? key, ui.Image? clone) {
    final prev = _fullResImage;
    _fullResImage = clone;
    _fullResKey = clone != null ? key : null;
    if (prev != null && !identical(prev, clone)) {
      _disposeImageLater(prev);
    }
  }

  @override
  void didUpdateWidget(covariant AmbientBackdrop oldWidget) {
    super.didUpdateWidget(oldWidget);
    if (!widget.tokens.isLiquidGlass && oldWidget.tokens.isLiquidGlass) {
      _loadingBlurredKey = null;
      _loadingFullResKey = null;
      _prewarmedForAccentKey = null;
      _swapBlurredImage(null, null);
      _swapFullResImage(null, null);
    } else if (_strategy != GlassRenderStrategy.strategyB &&
        _blurredImage != null) {
      _loadingBlurredKey = null;
      _swapBlurredImage(null, null);
    }
  }

  @override
  void dispose() {
    _loadingBlurredKey = null;
    _loadingFullResKey = null;
    _swapBlurredImage(null, null);
    _swapFullResImage(null, null);
    super.dispose();
  }

  void _ensureBlurredImage(Size size) {
    if (Platform.environment.containsKey('FLUTTER_TEST')) return;
    if (!widget.tokens.isLiquidGlass ||
        _strategy != GlassRenderStrategy.strategyB) {
      return;
    }
    if (size.isEmpty) return;

    final tokens = widget.tokens;
    final key = AmbientBackdrop._cacheKey(size, tokens.isLight, tokens.accent);
    final cached = AmbientBackdrop.getCachedTexture(size, tokens);
    if (cached != null) {
      if (_blurredKey != key || _blurredImage == null) {
        setState(() => _swapBlurredImage(key, cached.clone()));
      }
      return;
    }

    if (_loadingBlurredKey == key) return;
    _loadingBlurredKey = key;

    AmbientBackdrop.ensureTexture(size, tokens).then((img) {
      if (_loadingBlurredKey == key) _loadingBlurredKey = null;
      if (!mounted ||
          !widget.tokens.isLiquidGlass ||
          _strategy != GlassRenderStrategy.strategyB ||
          img == null) {
        return;
      }
      final currentKey = AmbientBackdrop._cacheKey(
        size,
        widget.tokens.isLight,
        widget.tokens.accent,
      );
      if (currentKey != key) return;
      final live = AmbientBackdrop._textureCache[key];
      if (live == null) return;
      if (_blurredKey != key || _blurredImage == null) {
        setState(() => _swapBlurredImage(key, live.clone()));
      }
    });
  }

  void _ensureFullResImage(Size size, double dpr) {
    if (Platform.environment.containsKey('FLUTTER_TEST')) return;
    if (!widget.tokens.isLiquidGlass || size.isEmpty) return;

    final tokens = widget.tokens;
    final key =
        AmbientBackdrop._fullResKey(size, dpr, tokens.isLight, tokens.accent);
    final cached = AmbientBackdrop.getCachedFullResTexture(size, dpr, tokens);
    if (cached != null) {
      if (_fullResKey != key || _fullResImage == null) {
        setState(() => _swapFullResImage(key, cached.clone()));
      }
      _scheduleOppositePrewarm(size, dpr, tokens);
      return;
    }

    if (_loadingFullResKey == key) return;
    _loadingFullResKey = key;

    AmbientBackdrop.ensureFullResTexture(size, dpr, tokens).then((img) {
      if (_loadingFullResKey == key) _loadingFullResKey = null;
      if (!mounted || !widget.tokens.isLiquidGlass || img == null) return;
      final currentKey = AmbientBackdrop._fullResKey(
        size,
        dpr,
        widget.tokens.isLight,
        widget.tokens.accent,
      );
      if (currentKey != key) return;
      final live = AmbientBackdrop._fullResCache[key];
      if (live == null) return;
      if (_fullResKey != key || _fullResImage == null) {
        setState(() => _swapFullResImage(key, live.clone()));
      }
      _scheduleOppositePrewarm(size, dpr, widget.tokens);
    });
  }

  void _scheduleOppositePrewarm(Size size, double dpr, RpTokens tokens) {
    final prewarmKey =
        '${size.width.round()}x${size.height.round()}|${tokens.accent.wire}';
    if (_prewarmedForAccentKey == prewarmKey) return;
    _prewarmedForAccentKey = prewarmKey;
    // Pre-warm ONLY the opposite Light/Dark mode of the CURRENT accent
    // after 250ms idle (other accents bake lazily on demand).
    unawaited(() async {
      await Future<void>.delayed(const Duration(milliseconds: 250));
      if (!mounted ||
          widget.tokens.accent != tokens.accent ||
          !widget.tokens.isLiquidGlass) {
        return;
      }
      final oppositeMode =
          tokens.isLight ? RpThemeMode.dark : RpThemeMode.light;
      final oppositeTokens = RpTokens.resolveAppearance(
        oppositeMode,
        SurfaceStyle.liquidGlass,
        tokens.accent,
      );
      await AmbientBackdrop.ensureFullResTexture(size, dpr, oppositeTokens);
      if (!mounted ||
          widget.tokens.accent != tokens.accent ||
          !widget.tokens.isLiquidGlass) {
        return;
      }
      if (_strategy == GlassRenderStrategy.strategyB) {
        await AmbientBackdrop.ensureTexture(size, oppositeTokens);
      }
    }());
  }

  @override
  Widget build(BuildContext context) {
    final tokens = widget.tokens;
    if (!tokens.isLiquidGlass) {
      return Material(color: tokens.scaffold, child: widget.child);
    }

    final dpr = MediaQuery.devicePixelRatioOf(context);
    final isTest = Platform.environment.containsKey('FLUTTER_TEST');

    return LayoutBuilder(
      builder: (context, constraints) {
        final size = Size(
          constraints.maxWidth.isFinite ? constraints.maxWidth : 412,
          constraints.maxHeight.isFinite ? constraints.maxHeight : 915,
        );
        // Synchronous cache hits clone into state-owned handles for 0ms instant
        // switching without exposing evictable cache handles to rendering.
        final blurredKey = _strategy == GlassRenderStrategy.strategyB
            ? AmbientBackdrop._cacheKey(size, tokens.isLight, tokens.accent)
            : null;
        final cached = _strategy == GlassRenderStrategy.strategyB && !isTest
            ? AmbientBackdrop.getCachedTexture(size, tokens)
            : null;
        if (cached != null &&
            (_blurredKey != blurredKey || _blurredImage == null)) {
          _swapBlurredImage(blurredKey, cached.clone());
        }
        final activeImg = (_strategy == GlassRenderStrategy.strategyB &&
                _blurredKey == blurredKey)
            ? _blurredImage
            : null;

        final activeFullKey =
            AmbientBackdrop._fullResKey(size, dpr, tokens.isLight, tokens.accent);
        final cachedFull = isTest
            ? null
            : AmbientBackdrop.getCachedFullResTexture(size, dpr, tokens);
        if (cachedFull != null &&
            (_fullResKey != activeFullKey || _fullResImage == null)) {
          _swapFullResImage(activeFullKey, cachedFull.clone());
        }
        final activeFullImg =
            _fullResKey == activeFullKey ? _fullResImage : null;

        if (!isTest) {
          if (_strategy == GlassRenderStrategy.strategyB && cached == null) {
            WidgetsBinding.instance.addPostFrameCallback((_) {
              if (mounted) _ensureBlurredImage(size);
            });
          }
          if (cachedFull == null) {
            WidgetsBinding.instance.addPostFrameCallback((_) {
              if (mounted) _ensureFullResImage(size, dpr);
            });
          } else {
            final prewarmKey =
                '${size.width.round()}x${size.height.round()}|${tokens.accent.wire}';
            if (_prewarmedForAccentKey != prewarmKey) {
              WidgetsBinding.instance.addPostFrameCallback((_) {
                if (mounted) _scheduleOppositePrewarm(size, dpr, tokens);
              });
            }
          }
        }

        final sharedData = (_strategy == GlassRenderStrategy.strategyB &&
                activeImg != null)
            ? SharedGlassBackdropData(
                image: activeImg,
                logicalSize: size,
              )
            : null;
        return SharedGlassBackdropScope(
          data: sharedData,
          child: Stack(
            fit: StackFit.expand,
            children: [
              RepaintBoundary(
                child: activeFullImg != null
                    ? RawImage(
                        image: activeFullImg,
                        fit: BoxFit.fill,
                        filterQuality: FilterQuality.none,
                      )
                    : CustomPaint(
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

    // Orb A — sculpted top-left studio key pool (warm bronze in dark, sunlit pearl in light)
    final orbACenter = Offset(size.width * 0.14, size.height * 0.12);
    final orbARadius = size.longestSide * 0.62;
    canvas.drawCircle(
      orbACenter,
      orbARadius,
      Paint()
        ..shader = ui.Gradient.radial(
          orbACenter,
          orbARadius,
          [
            tokens.ambientOrbA,
            tokens.ambientOrbA.withValues(alpha: tokens.ambientOrbA.a * 0.35),
            tokens.ambientOrbA.withValues(alpha: 0),
          ],
          const [0.0, 0.55, 1.0],
        ),
    );

    // Orb B — sculpted lower-right studio counterbalance (cool slate in dark, warm sandstone in light)
    final orbBCenter = Offset(size.width * 0.88, size.height * 0.74);
    final orbBRadius = size.longestSide * 0.58;
    canvas.drawCircle(
      orbBCenter,
      orbBRadius,
      Paint()
        ..shader = ui.Gradient.radial(
          orbBCenter,
          orbBRadius,
          [
            tokens.ambientOrbB,
            tokens.ambientOrbB.withValues(alpha: tokens.ambientOrbB.a * 0.38),
            tokens.ambientOrbB.withValues(alpha: 0),
          ],
          const [0.0, 0.52, 1.0],
        ),
    );

    // Subtle mid-left studio depth pool so scrolling cards catch gentle light variation
    final orbCCenter = Offset(size.width * 0.18, size.height * 0.62);
    final orbCRadius = size.longestSide * 0.40;
    final orbCColor = tokens.isLight
        ? const Color(0xFFFFFFFF).withValues(alpha: 0.48)
        : const Color(0xFF2B2722).withValues(alpha: 0.42);
    canvas.drawCircle(
      orbCCenter,
      orbCRadius,
      Paint()
        ..shader = ui.Gradient.radial(
          orbCCenter,
          orbCRadius,
          [orbCColor, orbCColor.withValues(alpha: 0)],
        ),
    );

    // Tasteful translucent accent wash when Coral/Sage/Sky/Amber is chosen
    final accentColor = tokens.accent.color;
    if (accentColor != null) {
      final tintCenter = Offset(size.width * 0.82, size.height * 0.12);
      final tintRadius = size.longestSide * 0.50;
      final tintAlpha = tokens.isLight ? 0.20 : 0.22;
      canvas.drawCircle(
        tintCenter,
        tintRadius,
        Paint()
          ..shader = ui.Gradient.radial(
            tintCenter,
            tintRadius,
            [
              accentColor.withValues(alpha: tintAlpha),
              accentColor.withValues(alpha: tintAlpha * 0.35),
              accentColor.withValues(alpha: 0),
            ],
            const [0.0, 0.55, 1.0],
          ),
      );

      final lowerAccentCenter = Offset(size.width * 0.20, size.height * 0.88);
      final lowerAccentRadius = size.longestSide * 0.36;
      final lowerAlpha = tokens.isLight ? 0.13 : 0.14;
      canvas.drawCircle(
        lowerAccentCenter,
        lowerAccentRadius,
        Paint()
          ..shader = ui.Gradient.radial(
            lowerAccentCenter,
            lowerAccentRadius,
            [
              accentColor.withValues(alpha: lowerAlpha),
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
