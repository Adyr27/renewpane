import 'dart:io' show Platform;
import 'dart:math' as math;
import 'package:flutter/material.dart';
import 'package:flutter_svg/flutter_svg.dart';
import '../core/ffi/dto.dart';
import '../theme/rp_tokens.dart';

/// High-performance pre-compiled SVG PictureInfo registry.
/// Honors WCAG-verified darkHex / lightHex overrides from Rust FFI catalog.icons.
/// Renders cached GPU-ready PictureInfo via CustomPaint — zero XML parsing on scroll!
class IconRegistry {
  IconRegistry._();

  static CatalogIconBundle? bundle;
  static final Map<String, String> _svgCache = {};
  static final Map<String, PictureInfo> _pictureCache = {};
  static final Map<String, Future<PictureInfo>> _inFlight = {};
  static final List<VoidCallback> _listeners = [];

  static void install(CatalogIconBundle data) {
    disposePictures();
    bundle = data;
    _svgCache.clear();
  }

  static void disposePictures() {
    for (final info in _pictureCache.values) {
      info.picture.dispose();
    }
    _pictureCache.clear();
    _inFlight.clear();
  }

  static String? resolvedHexFor(
    String slug, {
    required bool isLight,
    required Color fallbackInk,
  }) {
    final b = bundle;
    if (b == null) return null;
    final entry = b.bySlug[slug] ?? b.bySlug['icon-wallet'];
    if (entry == null) return null;

    final overrideHex = isLight ? entry.lightHex : entry.darkHex;
    if (overrideHex != null && overrideHex.isNotEmpty) {
      return overrideHex;
    }

    final official = entry.officialHex;
    if (official != null && official.isNotEmpty) {
      final lum = _relativeLuminance(official);
      if (!isLight && lum < 0.08) {
        return _colorToHex(fallbackInk);
      }
      if (isLight && lum > 0.85) {
        return _colorToHex(fallbackInk);
      }
      return official;
    }
    return _colorToHex(fallbackInk);
  }

  static String? svgFor(
    String slug, {
    required bool isLight,
    required Color fallbackInk,
  }) {
    final b = bundle;
    if (b == null) return null;
    final entry = b.bySlug[slug] ?? b.bySlug['icon-wallet'];
    if (entry == null) return null;
    final hex = resolvedHexFor(slug, isLight: isLight, fallbackInk: fallbackInk) ??
        _colorToHex(fallbackInk);
    final key = '$slug|$hex';
    return _svgCache.putIfAbsent(key, () => entry.toSvgString(fillHex: hex));
  }

  static String _cacheKey(String slug, String hex) => '$slug|$hex';

  static PictureInfo? getCachedPicture(
    String slug, {
    required bool isLight,
    required Color fallbackInk,
  }) {
    final hex = resolvedHexFor(slug, isLight: isLight, fallbackInk: fallbackInk);
    if (hex == null) return null;
    return _pictureCache[_cacheKey(slug, hex)];
  }

  static Future<PictureInfo?> loadPicture(
    String slug, {
    required bool isLight,
    required Color fallbackInk,
  }) async {
    final hex = resolvedHexFor(slug, isLight: isLight, fallbackInk: fallbackInk);
    if (hex == null) return null;
    final key = _cacheKey(slug, hex);
    final existing = _pictureCache[key];
    if (existing != null) return existing;

    final pending = _inFlight[key];
    if (pending != null) return pending;

    final svg = svgFor(slug, isLight: isLight, fallbackInk: fallbackInk);
    if (svg == null) return null;

    final future = vg.loadPicture(SvgStringLoader(svg), null).then((info) {
      _inFlight.remove(key);
      _pictureCache[key] = info;
      return info;
    }).catchError((Object e) {
      _inFlight.remove(key);
      throw e;
    });
    _inFlight[key] = future;
    return future;
  }

  static PictureInfo? getCachedLogo({
    required bool isLight,
    required bool micro,
  }) {
    final key = '__logo__|${isLight ? 'L' : 'D'}|${micro ? 'm' : 'f'}';
    return _pictureCache[key];
  }

  static Future<PictureInfo?> loadLogo({
    required bool isLight,
    required bool micro,
  }) async {
    final b = bundle;
    if (b == null) return null;
    final key = '__logo__|${isLight ? 'L' : 'D'}|${micro ? 'm' : 'f'}';
    final existing = _pictureCache[key];
    if (existing != null) return existing;
    final pending = _inFlight[key];
    if (pending != null) return pending;

    final svg = micro
        ? (isLight ? b.microLight : b.microDark)
        : (isLight ? b.svgLight : b.svgDark);
    final future = vg.loadPicture(SvgStringLoader(svg), null).then((info) {
      _inFlight.remove(key);
      _pictureCache[key] = info;
      return info;
    }).catchError((Object e) {
      _inFlight.remove(key);
      throw e;
    });
    _inFlight[key] = future;
    return future;
  }

  /// Pre-compiles Eclipse Fold logos + all 40 custom icons + all 87 brand icons
  /// into GPU-ready PictureInfo objects asynchronously in batches of 6 per frame
  /// so boot and theme toggling never stall the UI thread on budget devices.
  static Future<void> prewarmCommonIcons({
    required bool isLight,
    required Color fallbackInk,
  }) async {
    final b = bundle;
    if (b == null) return;
    await Future.wait([
      loadLogo(isLight: isLight, micro: true).then((_) {}).catchError((_) {}),
      loadLogo(isLight: isLight, micro: false).then((_) {}).catchError((_) {}),
    ]);
    final slugs = b.bySlug.keys.toList(growable: false);
    final yieldBetweenBatches = !Platform.environment.containsKey('FLUTTER_TEST');
    const int batchSize = 6;
    for (int i = 0; i < slugs.length; i += batchSize) {
      final end = math.min(i + batchSize, slugs.length);
      final batch = <Future<void>>[
        for (int j = i; j < end; j++)
          loadPicture(slugs[j], isLight: isLight, fallbackInk: fallbackInk)
              .then((_) {})
              .catchError((_) {}),
      ];
      await Future.wait(batch);
      if (yieldBetweenBatches && end < slugs.length) {
        await Future<void>.delayed(Duration.zero);
      }
    }
    for (final cb in List<VoidCallback>.from(_listeners)) {
      cb();
    }
  }

  /// Pre-compiles all 87 brand icons for both light and dark modes (used by contact sheets).
  static Future<void> prewarmAllBrandIconsBothModes({
    required Color darkInk,
    required Color lightInk,
  }) async {
    await Future.wait([
      prewarmCommonIcons(isLight: false, fallbackInk: darkInk),
      prewarmCommonIcons(isLight: true, fallbackInk: lightInk),
    ]);
  }

  static List<String> allBrandSlugs() {
    final b = bundle;
    if (b == null) return const [];
    final customSet = b.custom.map((c) => c.slug).toSet();
    final brands = b.bySlug.keys.where((s) => !customSet.contains(s)).toList()
      ..sort();
    return brands;
  }

  static double _relativeLuminance(String hex) {
    final clean = hex.replaceFirst('#', '');
    if (clean.length != 6) return 0.5;
    final r = (int.tryParse(clean.substring(0, 2), radix: 16) ?? 255) / 255.0;
    final g = (int.tryParse(clean.substring(2, 4), radix: 16) ?? 255) / 255.0;
    final b = (int.tryParse(clean.substring(4, 6), radix: 16) ?? 255) / 255.0;
    return 0.2126 * math.pow(r, 2.2) +
        0.7152 * math.pow(g, 2.2) +
        0.0722 * math.pow(b, 2.2);
  }

  static String _colorToHex(Color c) =>
      '#${c.toARGB32().toRadixString(16).padLeft(8, '0').substring(2).toUpperCase()}';
}

class CachedSvgPainter extends CustomPainter {
  const CachedSvgPainter(this.info);

  final PictureInfo info;

  @override
  void paint(Canvas canvas, Size size) {
    final src = info.size;
    if (src.width <= 0 || src.height <= 0 || size.isEmpty) return;
    final scaleX = size.width / src.width;
    final scaleY = size.height / src.height;
    final scale = math.min(scaleX, scaleY);
    final dx = (size.width - src.width * scale) * 0.5;
    final dy = (size.height - src.height * scale) * 0.5;
    canvas.save();
    canvas.translate(dx, dy);
    canvas.scale(scale, scale);
    canvas.drawPicture(info.picture);
    canvas.restore();
  }

  @override
  bool shouldRepaint(covariant CachedSvgPainter oldDelegate) =>
      oldDelegate.info.picture != info.picture;
}

class BrandIcon extends StatefulWidget {
  const BrandIcon({
    super.key,
    required this.slug,
    required this.tokens,
    this.size = 32,
    this.color,
  });

  final String slug;
  final RpTokens tokens;
  final double size;
  final Color? color;

  @override
  State<BrandIcon> createState() => _BrandIconState();
}

class _BrandIconState extends State<BrandIcon> {
  PictureInfo? _info;
  String? _loadedKey;

  String get _currentKey {
    final fallback = widget.color ?? widget.tokens.primaryInk;
    final hex = IconRegistry.resolvedHexFor(
          widget.slug,
          isLight: widget.tokens.isLight,
          fallbackInk: fallback,
        ) ??
        '';
    return '${widget.slug}|$hex';
  }

  @override
  void initState() {
    super.initState();
    _resolve();
  }

  @override
  void didUpdateWidget(covariant BrandIcon oldWidget) {
    super.didUpdateWidget(oldWidget);
    if (oldWidget.slug != widget.slug ||
        oldWidget.tokens.isLight != widget.tokens.isLight ||
        oldWidget.color != widget.color) {
      _resolve();
    }
  }

  void _resolve() {
    final fallback = widget.color ?? widget.tokens.primaryInk;
    final key = _currentKey;
    final cached = IconRegistry.getCachedPicture(
      widget.slug,
      isLight: widget.tokens.isLight,
      fallbackInk: fallback,
    );
    if (cached != null) {
      _info = cached;
      _loadedKey = key;
      return;
    }
    _info = null;
    _loadedKey = key;
    IconRegistry.loadPicture(
      widget.slug,
      isLight: widget.tokens.isLight,
      fallbackInk: fallback,
    ).then((loaded) {
      if (mounted && _loadedKey == key && loaded != null) {
        setState(() => _info = loaded);
      }
    }).catchError((_) {});
  }

  @override
  Widget build(BuildContext context) {
    final info = _info;
    if (info == null) {
      return SizedBox(width: widget.size, height: widget.size);
    }
    return CustomPaint(
      size: Size.square(widget.size),
      painter: CachedSvgPainter(info),
    );
  }
}

class EclipseFoldLogo extends StatefulWidget {
  const EclipseFoldLogo({
    super.key,
    required this.tokens,
    this.size = 28,
    this.micro = true,
  });

  final RpTokens tokens;
  final double size;
  final bool micro;

  @override
  State<EclipseFoldLogo> createState() => _EclipseFoldLogoState();
}

class _EclipseFoldLogoState extends State<EclipseFoldLogo> {
  PictureInfo? _info;
  String? _loadedKey;

  @override
  void initState() {
    super.initState();
    _resolve();
  }

  @override
  void didUpdateWidget(covariant EclipseFoldLogo oldWidget) {
    super.didUpdateWidget(oldWidget);
    if (oldWidget.tokens.isLight != widget.tokens.isLight ||
        oldWidget.micro != widget.micro) {
      _resolve();
    }
  }

  void _resolve() {
    final key = '${widget.tokens.isLight}|${widget.micro}';
    final cached = IconRegistry.getCachedLogo(
      isLight: widget.tokens.isLight,
      micro: widget.micro,
    );
    if (cached != null) {
      _info = cached;
      _loadedKey = key;
      return;
    }
    _loadedKey = key;
    IconRegistry.loadLogo(
      isLight: widget.tokens.isLight,
      micro: widget.micro,
    ).then((loaded) {
      if (mounted && _loadedKey == key && loaded != null) {
        setState(() => _info = loaded);
      }
    }).catchError((_) {});
  }

  @override
  Widget build(BuildContext context) {
    final info = _info;
    if (info == null) {
      return SizedBox(width: widget.size, height: widget.size);
    }
    return CustomPaint(
      size: Size.square(widget.size),
      painter: CachedSvgPainter(info),
    );
  }
}
