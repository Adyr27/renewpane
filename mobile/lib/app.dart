import 'package:flutter/material.dart';
import 'screens/shell.dart';
import 'state/app_controller.dart';
import 'state/app_scope.dart';
import 'theme/rp_tokens.dart';

class RenewpaneApp extends StatefulWidget {
  const RenewpaneApp({super.key, required this.controller});

  final AppController controller;

  @override
  State<RenewpaneApp> createState() => _RenewpaneAppState();
}

class _RenewpaneAppState extends State<RenewpaneApp>
    with WidgetsBindingObserver {
  ThemeData? _cachedTheme;
  (bool, SurfaceStyle, GlassAccentId, bool)? _cachedThemeKey;

  @override
  void initState() {
    super.initState();
    WidgetsBinding.instance.addObserver(this);
    widget.controller.addListener(_onControllerChanged);
    widget.controller.setSystemBrightness(
      WidgetsBinding.instance.platformDispatcher.platformBrightness,
    );
    _syncThemeIfNeeded();
  }

  @override
  void didUpdateWidget(covariant RenewpaneApp oldWidget) {
    super.didUpdateWidget(oldWidget);
    if (oldWidget.controller != widget.controller) {
      oldWidget.controller.removeListener(_onControllerChanged);
      widget.controller.addListener(_onControllerChanged);
      _syncThemeIfNeeded();
    }
  }

  @override
  void dispose() {
    widget.controller.removeListener(_onControllerChanged);
    WidgetsBinding.instance.removeObserver(this);
    super.dispose();
  }

  @override
  void didChangePlatformBrightness() {
    widget.controller.setSystemBrightness(
      WidgetsBinding.instance.platformDispatcher.platformBrightness,
    );
  }

  bool _syncThemeIfNeeded() {
    final c = widget.controller;
    final nextKey = (
      c.tokens.isLight,
      c.tokens.surfaceStyle,
      c.tokens.accent,
      c.settings.largeText,
    );
    if (_cachedTheme != null && _cachedThemeKey == nextKey) {
      return false;
    }
    _cachedThemeKey = nextKey;
    _cachedTheme = c.tokens.toThemeData(largeText: c.settings.largeText);
    return true;
  }

  void _onControllerChanged() {
    // Only rebuild MaterialApp when ThemeData actually changes (never on tab
    // switches, bill filters, or FPS HUD toggles -> eliminates 200ms AnimatedTheme
    // rebuild storms across the widget tree!).
    if (_syncThemeIfNeeded() && mounted) {
      setState(() {});
    }
  }

  @override
  Widget build(BuildContext context) {
    _syncThemeIfNeeded();
    return AppScope(
      controller: widget.controller,
      child: MaterialApp(
        title: 'Renewpane',
        debugShowCheckedModeBanner: false,
        theme: _cachedTheme,
        themeAnimationDuration: Duration.zero,
        builder: (context, child) {
          final media = MediaQuery.of(context);
          final clampedScaler = media.textScaler.clamp(
            minScaleFactor: 0.85,
            maxScaleFactor: 1.3,
          );
          return MediaQuery(
            data: media.copyWith(textScaler: clampedScaler),
            child: child ?? const SizedBox.shrink(),
          );
        },
        home: const AppShell(),
      ),
    );
  }
}
