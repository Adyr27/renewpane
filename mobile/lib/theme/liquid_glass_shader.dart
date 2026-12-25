import 'dart:ui' as ui;
import 'package:flutter/material.dart';
import 'rp_tokens.dart';

/// Manages loading and lifecycle of the real GPU GLSL Liquid Glass shader
/// (`shaders/liquid_glass.frag`). Preloaded once at boot; gracefully falls
/// back when `ui.ImageFilter.isShaderFilterSupported` is false (e.g. flutter_test).
class LiquidGlassShader {
  LiquidGlassShader._();

  static const String assetPath = 'shaders/liquid_glass.frag';

  static ui.FragmentProgram? _program;
  static Future<void>? _loading;
  static bool _failed = false;

  static bool get isSupported => ui.ImageFilter.isShaderFilterSupported;
  static bool get isLoaded => _program != null;
  static bool get isReady => _program != null && isSupported;

  static Future<void> warmUp() {
    if (!isSupported || _program != null || _failed) return Future.value();
    if (_loading != null) return _loading!;
    _loading = _loadInternal();
    return _loading!;
  }

  static Future<void> _loadInternal() async {
    try {
      _program = await ui.FragmentProgram.fromAsset(assetPath);
    } catch (_) {
      _failed = true;
    } finally {
      _loading = null;
    }
  }

  static ui.FragmentShader? createShader() {
    final prog = _program;
    if (prog == null || !isSupported) return null;
    return prog.fragmentShader();
  }

  /// Writes all custom uniforms (starting at float index 2, after Impeller's
  /// auto-bound `u_size` vec2 at 0..1 and `u_texture_input` sampler at 0).
  static void configureShader(
    ui.FragmentShader shader, {
    required Rect physicalBounds,
    required double physicalRadius,
    required bool isLight,
    required Color tint,
    required double physicalBlurPx,
    required double physicalRefractPx,
  }) {
    // float 2..5: u_bounds (left, top, width, height)
    shader.setFloat(2, physicalBounds.left);
    shader.setFloat(3, physicalBounds.top);
    shader.setFloat(4, physicalBounds.width);
    shader.setFloat(5, physicalBounds.height);
    // float 6: u_radius
    shader.setFloat(6, physicalRadius);
    // float 7: u_is_light
    shader.setFloat(7, isLight ? 1.0 : 0.0);
    // float 8..11: u_tint (RGBA)
    shader.setFloat(8, tint.r);
    shader.setFloat(9, tint.g);
    shader.setFloat(10, tint.b);
    shader.setFloat(11, tint.a);
    // float 12: u_blur_px
    shader.setFloat(12, physicalBlurPx);
    // float 13: u_refract_px
    shader.setFloat(13, physicalRefractPx);
  }
}

/// Real GPU-refracted Liquid Glass surface for compact floating chrome
/// (Floating Nav Bar).
/// - In Liquid Glass mode on Impeller: runs `liquid_glass.frag` in a SINGLE
///   GPU pass via `ImageFilter.shader` (analytical Snell edge bend + 5-tap
///   center-weighted tent micro-frost + subtle chromatic dispersion + specular rim).
/// - Caches `ui.ImageFilter` across builds when uniforms are unchanged and
///   measures bounds only when viewport/layout changes.
/// - In Liquid Glass mode without Impeller shader support (e.g. `flutter_test`):
///   falls back cleanly to a low-alpha frosted crystal surface with Fresnel rim.
/// - In Clean Matte mode: renders a crisp 100% solid opaque surface with zero
///   shader or backdrop overhead.
class LiquidGlassLens extends StatefulWidget {
  const LiquidGlassLens({
    super.key,
    required this.tokens,
    required this.child,
    this.borderRadius = RpTokens.navRadius,
    this.tintColor,
    this.matteColor,
    this.padding = EdgeInsets.zero,
    this.blurDp = 4.5,
    this.refractDp = 14.0,
    this.showShadow = true,
    this.paused = false,
  });

  final RpTokens tokens;
  final Widget child;
  final double borderRadius;
  final Color? tintColor;
  final Color? matteColor;
  final EdgeInsetsGeometry padding;
  final double blurDp;
  final double refractDp;
  final bool showShadow;
  final bool paused;

  @override
  State<LiquidGlassLens> createState() => _LiquidGlassLensState();
}

class _LiquidGlassLensState extends State<LiquidGlassLens> {
  final GlobalKey _lensKey = GlobalKey();
  ui.FragmentShader? _shader;
  ui.ImageFilter? _cachedFilter;
  Rect? _globalLogicalRect;
  Size? _lastScreenSize;
  EdgeInsets? _lastViewPadding;
  bool _measureScheduled = false;

  // Last shader uniform snapshot to avoid redundant ImageFilter allocations
  Rect? _uBounds;
  double? _uRadius;
  bool? _uIsLight;
  int? _uTintArgb;
  double? _uBlurPx;
  double? _uRefractPx;

  @override
  void initState() {
    super.initState();
    _initShaderIfNeeded();
    _scheduleMeasure();
  }

  @override
  void didChangeDependencies() {
    super.didChangeDependencies();
    final screenSize = MediaQuery.sizeOf(context);
    final viewPadding = MediaQuery.viewPaddingOf(context);
    if (_lastScreenSize != screenSize || _lastViewPadding != viewPadding) {
      _lastScreenSize = screenSize;
      _lastViewPadding = viewPadding;
      _scheduleMeasure();
    }
  }

  @override
  void didUpdateWidget(covariant LiquidGlassLens oldWidget) {
    super.didUpdateWidget(oldWidget);
    if (widget.tokens.isLiquidGlass && _shader == null) {
      _initShaderIfNeeded();
    }
    if (oldWidget.borderRadius != widget.borderRadius ||
        oldWidget.padding != widget.padding ||
        oldWidget.tokens.isLiquidGlass != widget.tokens.isLiquidGlass ||
        _globalLogicalRect == null) {
      _scheduleMeasure();
    }
  }

  @override
  void dispose() {
    _cachedFilter = null;
    _shader?.dispose();
    _shader = null;
    super.dispose();
  }

  void _initShaderIfNeeded() {
    if (!widget.tokens.isLiquidGlass) return;
    if (LiquidGlassShader.isReady) {
      _shader ??= LiquidGlassShader.createShader();
    } else if (LiquidGlassShader.isSupported && !LiquidGlassShader.isLoaded) {
      LiquidGlassShader.warmUp().then((_) {
        if (!mounted) return;
        if (LiquidGlassShader.isReady && _shader == null) {
          setState(() {
            _shader = LiquidGlassShader.createShader();
            _cachedFilter = null;
          });
        }
      });
    }
  }

  void _scheduleMeasure() {
    if (_measureScheduled) return;
    _measureScheduled = true;
    WidgetsBinding.instance.addPostFrameCallback((_) {
      _measureScheduled = false;
      if (!mounted) return;
      final box = _lensKey.currentContext?.findRenderObject() as RenderBox?;
      if (box == null || !box.attached || !box.hasSize) return;
      final origin = box.localToGlobal(Offset.zero);
      final next = origin & box.size;
      if (_globalLogicalRect != next) {
        setState(() => _globalLogicalRect = next);
      }
    });
  }

  ui.ImageFilter _getOrUpdateFilter({
    required ui.FragmentShader shader,
    required Rect physBounds,
    required double physRadius,
    required bool isLight,
    required Color tint,
    required double physBlurPx,
    required double physRefractPx,
  }) {
    final tintArgb = tint.toARGB32();
    final cached = _cachedFilter;
    if (cached != null &&
        _uBounds == physBounds &&
        _uRadius == physRadius &&
        _uIsLight == isLight &&
        _uTintArgb == tintArgb &&
        _uBlurPx == physBlurPx &&
        _uRefractPx == physRefractPx) {
      return cached;
    }

    LiquidGlassShader.configureShader(
      shader,
      physicalBounds: physBounds,
      physicalRadius: physRadius,
      isLight: isLight,
      tint: tint,
      physicalBlurPx: physBlurPx,
      physicalRefractPx: physRefractPx,
    );
    _uBounds = physBounds;
    _uRadius = physRadius;
    _uIsLight = isLight;
    _uTintArgb = tintArgb;
    _uBlurPx = physBlurPx;
    _uRefractPx = physRefractPx;
    final filter = ui.ImageFilter.shader(shader);
    _cachedFilter = filter;
    return filter;
  }

  Color _resolvedCrystalTint(RpTokens tokens) {
    if (widget.tintColor != null) return widget.tintColor!;
    final accent = tokens.accent.color;
    if (tokens.isLight) {
      if (accent != null) {
        return Color.lerp(const Color(0xFFFFFFFF), accent, 0.14)!
            .withValues(alpha: 0.42);
      }
      return const Color(0xFFFFFFFF).withValues(alpha: 0.42);
    } else {
      if (accent != null) {
        return Color.lerp(const Color(0xFF141312), accent, 0.16)!
            .withValues(alpha: 0.22);
      }
      return const Color(0xFF181715).withValues(alpha: 0.16);
    }
  }

  @override
  Widget build(BuildContext context) {
    final tokens = widget.tokens;
    final radius = BorderRadius.circular(widget.borderRadius);

    // Clean Matte mode: 100% solid opaque surface, zero shader or blur passes.
    if (!tokens.isLiquidGlass) {
      return DecoratedBox(
        key: _lensKey,
        decoration: BoxDecoration(
          color: widget.matteColor ?? tokens.navBg,
          borderRadius: radius,
          border: Border.all(
            color: tokens.hairline,
            width: 1.0,
          ),
          boxShadow: widget.showShadow
              ? [
                  BoxShadow(
                    color: tokens.cardShadowColor,
                    blurRadius: tokens.cardShadowBlur,
                    offset: Offset(0, tokens.cardShadowOffsetY),
                  ),
                ]
              : null,
        ),
        child: Padding(
          padding: widget.padding,
          child: widget.child,
        ),
      );
    }

    final dpr = MediaQuery.devicePixelRatioOf(context);
    final tint = _resolvedCrystalTint(tokens);
    final shader = _shader;
    final logicalRect = _globalLogicalRect;

    Widget backdropLayer;
    if (!widget.paused &&
        shader != null &&
        LiquidGlassShader.isReady &&
        logicalRect != null &&
        !logicalRect.isEmpty) {
      final physBounds = Rect.fromLTWH(
        logicalRect.left * dpr,
        logicalRect.top * dpr,
        logicalRect.width * dpr,
        logicalRect.height * dpr,
      );
      final filter = _getOrUpdateFilter(
        shader: shader,
        physBounds: physBounds,
        physRadius: widget.borderRadius * dpr,
        isLight: tokens.isLight,
        tint: tint,
        physBlurPx: widget.blurDp * dpr,
        physRefractPx: widget.refractDp * dpr,
      );
      backdropLayer = BackdropFilter(
        filter: filter,
        child: const SizedBox.expand(),
      );
    } else {
      // Graceful fallback when Impeller shader filter is unavailable (e.g. flutter_test)
      // or during the single initial measure frame before global bounds settle.
      backdropLayer = CustomPaint(
        painter: _FallbackCrystalRimPainter(
          tokens: tokens,
          borderRadius: widget.borderRadius,
          tint: tokens.navBg,
        ),
      );
    }

    final content = ClipRRect(
      borderRadius: radius,
      child: Stack(
        fit: StackFit.passthrough,
        children: [
          Positioned.fill(
            child: backdropLayer,
          ),
          Padding(
            padding: widget.padding,
            child: widget.child,
          ),
        ],
      ),
    );

    return DecoratedBox(
      key: _lensKey,
      decoration: widget.showShadow
          ? BoxDecoration(
              borderRadius: radius,
              boxShadow: [
                BoxShadow(
                  color: tokens.isLight
                      ? const Color(0xFF1F1E1C).withValues(alpha: 0.12)
                      : const Color(0xFF000000).withValues(alpha: 0.34),
                  blurRadius: 16,
                  offset: const Offset(0, 6),
                ),
              ],
            )
          : const BoxDecoration(),
      child: content,
    );
  }
}

class _FallbackCrystalRimPainter extends CustomPainter {
  const _FallbackCrystalRimPainter({
    required this.tokens,
    required this.borderRadius,
    required this.tint,
  });

  final RpTokens tokens;
  final double borderRadius;
  final Color tint;

  @override
  void paint(Canvas canvas, Size size) {
    final rect = Offset.zero & size;
    final rrect = RRect.fromRectAndRadius(rect, Radius.circular(borderRadius));
    canvas.drawRRect(rrect, Paint()..color = tint);

    final rimPaint = Paint()
      ..style = PaintingStyle.stroke
      ..strokeWidth = 1.25
      ..shader = LinearGradient(
        begin: Alignment.topLeft,
        end: Alignment.bottomRight,
        colors: [
          tokens.specularRimTopLeft,
          tokens.specularRimTopLeft.withValues(alpha: tokens.isLight ? 0.25 : 0.08),
          tokens.specularRimBottomRight.withValues(alpha: tokens.isLight ? 0.06 : 0.04),
          tokens.specularRimBottomRight,
        ],
        stops: const [0.0, 0.28, 0.74, 1.0],
      ).createShader(rect);
    canvas.drawRRect(rrect.deflate(0.625), rimPaint);
  }

  @override
  bool shouldRepaint(covariant _FallbackCrystalRimPainter oldDelegate) =>
      oldDelegate.tint != tint ||
      oldDelegate.borderRadius != borderRadius ||
      oldDelegate.tokens.specularRimTopLeft != tokens.specularRimTopLeft;
}
