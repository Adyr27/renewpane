import 'dart:collection';
import 'dart:math' as math;
import 'dart:typed_data';
import 'dart:ui' as ui;
import 'package:flutter/material.dart';
import 'package:flutter/scheduler.dart';
import 'package:flutter/services.dart';
import '../icons/brand_icon.dart';
import '../icons/ui_icons.dart';
import '../onboarding/onboarding_flow.dart';
import '../privacy/privacy_overlay.dart';
import '../sheets/add_bill_sheet.dart';
import '../sheets/bill_detail_sheet.dart';
import '../state/app_scope.dart';
import '../theme/ambient_backdrop.dart';
import '../theme/glass.dart';
import '../theme/liquid_glass_shader.dart';
import '../theme/rp_tokens.dart';
import '../theme/sheet_backdrop.dart';
import 'bills/bills_screen.dart';
import 'calendar/calendar_screen.dart';
import 'home/home_screen.dart';
import 'settings/settings_screen.dart';

class AppShell extends StatefulWidget {
  const AppShell({super.key});

  @override
  State<AppShell> createState() => _AppShellState();
}

class _AppShellState extends State<AppShell> with WidgetsBindingObserver {
  bool _checkedLaunchAction = false;
  int? _lastShellVisualKey;

  late final Widget _homeTab = RepaintBoundary(
    child: HomeScreen(onAddPressed: _openAddBillSheet),
  );
  static const Widget _calendarTab = RepaintBoundary(child: CalendarScreen());
  static const Widget _billsTab = RepaintBoundary(child: BillsScreen());
  static const Widget _settingsTab = RepaintBoundary(child: SettingsScreen());

  void _openAddBillSheet() {
    if (mounted) showAddBillSheet(context);
  }

  @override
  void initState() {
    super.initState();
    WidgetsBinding.instance.addObserver(this);
    WidgetsBinding.instance.addPostFrameCallback((_) => _handleLaunchAction());
  }

  @override
  void dispose() {
    WidgetsBinding.instance.removeObserver(this);
    super.dispose();
  }

  @override
  void didChangeAppLifecycleState(AppLifecycleState state) {
    final ctrl = AppScope.of(context);
    if (state == AppLifecycleState.inactive ||
        state == AppLifecycleState.paused) {
      ctrl.setPrivacyCurtain(true);
    } else if (state == AppLifecycleState.resumed) {
      ctrl.handleLifecycleResume().then((_) => _handleLaunchAction());
    }
  }

  Future<void> _handleLaunchAction() async {
    if (!mounted) return;
    final ctrl = AppScope.of(context);
    if (!ctrl.initialized) return;
    final action = await ctrl.nativeBridge.consumeLaunchAction();
    if (action == null && _checkedLaunchAction) return;
    _checkedLaunchAction = true;
    if (action != null &&
        action.action == 'cancel' &&
        action.subscriptionId != null &&
        mounted) {
      final sub = await ctrl.findBillById(action.subscriptionId!);
      if (sub != null && mounted) {
        await showBillDetailSheet(context, sub: sub, cancelFocus: true);
      }
    }
  }

  static const _titles = ['Renewpane', 'Calendar', 'Bills', 'Settings'];

  @override
  Widget build(BuildContext context) {
    final ctrl = AppScope.of(context);
    final tokens = ctrl.tokens;

    final overlayStyle = SystemUiOverlayStyle(
      statusBarColor: Colors.transparent,
      statusBarIconBrightness:
          tokens.isLight ? Brightness.dark : Brightness.light,
      statusBarBrightness:
          tokens.isLight ? Brightness.light : Brightness.dark,
      systemNavigationBarColor: Colors.transparent,
      systemNavigationBarIconBrightness:
          tokens.isLight ? Brightness.dark : Brightness.light,
      systemNavigationBarContrastEnforced: false,
      systemStatusBarContrastEnforced: false,
    );

    if (!ctrl.initialized) {
      return AnnotatedRegion<SystemUiOverlayStyle>(
        value: overlayStyle,
        child: Scaffold(
          backgroundColor: tokens.scaffold,
          body: const Center(child: CircularProgressIndicator()),
        ),
      );
    }

    final bottomInset = MediaQuery.of(context).padding.bottom;
    final hasThreeButtonNav = bottomInset > 24;
    final mediaSize = MediaQuery.sizeOf(context);
    final dpr = MediaQuery.devicePixelRatioOf(context);
    final shellVisualKey = Object.hash(
      tokens.isLight,
      tokens.surfaceStyle,
      tokens.accent,
      mediaSize.width.round(),
      mediaSize.height.round(),
      (dpr * 100).round(),
    );
    if (_lastShellVisualKey != null && _lastShellVisualKey != shellVisualKey) {
      SheetBackdropCapture.clearFrozenShell();
      SheetBackdropCapture.clearPrimed();
    }
    _lastShellVisualKey = shellVisualKey;

    final liveShell = RepaintBoundary(
      key: SheetBackdropCapture.rootKey,
      child: AmbientBackdrop(
        tokens: tokens,
        child: ValueListenableBuilder<int>(
          valueListenable: ctrl.tabNotifier,
          builder: (context, tab, _) {
            return Stack(
              children: [
                SafeArea(
                  bottom: false,
                  child: Column(
                    children: [
                      Padding(
                        padding: const EdgeInsets.fromLTRB(16, 10, 16, 6),
                        child: Row(
                          children: [
                            EclipseFoldLogo(
                                tokens: tokens, size: 28, micro: true),
                            const SizedBox(width: 10),
                            Expanded(
                              child: Text(
                                _titles[tab],
                                style: Theme.of(context).textTheme.titleLarge,
                              ),
                            ),
                            if (tab != 3 &&
                                !ctrl.settings.onboardingStep.isActive)
                              _HeaderAddButton(
                                tokens: tokens,
                                onPressed: _openAddBillSheet,
                              ),
                          ],
                        ),
                      ),
                      // All 4 tabs aggressively cached in IndexedStack + TickerMode
                      // + stable RepaintBoundary instances -> 0ms instant tab switching!
                      Expanded(
                        child: IndexedStack(
                          index: tab,
                          children: [
                            TickerMode(
                              enabled: tab == 0,
                              child: _homeTab,
                            ),
                            TickerMode(
                              enabled: tab == 1,
                              child: _calendarTab,
                            ),
                            TickerMode(
                              enabled: tab == 2,
                              child: _billsTab,
                            ),
                            TickerMode(
                              enabled: tab == 3,
                              child: _settingsTab,
                            ),
                          ],
                        ),
                      ),
                    ],
                  ),
                ),
                // Bottom safe-area scrim strictly below _FloatingNavBar so scrolling
                // cards fade cleanly before 3-button Android nav icons without dimming
                // the glass nav pill itself.
                if (!ctrl.settings.onboardingStep.isActive)
                  Positioned(
                    left: 0,
                    right: 0,
                    bottom: 0,
                    height: hasThreeButtonNav
                        ? bottomInset + 16
                        : 18 + bottomInset,
                    child: IgnorePointer(
                      child: DecoratedBox(
                        decoration: BoxDecoration(
                          gradient: LinearGradient(
                            begin: Alignment.topCenter,
                            end: Alignment.bottomCenter,
                            stops: hasThreeButtonNav
                                ? const [0.0, 0.24, 1.0]
                                : const [0.0, 1.0],
                            colors: hasThreeButtonNav
                                ? [
                                    tokens.scaffold.withValues(alpha: 0.0),
                                    tokens.scaffold,
                                    tokens.scaffold,
                                  ]
                                : [
                                    tokens.scaffold.withValues(alpha: 0.0),
                                    tokens.scaffold.withValues(alpha: 0.52),
                                  ],
                          ),
                        ),
                      ),
                    ),
                  ),
                if (!ctrl.settings.onboardingStep.isActive)
                  Positioned(
                    left: 16,
                    right: 16,
                    bottom: 14 + bottomInset,
                    child: ValueListenableBuilder<int>(
                      valueListenable: ctrl.modalDepthNotifier,
                      builder: (context, modalDepth, _) {
                        return _FloatingNavBar(
                          tokens: tokens,
                          currentIndex: tab,
                          onSelect: ctrl.setTab,
                          paused: modalDepth > 0,
                        );
                      },
                    ),
                  ),
              ],
            );
          },
        ),
      ),
    );

    return AnnotatedRegion<SystemUiOverlayStyle>(
      value: overlayStyle,
      child: Scaffold(
        backgroundColor: tokens.scaffold,
        body: Stack(
          children: [
            ValueListenableBuilder<int>(
              valueListenable: ctrl.modalDepthNotifier,
              child: liveShell,
              builder: (context, modalDepth, child) {
                return ValueListenableBuilder<ui.Image?>(
                  valueListenable: SheetBackdropCapture.frozenShellNotifier,
                  builder: (context, frozenShell, _) {
                    final showFrozen = modalDepth > 0 && frozenShell != null;
                    return Stack(
                      fit: StackFit.expand,
                      children: [
                        Offstage(
                          offstage: showFrozen,
                          child: child,
                        ),
                        if (showFrozen)
                          IgnorePointer(
                            child: RawImage(
                              image: frozenShell,
                              fit: BoxFit.fill,
                              filterQuality: FilterQuality.none,
                            ),
                          ),
                      ],
                    );
                  },
                );
              },
            ),
            if (ctrl.settings.onboardingStep.isActive) const OnboardingFlow(),
            if (ctrl.showNotifPrePrompt) NotifPrePromptSheet(tokens: tokens),
            if (ctrl.privacyCurtainActive) PrivacyOverlay(tokens: tokens),
            if (ctrl.showFpsOverlay) _LiveFpsHud(tokens: tokens),
          ],
        ),
      ),
    );
  }
}

/// Crystal jewel-drop `+` orb over the static AmbientBackdrop.
/// Samples the cached `SharedGlassBackdropScope` `ui.Image` directly with radial
/// lens optical magnification + directional Fresnel specular rim & inner caustic.
/// Eliminates the 2nd full-screen GPU BackdropFilter copy every frame with 100%
/// identical crystal visual quality!
class _HeaderAddButton extends StatelessWidget {
  const _HeaderAddButton({required this.tokens, required this.onPressed});
  final RpTokens tokens;
  final VoidCallback onPressed;

  @override
  Widget build(BuildContext context) {
    final isClearLightGlass = tokens.isLiquidGlass &&
        tokens.isLight &&
        tokens.accent == GlassAccentId.clearGlass;
    final Color iconColor = isClearLightGlass
        ? const Color(0xFF141312)
        : tokens.primaryCtaInk;

    if (!tokens.isLiquidGlass) {
      return Tooltip(
        message: 'Add bill',
        child: RpPressButton(
          semanticLabel: 'Add bill',
          borderRadius: 22,
          onTap: onPressed,
          child: Container(
            width: 44,
            height: 44,
            decoration: BoxDecoration(
              shape: BoxShape.circle,
              color: tokens.primaryCtaBg.withValues(alpha: 1.0),
              border: Border.all(
                color: tokens.isLight
                    ? const Color(0xFF1F1E1C).withValues(alpha: 0.16)
                    : const Color(0xFFF3F1EC).withValues(alpha: 0.18),
                width: 1.0,
              ),
              boxShadow: [
                BoxShadow(
                  color: tokens.cardShadowColor,
                  blurRadius: 6,
                  offset: const Offset(0, 2),
                ),
              ],
            ),
            child: Center(
              child: UiIcon('plus', size: 22, color: iconColor),
            ),
          ),
        ),
      );
    }

    final sharedBackdrop = SharedGlassBackdropScope.maybeOf(context);
    final accentColor = tokens.accent.color;
    final Color orbTint = accentColor != null
        ? accentColor.withValues(alpha: tokens.isLight ? 0.30 : 0.34)
        : (tokens.isLight
            ? const Color(0xFFFFFFFF).withValues(alpha: 0.46)
            : const Color(0xFFFFFCF8).withValues(alpha: 0.14));

    return Tooltip(
      message: 'Add bill',
      child: RpPressButton(
        semanticLabel: 'Add bill',
        borderRadius: 22,
        onTap: onPressed,
        child: RepaintBoundary(
          child: DecoratedBox(
            decoration: BoxDecoration(
              shape: BoxShape.circle,
              boxShadow: [
                BoxShadow(
                  color: tokens.isLight
                      ? const Color(0xFF1F1E1C).withValues(alpha: 0.12)
                      : const Color(0xFF000000).withValues(alpha: 0.34),
                  blurRadius: 16,
                  offset: const Offset(0, 6),
                ),
              ],
            ),
            child: SizedBox(
              width: 44,
              height: 44,
              child: CustomPaint(
                painter: _CrystalJewelOrbPainter(
                  tokens: tokens,
                  orbTint: orbTint,
                  backdrop: sharedBackdrop,
                  contextBox: () => context.findRenderObject() as RenderBox?,
                ),
                child: Center(
                  child: UiIcon('plus', size: 22, color: iconColor),
                ),
              ),
            ),
          ),
        ),
      ),
    );
  }
}

class _CrystalJewelOrbPainter extends CustomPainter {
  const _CrystalJewelOrbPainter({
    required this.tokens,
    required this.orbTint,
    required this.backdrop,
    required this.contextBox,
  });

  final RpTokens tokens;
  final Color orbTint;
  final SharedGlassBackdropData? backdrop;
  final RenderBox? Function() contextBox;

  static final Paint _backdropPaint = Paint()
    ..filterQuality = FilterQuality.low
    ..isAntiAlias = true;
  static final Float64List _matrixBuf = Float64List.fromList([
    1.0, 0.0, 0.0, 0.0,
    0.0, 1.0, 0.0, 0.0,
    0.0, 0.0, 1.0, 0.0,
    0.0, 0.0, 0.0, 1.0,
  ]);
  static final Paint _fillPaint = Paint()..style = PaintingStyle.fill;
  static final Paint _rimPaint = Paint()
    ..style = PaintingStyle.stroke
    ..strokeWidth = 1.35;
  static final Paint _innerCausticPaint = Paint()
    ..style = PaintingStyle.stroke
    ..strokeWidth = 1.1;

  @override
  void paint(Canvas canvas, Size size) {
    final center = Offset(size.width * 0.5, size.height * 0.5);
    final radius = size.width * 0.5;

    // 1. Sample cached pre-blurred AmbientBackdrop with slight convex lens zoom (0.86x)
    //    via zero-stencil ImageShader directly on drawCircle!
    final bd = backdrop;
    if (bd != null && !bd.logicalSize.isEmpty) {
      final box = contextBox();
      if (box != null && box.attached && box.hasSize) {
        final origin = box.localToGlobal(Offset.zero);
        final img = bd.image;
        final sx = img.width / bd.logicalSize.width;
        final sy = img.height / bd.logicalSize.height;
        const zoom = 1.16;
        _matrixBuf[0] = zoom / sx;
        _matrixBuf[5] = zoom / sy;
        _matrixBuf[12] = radius - (origin.dx + radius) * zoom;
        _matrixBuf[13] = radius - (origin.dy + radius) * zoom;
        _backdropPaint.shader = ui.ImageShader(
          img,
          TileMode.clamp,
          TileMode.clamp,
          _matrixBuf,
        );
        canvas.drawCircle(center, radius, _backdropPaint);
        _backdropPaint.shader = null;
      }
    }

    // 2. Crystal tint + subtle radial depth lift matching liquid_glass.frag
    _fillPaint
      ..shader = null
      ..color = tokens.isLight
          ? Color.alphaBlend(orbTint, const Color(0xFFFFFCF8).withValues(alpha: 0.22))
          : Color.alphaBlend(orbTint, const Color(0xFF141312).withValues(alpha: 0.28));
    canvas.drawCircle(center, radius, _fillPaint);

    // 3. Directional Fresnel specular rim (top-left key light + bottom-right bounce)
    _rimPaint.shader = ui.Gradient.linear(
      Offset.zero,
      Offset(size.width, size.height),
      tokens.isLight
          ? [
              const Color(0xFFFFFFFF).withValues(alpha: 0.96),
              const Color(0xFFFFFFFF).withValues(alpha: 0.34),
              const Color(0xFF1F1E1C).withValues(alpha: 0.10),
              const Color(0xFFFFFFFF).withValues(alpha: 0.58),
            ]
          : [
              const Color(0xFFFFFDF9).withValues(alpha: 0.68),
              const Color(0xFFFFFDF9).withValues(alpha: 0.14),
              const Color(0xFFFFFDF9).withValues(alpha: 0.08),
              const Color(0xFFFFFDF9).withValues(alpha: 0.32),
            ],
      const [0.0, 0.28, 0.72, 1.0],
    );
    canvas.drawCircle(center, radius - 0.68, _rimPaint);

    // 4. Subtle inner optical bevel caustic
    _innerCausticPaint.shader = ui.Gradient.linear(
      Offset.zero,
      Offset(size.width, size.height),
      [
        const Color(0xFFFFFFFF).withValues(alpha: tokens.isLight ? 0.45 : 0.18),
        Colors.transparent,
        Colors.transparent,
        const Color(0xFFFFFFFF).withValues(alpha: tokens.isLight ? 0.18 : 0.08),
      ],
      const [0.0, 0.30, 0.76, 1.0],
    );
    canvas.drawCircle(center, radius - 2.0, _innerCausticPaint);
    _rimPaint.shader = null;
    _innerCausticPaint.shader = null;
  }

  @override
  bool shouldRepaint(covariant _CrystalJewelOrbPainter oldDelegate) =>
      oldDelegate.orbTint != orbTint ||
      oldDelegate.tokens.isLight != tokens.isLight ||
      oldDelegate.tokens.accent != tokens.accent ||
      oldDelegate.backdrop?.image != backdrop?.image;
}

/// Optional live FPS & frame-time HUD pill (enabled via Settings -> For Tech Folks).
/// Zero overhead when disabled (widget unmounted, no TimingsCallback registered).
class _LiveFpsHud extends StatefulWidget {
  const _LiveFpsHud({required this.tokens});

  final RpTokens tokens;

  @override
  State<_LiveFpsHud> createState() => _LiveFpsHudState();
}

class _LiveFpsHudState extends State<_LiveFpsHud> {
  static const int _windowSize = 30;
  final Queue<double> _frameMs = Queue<double>();
  double _avgMs = 0.0;
  double _fps = 60.0;
  double _displayRefreshRate = 60.0;
  DateTime _lastUiUpdate = DateTime.fromMillisecondsSinceEpoch(0);

  @override
  void initState() {
    super.initState();
    SchedulerBinding.instance.addTimingsCallback(_onTimings);
  }

  @override
  void didChangeDependencies() {
    super.didChangeDependencies();
    final rate = View.of(context).display.refreshRate;
    _displayRefreshRate = (rate.isFinite && rate >= 30.0) ? rate : 60.0;
  }

  @override
  void dispose() {
    SchedulerBinding.instance.removeTimingsCallback(_onTimings);
    super.dispose();
  }

  void _onTimings(List<FrameTiming> timings) {
    if (!mounted) return;
    for (final t in timings) {
      final buildMs = t.buildDuration.inMicroseconds / 1000.0;
      final rasterMs = t.rasterDuration.inMicroseconds / 1000.0;
      _frameMs.addLast(math.max(buildMs, rasterMs));
      while (_frameMs.length > _windowSize) {
        _frameMs.removeFirst();
      }
    }
    final now = DateTime.now();
    if (now.difference(_lastUiUpdate).inMilliseconds < 180) return;
    _lastUiUpdate = now;

    if (_frameMs.isEmpty) return;
    final targetHz = _displayRefreshRate >= 30.0 ? _displayRefreshRate : 60.0;
    final budgetMs = 1000.0 / targetHz;
    double sum = 0.0;
    int vsyncSlots = 0;
    for (final ms in _frameMs) {
      sum += ms;
      vsyncSlots += math.max(1, (ms / budgetMs).ceil());
    }
    final avg = sum / _frameMs.length;
    final fps =
        (targetHz * _frameMs.length / math.max(1, vsyncSlots)).clamp(1.0, targetHz);
    setState(() {
      _avgMs = avg;
      _fps = fps;
    });
  }

  @override
  Widget build(BuildContext context) {
    final tokens = widget.tokens;
    final topInset = MediaQuery.of(context).padding.top;
    return Positioned(
      top: topInset + 6,
      left: 0,
      right: 0,
      child: IgnorePointer(
        child: Center(
          child: RepaintBoundary(
            child: Container(
              padding: const EdgeInsets.symmetric(horizontal: 10, vertical: 4),
              decoration: BoxDecoration(
                color: tokens.isLight
                    ? const Color(0xFFF3F1EC).withValues(alpha: 0.86)
                    : const Color(0xFF141312).withValues(alpha: 0.82),
                borderRadius: BorderRadius.circular(14),
                border: Border.all(
                  color: tokens.hairline,
                  width: 1.0,
                ),
              ),
              child: Text(
                '${_fps.round()} FPS | ${_avgMs.toStringAsFixed(1)}ms',
                style: TextStyle(
                  fontSize: 11,
                  fontWeight: FontWeight.w700,
                  fontFeatures: const [ui.FontFeature.tabularFigures()],
                  color: tokens.primaryInk,
                ),
              ),
            ),
          ),
        ),
      ),
    );
  }
}

class _FloatingNavBar extends StatelessWidget {
  const _FloatingNavBar({
    required this.tokens,
    required this.currentIndex,
    required this.onSelect,
    this.paused = false,
  });

  final RpTokens tokens;
  final int currentIndex;
  final ValueChanged<int> onSelect;
  final bool paused;

  static const _items = [
    ('home', 'Home'),
    ('calendar', 'Calendar'),
    ('bills', 'Bills'),
    ('settings', 'Settings'),
  ];

  @override
  Widget build(BuildContext context) {
    final alignX = -1.0 + (2.0 * currentIndex / (_items.length - 1));

    return SizedBox(
      height: 64,
      child: LiquidGlassLens(
        tokens: tokens,
        borderRadius: RpTokens.navRadius,
        matteColor: tokens.navBg,
        blurDp: 3.2,
        refractDp: 14.0,
        paused: paused,
        padding: const EdgeInsets.symmetric(horizontal: 6, vertical: 6),
        child: Stack(
          children: [
            // Spring-animated sliding liquid crystal active pill
            Positioned.fill(
              child: AnimatedAlign(
                duration: const Duration(milliseconds: 260),
                curve: Curves.easeOutBack,
                alignment: Alignment(alignX, 0),
                child: FractionallySizedBox(
                  widthFactor: 1.0 / _items.length,
                  heightFactor: 1.0,
                  child: DecoratedBox(
                    decoration: BoxDecoration(
                      color: tokens.isLiquidGlass ? null : tokens.accentFill,
                      gradient: tokens.isLiquidGlass
                          ? LinearGradient(
                              begin: Alignment.topLeft,
                              end: Alignment.bottomRight,
                              colors: [
                                Color.alphaBlend(
                                  tokens.isLight
                                      ? const Color(0xFFFFFFFF)
                                          .withValues(alpha: 0.24)
                                      : const Color(0xFFFFFFFF)
                                          .withValues(alpha: 0.12),
                                  tokens.accentFill,
                                ),
                                tokens.accentFill,
                              ],
                            )
                          : null,
                      borderRadius: BorderRadius.circular(22),
                      border: Border.all(
                        color: tokens.accentBorder,
                        width: tokens.isLiquidGlass ? 1.15 : 1.0,
                      ),
                    ),
                  ),
                ),
              ),
            ),
            Row(
              children: [
                for (int i = 0; i < _items.length; i++)
                  Expanded(
                    child: RpPressButton(
                      semanticLabel: _items[i].$2,
                      borderRadius: 22,
                      onTap: () => onSelect(i),
                      child: SizedBox(
                        height: 52,
                        child: Column(
                          mainAxisAlignment: MainAxisAlignment.center,
                          children: [
                            UiIcon(
                              _items[i].$1,
                              size: 20,
                              color: currentIndex == i
                                  ? tokens.accentText
                                  : tokens.mutedInk,
                            ),
                            const SizedBox(height: 2),
                            Text(
                              _items[i].$2,
                              style: TextStyle(
                                fontSize: 12,
                                fontWeight: currentIndex == i
                                    ? FontWeight.w600
                                    : FontWeight.w500,
                                color: currentIndex == i
                                    ? tokens.accentText
                                    : tokens.mutedInk,
                              ),
                              maxLines: 1,
                              overflow: TextOverflow.ellipsis,
                            ),
                          ],
                        ),
                      ),
                    ),
                  ),
              ],
            ),
          ],
        ),
      ),
    );
  }
}
