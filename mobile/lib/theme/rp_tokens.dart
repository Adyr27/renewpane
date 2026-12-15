import 'package:flutter/material.dart';
import 'rp_palette.dart';

enum GlassPresetId {
  liquidGlass('liquid_glass', 'Liquid Glass', false),
  smokedObsidian('smoked_obsidian', 'Smoked Obsidian', false),
  warmPaper('warm_paper', 'Warm Paper', true),
  stoneStudio('stone_studio', 'Stone Studio', true);

  const GlassPresetId(this.wire, this.label, this.isLight);
  final String wire;
  final String label;
  final bool isLight;

  static GlassPresetId parse(String raw) {
    return GlassPresetId.values.firstWhere(
      (e) => e.wire == raw,
      orElse: () => GlassPresetId.liquidGlass,
    );
  }
}

enum GlassAccentId {
  liquidGlass('liquid_glass', 'Liquid Glass', null),
  coral('coral', 'Coral', RpPalette.coral500),
  sage('sage', 'Sage', RpPalette.sage500),
  sky('sky', 'Sky', RpPalette.sky500),
  amber('amber', 'Amber', RpPalette.amber400);

  const GlassAccentId(this.wire, this.label, this.color);
  final String wire;
  final String label;
  final Color? color;

  static GlassAccentId parse(String raw) {
    return GlassAccentId.values.firstWhere(
      (e) => e.wire == raw,
      orElse: () => GlassAccentId.liquidGlass,
    );
  }
}

class RpTokens {
  const RpTokens({
    required this.preset,
    required this.accent,
    required this.isLight,
    required this.scaffold,
    required this.cardBg,
    required this.elevatedGlass,
    required this.sheetBg,
    required this.navBg,
    required this.primaryInk,
    required this.mutedInk,
    required this.hairline,
    required this.blurSigma,
    required this.accentFill,
    required this.accentBorder,
    required this.accentText,
    required this.primaryCtaBg,
    required this.primaryCtaInk,
    required this.danger,
    required this.warning,
  });

  final GlassPresetId preset;
  final GlassAccentId accent;
  final bool isLight;
  final Color scaffold;
  final Color cardBg;
  final Color elevatedGlass;
  final Color sheetBg;
  final Color navBg;
  final Color primaryInk;
  final Color mutedInk;
  final Color hairline;
  final double blurSigma;
  final Color accentFill;
  final Color accentBorder;
  final Color accentText;
  final Color primaryCtaBg;
  final Color primaryCtaInk;
  final Color danger;
  final Color warning;

  static const double cardRadius = 14.0;
  static const double sheetRadius = 24.0;
  static const double navRadius = 28.0;
  static const double chipRadius = 12.0;

  factory RpTokens.resolve(GlassPresetId preset, GlassAccentId accent) {
    final isLight = preset.isLight;

    late final Color scaffold;
    late final Color cardBg;
    late final Color elevatedGlass;
    late final Color sheetBg;
    late final Color navBg;
    late final Color primaryInk;
    late final Color mutedInk;
    late final Color hairline;
    late final double blurSigma;

    switch (preset) {
      case GlassPresetId.liquidGlass:
        scaffold = RpPalette.graphite950;
        cardBg = const Color(0xFF191817);
        elevatedGlass = const Color(0xFF23211F);
        sheetBg = RpPalette.graphite900.withValues(alpha: 0.88);
        navBg = RpPalette.graphite900.withValues(alpha: 0.82);
        primaryInk = RpPalette.paper50;
        mutedInk = RpPalette.stone300;
        hairline = RpPalette.paper50.withValues(alpha: 0.085);
        blurSigma = 18.0;
      case GlassPresetId.smokedObsidian:
        scaffold = RpPalette.graphite950;
        cardBg = const Color(0xFF1C1B19);
        elevatedGlass = const Color(0xFF252421);
        sheetBg = const Color(0xFF1C1B19).withValues(alpha: 0.92);
        navBg = const Color(0xFF1C1B19).withValues(alpha: 0.88);
        primaryInk = RpPalette.paper50;
        mutedInk = RpPalette.stone400;
        hairline = RpPalette.paper50.withValues(alpha: 0.085);
        blurSigma = 20.0;
      case GlassPresetId.warmPaper:
        scaffold = RpPalette.paper100;
        cardBg = RpPalette.paper50;
        elevatedGlass = const Color(0xFFE7E2D8);
        sheetBg = RpPalette.paper50.withValues(alpha: 0.92);
        navBg = RpPalette.paper50.withValues(alpha: 0.86);
        primaryInk = RpPalette.graphite900;
        mutedInk = RpPalette.graphite800;
        hairline = RpPalette.graphite900.withValues(alpha: 0.18);
        blurSigma = 16.0;
      case GlassPresetId.stoneStudio:
        scaffold = RpPalette.stone200;
        cardBg = const Color(0xFFF0EDE8);
        elevatedGlass = const Color(0xFFE3DFD7);
        sheetBg = const Color(0xFFF0EDE8).withValues(alpha: 0.92);
        navBg = const Color(0xFFF0EDE8).withValues(alpha: 0.88);
        primaryInk = RpPalette.graphite900;
        mutedInk = RpPalette.graphite800;
        hairline = RpPalette.graphite900.withValues(alpha: 0.18);
        blurSigma = 14.0;
    }

    final hex = accent.color;
    final Color accentFill = hex != null
        ? hex.withValues(alpha: isLight ? 0.34 : 0.26)
        : (isLight
            ? RpPalette.graphite900.withValues(alpha: 0.16)
            : RpPalette.paper50);

    final Color accentBorder = hex != null
        ? hex.withValues(alpha: 0.72)
        : (isLight
            ? RpPalette.graphite900.withValues(alpha: 0.58)
            : RpPalette.paper50);

    final Color accentText =
        (isLight || hex == null) ? RpPalette.graphite900 : RpPalette.paper50;

    final Color primaryCtaBg = hex ??
        (isLight
            ? RpPalette.graphite900.withValues(alpha: 0.92)
            : RpPalette.paper50);

    final Color primaryCtaInk = hex == null
        ? (isLight ? RpPalette.paper50 : RpPalette.graphite900)
        : (ThemeData.estimateBrightnessForColor(primaryCtaBg) ==
                Brightness.light
            ? RpPalette.graphite900
            : RpPalette.paper50);

    return RpTokens(
      preset: preset,
      accent: accent,
      isLight: isLight,
      scaffold: scaffold,
      cardBg: cardBg,
      elevatedGlass: elevatedGlass,
      sheetBg: sheetBg,
      navBg: navBg,
      primaryInk: primaryInk,
      mutedInk: mutedInk,
      hairline: hairline,
      blurSigma: blurSigma,
      accentFill: accentFill,
      accentBorder: accentBorder,
      accentText: accentText,
      primaryCtaBg: primaryCtaBg,
      primaryCtaInk: primaryCtaInk,
      danger: RpPalette.crimson600,
      warning: RpPalette.amber400,
    );
  }

  ThemeData toThemeData({bool largeText = false}) {
    final scale = largeText ? 1.125 : 1.0;
    return ThemeData(
      useMaterial3: true,
      brightness: isLight ? Brightness.light : Brightness.dark,
      fontFamily: 'Roboto',
      scaffoldBackgroundColor: scaffold,
      colorScheme: ColorScheme(
        brightness: isLight ? Brightness.light : Brightness.dark,
        primary: primaryCtaBg,
        onPrimary: primaryCtaInk,
        secondary: accentFill,
        onSecondary: accentText,
        error: danger,
        onError: RpPalette.paper50,
        surface: cardBg,
        onSurface: primaryInk,
      ),
      dividerColor: hairline,
      textTheme: TextTheme(
        displaySmall: TextStyle(
          fontSize: 40 * scale,
          fontWeight: FontWeight.w600,
          color: primaryInk,
          height: 1.12,
        ),
        titleLarge: TextStyle(
          fontSize: 20 * scale,
          fontWeight: FontWeight.w600,
          color: primaryInk,
          height: 1.25,
        ),
        titleMedium: TextStyle(
          fontSize: 17 * scale,
          fontWeight: FontWeight.w500,
          color: primaryInk,
          height: 1.3,
        ),
        bodyLarge: TextStyle(
          fontSize: 16 * scale,
          fontWeight: FontWeight.w400,
          color: primaryInk,
          height: 1.4,
        ),
        bodyMedium: TextStyle(
          fontSize: 16 * scale,
          fontWeight: FontWeight.w400,
          color: mutedInk,
          height: 1.4,
        ),
        bodySmall: TextStyle(
          fontSize: 14 * scale,
          fontWeight: FontWeight.w400,
          color: mutedInk,
          height: 1.35,
        ),
        labelLarge: TextStyle(
          fontSize: 15 * scale,
          fontWeight: FontWeight.w600,
          color: primaryInk,
        ),
      ),
      switchTheme: SwitchThemeData(
        thumbColor: WidgetStateProperty.resolveWith((states) {
          if (states.contains(WidgetState.selected)) {
            return primaryCtaInk;
          }
          return mutedInk;
        }),
        trackColor: WidgetStateProperty.resolveWith((states) {
          if (states.contains(WidgetState.selected)) {
            return primaryCtaBg;
          }
          return elevatedGlass;
        }),
      ),
    );
  }
}
