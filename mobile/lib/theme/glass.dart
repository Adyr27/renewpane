import 'dart:ui';
import 'package:flutter/material.dart';
import 'rp_tokens.dart';

/// Opaque matte glass-bordered card for scrolling lists (zero BackdropFilter for 60 FPS).
class MatteCard extends StatelessWidget {
  const MatteCard({
    super.key,
    required this.tokens,
    required this.child,
    this.padding = const EdgeInsets.all(16),
    this.borderColor,
    this.backgroundColor,
    this.borderRadius = RpTokens.cardRadius,
    this.onTap,
  });

  final RpTokens tokens;
  final Widget child;
  final EdgeInsetsGeometry padding;
  final Color? borderColor;
  final Color? backgroundColor;
  final double borderRadius;
  final VoidCallback? onTap;

  @override
  Widget build(BuildContext context) {
    final content = Material(
      color: backgroundColor ?? tokens.cardBg,
      shape: RoundedRectangleBorder(
        borderRadius: BorderRadius.circular(borderRadius),
        side: BorderSide(
          color: borderColor ?? tokens.hairline,
          width: 1,
        ),
      ),
      clipBehavior: Clip.antiAlias,
      child: Padding(
        padding: padding,
        child: child,
      ),
    );

    if (onTap == null) return content;

    return _PressScale(
      onTap: onTap!,
      borderRadius: borderRadius,
      child: content,
    );
  }
}

/// Real BackdropFilter frosted surface — used ONLY for floating nav bar,
/// sheets/dialogs, onboarding card, and Privacy Frost overlay.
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
  });

  final RpTokens tokens;
  final Widget child;
  final double borderRadius;
  final Color? backgroundColor;
  final Color? borderColor;
  final double? blurSigma;
  final EdgeInsetsGeometry padding;

  @override
  Widget build(BuildContext context) {
    final sigma = blurSigma ?? tokens.blurSigma;
    return RepaintBoundary(
      child: ClipRRect(
        borderRadius: BorderRadius.circular(borderRadius),
        child: BackdropFilter(
          filter: ImageFilter.blur(sigmaX: sigma, sigmaY: sigma),
          child: Material(
            color: backgroundColor ?? tokens.sheetBg,
            shape: RoundedRectangleBorder(
              borderRadius: BorderRadius.circular(borderRadius),
              side: BorderSide(
                color: borderColor ?? tokens.hairline,
                width: 1,
              ),
            ),
            clipBehavior: Clip.antiAlias,
            child: Padding(
              padding: padding,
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
