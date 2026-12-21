import 'dart:ui';
import 'package:flutter/material.dart';
import 'ambient_backdrop.dart';
import 'rp_tokens.dart';

/// Translucent Liquid Glass card (or solid Clean Matte card) for scrolling lists.
/// ZERO live BackdropFilter on scrolling rows for guaranteed 60 FPS!
/// Automatically supports Strategy A (fast translucent gradient + specular rim)
/// and Strategy B (samples single cached 0.5x blurred ambient backdrop image).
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
  final VoidCallback? onTap;

  @override
  Widget build(BuildContext context) {
    final sharedBackdrop = SharedGlassBackdropScope.maybeOf(context);
    final renderObj = (sharedBackdrop != null && tokens.isLiquidGlass)
        ? _StrategyBGlassCard(
            tokens: tokens,
            backdrop: sharedBackdrop,
            borderRadius: borderRadius,
            borderColor: borderColor,
            backgroundColor: backgroundColor,
            tintColor: tintColor,
            showShadow: showShadow,
            padding: padding,
            child: child,
          )
        : DecoratedBox(
            decoration: showShadow
                ? BoxDecoration(
                    borderRadius: BorderRadius.circular(borderRadius),
                    boxShadow: [
                      BoxShadow(
                        color: tokens.cardShadowColor,
                        blurRadius: tokens.cardShadowBlur,
                        offset: Offset(0, tokens.cardShadowOffsetY),
                      ),
                    ],
                  )
                : const BoxDecoration(),
            child: ClipRRect(
              borderRadius: BorderRadius.circular(borderRadius),
              child: CustomPaint(
                painter: _GlassCardPainter(
                  tokens: tokens,
                  borderRadius: borderRadius,
                  borderColor: borderColor,
                  backgroundColor: backgroundColor,
                  tintColor: tintColor,
                ),
                child: Padding(
                  padding: padding,
                  child: child,
                ),
              ),
            ),
          );

    if (onTap == null) return renderObj;

    return _PressScale(
      onTap: onTap!,
      borderRadius: borderRadius,
      child: renderObj,
    );
  }
}

/// Backwards-compatible alias used across existing screens/tests.
typedef MatteCard = GlassCard;

class _StrategyBGlassCard extends StatelessWidget {
  const _StrategyBGlassCard({
    required this.tokens,
    required this.backdrop,
    required this.borderRadius,
    required this.borderColor,
    required this.backgroundColor,
    required this.tintColor,
    required this.showShadow,
    required this.padding,
    required this.child,
  });

  final RpTokens tokens;
  final SharedGlassBackdropData backdrop;
  final double borderRadius;
  final Color? borderColor;
  final Color? backgroundColor;
  final Color? tintColor;
  final bool showShadow;
  final EdgeInsetsGeometry padding;
  final Widget child;

  @override
  Widget build(BuildContext context) {
    return DecoratedBox(
      decoration: showShadow
          ? BoxDecoration(
              borderRadius: BorderRadius.circular(borderRadius),
              boxShadow: [
                BoxShadow(
                  color: tokens.cardShadowColor,
                  blurRadius: tokens.cardShadowBlur,
                  offset: Offset(0, tokens.cardShadowOffsetY),
                ),
              ],
            )
          : const BoxDecoration(),
      child: ClipRRect(
        borderRadius: BorderRadius.circular(borderRadius),
        child: CustomPaint(
          painter: _GlassCardPainter(
            tokens: tokens,
            borderRadius: borderRadius,
            borderColor: borderColor,
            backgroundColor: backgroundColor,
            tintColor: tintColor,
            backdrop: backdrop,
            contextBox: () => context.findRenderObject() as RenderBox?,
          ),
          child: Padding(
            padding: padding,
            child: child,
          ),
        ),
      ),
    );
  }
}

class _GlassCardPainter extends CustomPainter {
  _GlassCardPainter({
    required this.tokens,
    required this.borderRadius,
    this.borderColor,
    this.backgroundColor,
    this.tintColor,
    this.backdrop,
    this.contextBox,
  });

  final RpTokens tokens;
  final double borderRadius;
  final Color? borderColor;
  final Color? backgroundColor;
  final Color? tintColor;
  final SharedGlassBackdropData? backdrop;
  final RenderBox? Function()? contextBox;

  @override
  void paint(Canvas canvas, Size size) {
    final rect = Offset.zero & size;
    final rrect = RRect.fromRectAndRadius(rect, Radius.circular(borderRadius));

    // Strategy B: sample pre-blurred 0.5x ambient backdrop image at zero GPU blur cost
    if (backdrop != null && contextBox != null) {
      final box = contextBox!();
      if (box != null && box.attached && box.hasSize) {
        final origin = box.localToGlobal(Offset.zero);
        final img = backdrop!.image;
        final sx = img.width / backdrop!.logicalSize.width;
        final sy = img.height / backdrop!.logicalSize.height;
        final src = Rect.fromLTWH(
          (origin.dx * sx).clamp(0, img.width.toDouble() - 1),
          (origin.dy * sy).clamp(0, img.height.toDouble() - 1),
          (size.width * sx).clamp(1, img.width.toDouble()),
          (size.height * sy).clamp(1, img.height.toDouble()),
        );
        canvas.drawImageRect(img, src, rect, Paint());
      }
    }

    // Main fill gradient (or explicit backgroundColor)
    if (backgroundColor != null) {
      canvas.drawRRect(rrect, Paint()..color = backgroundColor!);
    } else {
      final fillShader = LinearGradient(
        begin: Alignment.topLeft,
        end: Alignment.bottomRight,
        colors: [tokens.cardFillTop, tokens.cardFillBottom],
      ).createShader(rect);
      canvas.drawRRect(rrect, Paint()..shader = fillShader);
    }

    if (tintColor != null) {
      canvas.drawRRect(rrect, Paint()..color = tintColor!);
    }

    // Subtle top 35% inner glass sheen in Liquid Glass mode
    if (tokens.isLiquidGlass && tokens.innerHighlightTop.a > 0) {
      final sheenRect = Rect.fromLTWH(0, 0, size.width, size.height * 0.38);
      final sheenShader = LinearGradient(
        begin: Alignment.topCenter,
        end: Alignment.bottomCenter,
        colors: [tokens.innerHighlightTop, Colors.transparent],
      ).createShader(sheenRect);
      canvas.drawRRect(rrect, Paint()..shader = sheenShader);
    }

    // Directional top-left specular rim (or flat border when explicit override given)
    final strokeW = tokens.isLiquidGlass ? 1.25 : 1.0;
    final insetRRect = rrect.deflate(strokeW * 0.5);
    final rimPaint = Paint()
      ..style = PaintingStyle.stroke
      ..strokeWidth = strokeW;
    if (borderColor != null) {
      rimPaint.color = borderColor!;
    } else {
      rimPaint.shader = LinearGradient(
        begin: Alignment.topLeft,
        end: Alignment.bottomRight,
        colors: [tokens.specularRimTopLeft, tokens.specularRimBottomRight],
      ).createShader(rect);
    }
    canvas.drawRRect(insetRRect, rimPaint);
  }

  @override
  bool shouldRepaint(covariant _GlassCardPainter oldDelegate) {
    return oldDelegate.tokens.cardFillTop != tokens.cardFillTop ||
        oldDelegate.tokens.cardFillBottom != tokens.cardFillBottom ||
        oldDelegate.tokens.specularRimTopLeft != tokens.specularRimTopLeft ||
        oldDelegate.borderColor != borderColor ||
        oldDelegate.backgroundColor != backgroundColor ||
        oldDelegate.tintColor != tintColor ||
        oldDelegate.borderRadius != borderRadius ||
        oldDelegate.backdrop?.image != backdrop?.image;
  }
}

/// Decoupled live BackdropFilter frosted glass surface.
/// CRITICAL 60 FPS RULE: BackdropFilter is strictly a SIBLING inside a Stack,
/// NEVER an ancestor of [child], so scrolling lists inside sheets never force
/// per-frame full-viewport blur re-rasterization!
class FrostedSurface extends StatelessWidget {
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
  Widget build(BuildContext context) {
    final sigma = blurSigma ?? tokens.sheetBlurSigma;
    final useLiveBlur = tokens.isLiquidGlass && sigma > 0;
    final bgColor = backgroundColor ?? tokens.sheetBg;

    final pane = CustomPaint(
      painter: _GlassCardPainter(
        tokens: tokens,
        borderRadius: borderRadius,
        borderColor: borderColor,
        backgroundColor: bgColor,
      ),
    );

    final inner = Stack(
      fit: StackFit.passthrough,
      children: [
        Positioned.fill(
          child: RepaintBoundary(
            child: ClipRRect(
              borderRadius: BorderRadius.circular(borderRadius),
              child: useLiveBlur
                  ? BackdropFilter(
                      filter: ImageFilter.blur(sigmaX: sigma, sigmaY: sigma),
                      child: pane,
                    )
                  : pane,
            ),
          ),
        ),
        Padding(
          padding: padding,
          child: child,
        ),
      ],
    );

    if (!showShadow) return inner;

    return DecoratedBox(
      decoration: BoxDecoration(
        borderRadius: BorderRadius.circular(borderRadius),
        boxShadow: [
          BoxShadow(
            color: tokens.cardShadowColor,
            blurRadius: tokens.cardShadowBlur + 4,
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
    return Container(
      width: size,
      height: size,
      alignment: Alignment.center,
      decoration: BoxDecoration(
        color: tokens.iconWellBg,
        borderRadius: BorderRadius.circular(borderRadius),
        border: Border.all(
          color: tokens.iconWellRim,
          width: 1,
        ),
      ),
      child: child,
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
