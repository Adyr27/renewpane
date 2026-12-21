import 'package:flutter/material.dart';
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
    final tab = ctrl.tabIndex;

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

    return AnnotatedRegion<SystemUiOverlayStyle>(
      value: overlayStyle,
      child: Scaffold(
        backgroundColor: tokens.scaffold,
        body: Stack(
          children: [
            RepaintBoundary(
              key: SheetBackdropCapture.rootKey,
              child: AmbientBackdrop(
                tokens: tokens,
                child: Stack(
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
                                    style:
                                        Theme.of(context).textTheme.titleLarge,
                                  ),
                                ),
                                if (tab != 3 &&
                                    !ctrl.settings.onboardingStep.isActive)
                                  _HeaderAddButton(
                                    tokens: tokens,
                                    onPressed: () => showAddBillSheet(context),
                                  ),
                              ],
                            ),
                          ),
                          Expanded(
                            child: RepaintBoundary(
                              child: switch (tab) {
                                0 => HomeScreen(
                                    onAddPressed: () =>
                                        showAddBillSheet(context),
                                  ),
                                1 => const CalendarScreen(),
                                2 => const BillsScreen(),
                                _ => const SettingsScreen(),
                              },
                            ),
                          ),
                        ],
                      ),
                    ),
                    // Subtle non-obscuring safe-area fade ONLY below the bottom of the nav pill
                    // so scrolling bills & brand icons glide directly behind _FloatingNavBar
                    // and visibly refract through liquid_glass.frag!
                    if (!ctrl.settings.onboardingStep.isActive)
                      Positioned(
                        left: 0,
                        right: 0,
                        bottom: 0,
                        height: 18 + bottomInset,
                        child: IgnorePointer(
                          child: DecoratedBox(
                            decoration: BoxDecoration(
                              gradient: LinearGradient(
                                begin: Alignment.topCenter,
                                end: Alignment.bottomCenter,
                                colors: [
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
                        child: _FloatingNavBar(
                          tokens: tokens,
                          currentIndex: tab,
                          onSelect: ctrl.setTab,
                        ),
                      ),
                  ],
                ),
              ),
            ),
            if (ctrl.settings.onboardingStep.isActive) const OnboardingFlow(),
            if (ctrl.showNotifPrePrompt) NotifPrePromptSheet(tokens: tokens),
            if (ctrl.privacyCurtainActive) PrivacyOverlay(tokens: tokens),
          ],
        ),
      ),
    );
  }
}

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

    // Jewel-drop 44dp Liquid Glass orb (< 0.1ms GPU pass)
    final accentColor = tokens.accent.color;
    final Color orbTint = accentColor != null
        ? accentColor.withValues(alpha: tokens.isLight ? 0.30 : 0.34)
        : (tokens.isLight
            ? const Color(0xFFFFFFFF).withValues(alpha: 0.42)
            : const Color(0xFFFFFCF8).withValues(alpha: 0.12));

    return Tooltip(
      message: 'Add bill',
      child: RpPressButton(
        semanticLabel: 'Add bill',
        borderRadius: 22,
        onTap: onPressed,
        child: SizedBox(
          width: 44,
          height: 44,
          child: LiquidGlassLens(
            tokens: tokens,
            borderRadius: 22,
            blurDp: 3.5,
            refractDp: 10.0,
            tintColor: orbTint,
            child: Center(
              child: UiIcon('plus', size: 22, color: iconColor),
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
  });

  final RpTokens tokens;
  final int currentIndex;
  final ValueChanged<int> onSelect;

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
