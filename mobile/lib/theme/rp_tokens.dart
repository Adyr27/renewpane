import 'package:flutter/material.dart';
import 'rp_palette.dart';

enum RpThemeMode {
  light('light', 'Light'),
  dark('dark', 'Dark'),
  system('system', 'System');

  const RpThemeMode(this.wire, this.label);
  final String wire;
  final String label;

  static RpThemeMode parse(String raw) {
    return RpThemeMode.values.firstWhere(
      (e) => e.wire == raw,
      orElse: () => RpThemeMode.dark,
    );
  }
}

enum SurfaceStyle {
  liquidGlass('liquid_glass', 'Liquid Glass'),
  cleanMatte('clean_matte', 'Clean Matte');

  const SurfaceStyle(this.wire, this.label);
  final String wire;
  final String label;

  static SurfaceStyle parse(String raw) {
    return SurfaceStyle.values.firstWhere(
      (e) => e.wire == raw,
      orElse: () => SurfaceStyle.liquidGlass,
    );
  }
}

/// Legacy v1.3 4-preset enum retained only for JSON/FFI backwards compatibility.
enum GlassPresetId {
  liquidGlass('liquid_glass', 'Liquid Glass', RpThemeMode.dark, SurfaceStyle.liquidGlass),
  smokedObsidian('smoked_obsidian', 'Smoked Obsidian', RpThemeMode.dark, SurfaceStyle.cleanMatte),
  warmPaper('warm_paper', 'Warm Paper', RpThemeMode.light, SurfaceStyle.liquidGlass),
  stoneStudio('stone_studio', 'Stone Studio', RpThemeMode.light, SurfaceStyle.cleanMatte);

  const GlassPresetId(this.wire, this.label, this.themeMode, this.surfaceStyle);
  final String wire;
  final String label;
  final RpThemeMode themeMode;
  final SurfaceStyle surfaceStyle;

  bool get isLight => themeMode == RpThemeMode.light;

  static GlassPresetId parse(String raw) {
    return GlassPresetId.values.firstWhere(
      (e) => e.wire == raw,
      orElse: () => GlassPresetId.liquidGlass,
    );
  }

  static GlassPresetId fromAppearance(RpThemeMode mode, SurfaceStyle surface) {
    final isLight = mode == RpThemeMode.light;
    if (isLight) {
      return surface == SurfaceStyle.liquidGlass
          ? GlassPresetId.warmPaper
          : GlassPresetId.stoneStudio;
    }
    return surface == SurfaceStyle.liquidGlass
        ? GlassPresetId.liquidGlass
        : GlassPresetId.smokedObsidian;
  }
}

enum GlassAccentId {
  clearGlass('clear_glass', 'Clear Glass', null),
  coral('coral', 'Coral', RpPalette.coral500),
  sage('sage', 'Sage', RpPalette.sage500),
  sky('sky', 'Sky', RpPalette.sky500),
  amber('amber', 'Amber', RpPalette.amber400);

  const GlassAccentId(this.wire, this.label, this.color);
  final String wire;
  final String label;
  final Color? color;

  String get shortLabel => this == GlassAccentId.clearGlass ? 'Clear' : label;

  static GlassAccentId parse(String raw) {
    if (raw == 'liquid_glass') return GlassAccentId.clearGlass;
    return GlassAccentId.values.firstWhere(
      (e) => e.wire == raw,
      orElse: () => GlassAccentId.clearGlass,
    );
  }
}

class RpTokens {
  const RpTokens({
    required this.themeMode,
    required this.surfaceStyle,
    required this.preset,
    required this.accent,
    required this.isLight,
    required this.scaffold,
    required this.ambientOrbA,
    required this.ambientOrbB,
    required this.cardBg,
    required this.cardFillTop,
    required this.cardFillBottom,
    required this.specularRimTopLeft,
    required this.specularRimBottomRight,
    required this.innerHighlightTop,
    required this.cardShadowColor,
    required this.cardShadowBlur,
    required this.cardShadowOffsetY,
    required this.elevatedGlass,
    required this.iconWellBg,
    required this.iconWellRim,
    required this.sheetBg,
    required this.navBg,
    required this.primaryInk,
    required this.mutedInk,
    required this.hairline,
    required this.blurSigma,
    required this.sheetBlurSigma,
    required this.accentFill,
    required this.accentBorder,
    required this.accentText,
    required this.primaryCtaBase,
    required this.primaryCtaTint,
    required this.primaryCtaBg,
    required this.primaryCtaRim,
    required this.primaryCtaInk,
    required this.danger,
    required this.warning,
  });

  final RpThemeMode themeMode;
  final SurfaceStyle surfaceStyle;
  final GlassPresetId preset;
  final GlassAccentId accent;
  final bool isLight;

  bool get isLiquidGlass => surfaceStyle == SurfaceStyle.liquidGlass;

  final Color scaffold;
  final Color ambientOrbA;
  final Color ambientOrbB;

  /// Composite fallback color for solid inputs/widgets.
  final Color cardBg;
  final Color cardFillTop;
  final Color cardFillBottom;
  final Color specularRimTopLeft;
  final Color specularRimBottomRight;
  final Color innerHighlightTop;
  final Color cardShadowColor;
  final double cardShadowBlur;
  final double cardShadowOffsetY;

  final Color elevatedGlass;
  final Color iconWellBg;
  final Color iconWellRim;
  final Color sheetBg;
  final Color navBg;
  final Color primaryInk;
  final Color mutedInk;
  final Color hairline;
  final double blurSigma;
  final double sheetBlurSigma;

  final Color accentFill;
  final Color accentBorder;
  final Color accentText;

  final Color primaryCtaBase;
  final Color primaryCtaTint;
  final Color primaryCtaBg;
  final Color primaryCtaRim;
  final Color primaryCtaInk;

  final Color danger;
  final Color warning;

  static const double cardRadius = 16.0;
  static const double sheetRadius = 26.0;
  static const double navRadius = 28.0;
  static const double chipRadius = 12.0;

  /// Backwards-compatible resolver from legacy preset enum.
  factory RpTokens.resolve(GlassPresetId preset, GlassAccentId accent) {
    return RpTokens.resolveAppearance(
      preset.themeMode,
      preset.surfaceStyle,
      accent,
    );
  }

  /// Canonical v2.0.0 resolver using decoupled Mode x Surface x Glass Accent.
  factory RpTokens.resolveAppearance(
    RpThemeMode themeMode,
    SurfaceStyle surfaceStyle,
    GlassAccentId accent, {
    Brightness systemBrightness = Brightness.dark,
  }) {
    final isLight = switch (themeMode) {
      RpThemeMode.light => true,
      RpThemeMode.dark => false,
      RpThemeMode.system => systemBrightness == Brightness.light,
    };
    final isGlass = surfaceStyle == SurfaceStyle.liquidGlass;
    final effectiveMode = isLight ? RpThemeMode.light : RpThemeMode.dark;
    final preset = GlassPresetId.fromAppearance(effectiveMode, surfaceStyle);

    late final Color scaffold;
    late final Color ambientOrbA;
    late final Color ambientOrbB;
    late final Color cardFillTop;
    late final Color cardFillBottom;
    late final Color specularRimTopLeft;
    late final Color specularRimBottomRight;
    late final Color innerHighlightTop;
    late final Color cardShadowColor;
    late final double cardShadowBlur;
    late final double cardShadowOffsetY;
    late final Color elevatedGlass;
    late final Color iconWellBg;
    late final Color iconWellRim;
    late final Color navBg;
    late final Color sheetBg;
    late final Color primaryInk;
    late final Color mutedInk;
    late final Color hairline;
    late final double blurSigma;
    late final double sheetBlurSigma;

    if (!isLight && isGlass) {
      // Dark + Liquid Glass (sculpted obsidian depth + crystal translucency)
      scaffold = const Color(0xFF0E0D0C);
      ambientOrbA = const Color(0xFF352F28).withValues(alpha: 0.65);
      ambientOrbB = const Color(0xFF232830).withValues(alpha: 0.55);
      cardFillTop = const Color(0xFF2E2B27).withValues(alpha: 0.44);
      cardFillBottom = const Color(0xFF1A1917).withValues(alpha: 0.36);
      specularRimTopLeft = RpPalette.paper50.withValues(alpha: 0.30);
      specularRimBottomRight = RpPalette.paper50.withValues(alpha: 0.12);
      innerHighlightTop = RpPalette.paper50.withValues(alpha: 0.08);
      cardShadowColor = const Color(0xFF000000).withValues(alpha: 0.32);
      cardShadowBlur = 12.0;
      cardShadowOffsetY = 5.0;
      elevatedGlass = const Color(0xFF262421).withValues(alpha: 0.68);
      iconWellBg = RpPalette.paper50.withValues(alpha: 0.09);
      iconWellRim = RpPalette.paper50.withValues(alpha: 0.18);
      navBg = const Color(0xFF141312).withValues(alpha: 0.18);
      sheetBg = const Color(0xFF171614).withValues(alpha: 0.72);
      primaryInk = RpPalette.paper50;
      mutedInk = RpPalette.stone300;
      hairline = RpPalette.paper50.withValues(alpha: 0.14);
      blurSigma = 20.0;
      sheetBlurSigma = 22.0;
    } else if (!isLight && !isGlass) {
      // Dark + Clean Matte
      scaffold = const Color(0xFF141312);
      ambientOrbA = Colors.transparent;
      ambientOrbB = Colors.transparent;
      cardFillTop = const Color(0xFF1C1B19);
      cardFillBottom = const Color(0xFF1C1B19);
      specularRimTopLeft = RpPalette.paper50.withValues(alpha: 0.09);
      specularRimBottomRight = RpPalette.paper50.withValues(alpha: 0.09);
      innerHighlightTop = Colors.transparent;
      cardShadowColor = const Color(0xFF000000).withValues(alpha: 0.18);
      cardShadowBlur = 8.0;
      cardShadowOffsetY = 2.0;
      elevatedGlass = const Color(0xFF252421);
      iconWellBg = const Color(0xFF252421);
      iconWellRim = RpPalette.paper50.withValues(alpha: 0.09);
      navBg = const Color(0xFF1C1B19);
      sheetBg = const Color(0xFF1C1B19).withValues(alpha: 0.99);
      primaryInk = RpPalette.paper50;
      mutedInk = RpPalette.stone300;
      hairline = RpPalette.paper50.withValues(alpha: 0.09);
      blurSigma = 0.0;
      sheetBlurSigma = 0.0;
    } else if (isLight && isGlass) {
      // Light + Liquid Glass (luminous alabaster studio depth + frosted crystal)
      scaffold = const Color(0xFFE6E0D6);
      ambientOrbA = const Color(0xFFFFFFFF).withValues(alpha: 0.85);
      ambientOrbB = const Color(0xFFCFC6B8).withValues(alpha: 0.65);
      cardFillTop = const Color(0xFFFFFFFF).withValues(alpha: 0.60);
      cardFillBottom = const Color(0xFFFAF8F4).withValues(alpha: 0.44);
      specularRimTopLeft = const Color(0xFFFFFFFF).withValues(alpha: 0.94);
      specularRimBottomRight = RpPalette.graphite900.withValues(alpha: 0.14);
      innerHighlightTop = const Color(0xFFFFFFFF).withValues(alpha: 0.32);
      cardShadowColor = RpPalette.graphite900.withValues(alpha: 0.08);
      cardShadowBlur = 12.0;
      cardShadowOffsetY = 5.0;
      elevatedGlass = const Color(0xFFFFFFFF).withValues(alpha: 0.62);
      iconWellBg = const Color(0xFFFFFFFF).withValues(alpha: 0.64);
      iconWellRim = RpPalette.graphite900.withValues(alpha: 0.11);
      navBg = const Color(0xFFFFFFFF).withValues(alpha: 0.36);
      sheetBg = const Color(0xFFF8F6F1).withValues(alpha: 0.74);
      primaryInk = RpPalette.graphite950;
      mutedInk = RpPalette.graphite800;
      hairline = RpPalette.graphite900.withValues(alpha: 0.14);
      blurSigma = 18.0;
      sheetBlurSigma = 22.0;
    } else {
      // Light + Clean Matte
      scaffold = RpPalette.paper100;
      ambientOrbA = Colors.transparent;
      ambientOrbB = Colors.transparent;
      cardFillTop = RpPalette.paper50;
      cardFillBottom = RpPalette.paper50;
      specularRimTopLeft = RpPalette.graphite900.withValues(alpha: 0.14);
      specularRimBottomRight = RpPalette.graphite900.withValues(alpha: 0.14);
      innerHighlightTop = Colors.transparent;
      cardShadowColor = RpPalette.graphite900.withValues(alpha: 0.05);
      cardShadowBlur = 6.0;
      cardShadowOffsetY = 2.0;
      elevatedGlass = const Color(0xFFE7E2D8);
      iconWellBg = const Color(0xFFE7E2D8);
      iconWellRim = RpPalette.graphite900.withValues(alpha: 0.14);
      navBg = RpPalette.paper50;
      sheetBg = RpPalette.paper50.withValues(alpha: 0.99);
      primaryInk = RpPalette.graphite950;
      mutedInk = RpPalette.graphite800;
      hairline = RpPalette.graphite900.withValues(alpha: 0.14);
      blurSigma = 0.0;
      sheetBlurSigma = 0.0;
    }

    final cardBg = Color.alphaBlend(cardFillBottom, scaffold);

    // Verified Blueprint §5.2B — all 5 translucent glass accents (>= 12.0:1 ink).
    late final Color accentFill;
    late final Color accentBorder;
    late final Color accentText;
    late final Color primaryCtaBase;
    late final Color primaryCtaTint;
    late final Color primaryCtaRim;
    late final Color primaryCtaInk;

    if (!isLight) {
      accentText = const Color(0xFFFFFFFF);
      primaryCtaInk = const Color(0xFFFFFFFF);
      switch (accent) {
        case GlassAccentId.clearGlass:
          accentFill = const Color(0xFFFFFFFF).withValues(alpha: 0.14);
          accentBorder = const Color(0xFFFFFFFF).withValues(alpha: 0.38);
          primaryCtaBase = const Color(0xFF171614).withValues(alpha: 0.86);
          primaryCtaTint = RpPalette.paper50.withValues(alpha: 0.13);
          primaryCtaRim = RpPalette.paper50.withValues(alpha: 0.42);
        case GlassAccentId.coral:
          accentFill = RpPalette.coral500.withValues(alpha: 0.22);
          accentBorder = RpPalette.coral500.withValues(alpha: 0.72);
          primaryCtaBase = const Color(0xFF171614).withValues(alpha: 0.86);
          primaryCtaTint = RpPalette.coral500.withValues(alpha: 0.26);
          primaryCtaRim = RpPalette.coral500.withValues(alpha: 0.82);
        case GlassAccentId.sage:
          accentFill = RpPalette.sage500.withValues(alpha: 0.24);
          accentBorder = RpPalette.sage500.withValues(alpha: 0.72);
          primaryCtaBase = const Color(0xFF171614).withValues(alpha: 0.86);
          primaryCtaTint = RpPalette.sage500.withValues(alpha: 0.28);
          primaryCtaRim = RpPalette.sage500.withValues(alpha: 0.82);
        case GlassAccentId.sky:
          accentFill = RpPalette.sky500.withValues(alpha: 0.22);
          accentBorder = RpPalette.sky500.withValues(alpha: 0.72);
          primaryCtaBase = const Color(0xFF171614).withValues(alpha: 0.86);
          primaryCtaTint = RpPalette.sky500.withValues(alpha: 0.26);
          primaryCtaRim = RpPalette.sky500.withValues(alpha: 0.82);
        case GlassAccentId.amber:
          accentFill = RpPalette.amber400.withValues(alpha: 0.18);
          accentBorder = RpPalette.amber400.withValues(alpha: 0.72);
          primaryCtaBase = const Color(0xFF171614).withValues(alpha: 0.86);
          primaryCtaTint = RpPalette.amber400.withValues(alpha: 0.20);
          primaryCtaRim = RpPalette.amber400.withValues(alpha: 0.82);
      }
    } else {
      accentText = RpPalette.graphite950;
      switch (accent) {
        case GlassAccentId.clearGlass:
          accentFill = const Color(0xFFFFFFFF).withValues(alpha: 0.78);
          accentBorder = RpPalette.graphite900.withValues(alpha: 0.26);
          primaryCtaBase =
              const Color(0xFFFFFFFF).withValues(alpha: isGlass ? 0.78 : 1.0);
          primaryCtaTint =
              const Color(0xFFF3F1EC).withValues(alpha: isGlass ? 0.66 : 1.0);
          primaryCtaRim = isGlass
              ? const Color(0xFFFFFFFF).withValues(alpha: 0.95)
              : const Color(0xFF1F1E1C).withValues(alpha: 0.18);
          primaryCtaInk = const Color(0xFF141312);
        case GlassAccentId.coral:
          accentFill = RpPalette.coral500.withValues(alpha: 0.16);
          accentBorder = RpPalette.coral500.withValues(alpha: 0.74);
          primaryCtaBase = const Color(0xFFFFFFFF).withValues(alpha: 0.74);
          primaryCtaTint = RpPalette.coral500.withValues(alpha: 0.20);
          primaryCtaRim = RpPalette.coral500.withValues(alpha: 0.82);
          primaryCtaInk = RpPalette.graphite950;
        case GlassAccentId.sage:
          accentFill = RpPalette.sage500.withValues(alpha: 0.18);
          accentBorder = RpPalette.sage500.withValues(alpha: 0.74);
          primaryCtaBase = const Color(0xFFFFFFFF).withValues(alpha: 0.74);
          primaryCtaTint = RpPalette.sage500.withValues(alpha: 0.22);
          primaryCtaRim = RpPalette.sage500.withValues(alpha: 0.82);
          primaryCtaInk = RpPalette.graphite950;
        case GlassAccentId.sky:
          accentFill = RpPalette.sky500.withValues(alpha: 0.18);
          accentBorder = RpPalette.sky500.withValues(alpha: 0.74);
          primaryCtaBase = const Color(0xFFFFFFFF).withValues(alpha: 0.74);
          primaryCtaTint = RpPalette.sky500.withValues(alpha: 0.22);
          primaryCtaRim = RpPalette.sky500.withValues(alpha: 0.82);
          primaryCtaInk = RpPalette.graphite950;
        case GlassAccentId.amber:
          accentFill = RpPalette.amber400.withValues(alpha: 0.20);
          accentBorder = RpPalette.amber400.withValues(alpha: 0.74);
          primaryCtaBase = const Color(0xFFFFFFFF).withValues(alpha: 0.74);
          primaryCtaTint = RpPalette.amber400.withValues(alpha: 0.24);
          primaryCtaRim = RpPalette.amber400.withValues(alpha: 0.82);
          primaryCtaInk = RpPalette.graphite950;
      }
    }

    final primaryCtaBg = Color.alphaBlend(primaryCtaTint, primaryCtaBase);

    return RpTokens(
      themeMode: themeMode,
      surfaceStyle: surfaceStyle,
      preset: preset,
      accent: accent,
      isLight: isLight,
      scaffold: scaffold,
      ambientOrbA: ambientOrbA,
      ambientOrbB: ambientOrbB,
      cardBg: cardBg,
      cardFillTop: cardFillTop,
      cardFillBottom: cardFillBottom,
      specularRimTopLeft: specularRimTopLeft,
      specularRimBottomRight: specularRimBottomRight,
      innerHighlightTop: innerHighlightTop,
      cardShadowColor: cardShadowColor,
      cardShadowBlur: cardShadowBlur,
      cardShadowOffsetY: cardShadowOffsetY,
      elevatedGlass: elevatedGlass,
      iconWellBg: iconWellBg,
      iconWellRim: iconWellRim,
      sheetBg: sheetBg,
      navBg: navBg,
      primaryInk: primaryInk,
      mutedInk: mutedInk,
      hairline: hairline,
      blurSigma: blurSigma,
      sheetBlurSigma: sheetBlurSigma,
      accentFill: accentFill,
      accentBorder: accentBorder,
      accentText: accentText,
      primaryCtaBase: primaryCtaBase,
      primaryCtaTint: primaryCtaTint,
      primaryCtaBg: primaryCtaBg,
      primaryCtaRim: primaryCtaRim,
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
        trackOutlineColor: WidgetStateProperty.resolveWith((states) {
          if (states.contains(WidgetState.selected)) {
            return primaryCtaRim;
          }
          return hairline;
        }),
      ),
    );
  }
}
