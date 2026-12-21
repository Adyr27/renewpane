import 'package:flutter/material.dart';
import '../icons/brand_icon.dart';
import '../icons/ui_icons.dart';
import '../onboarding/onboarding_flow.dart';
import '../privacy/privacy_overlay.dart';
import '../sheets/add_bill_sheet.dart';
import '../sheets/bill_detail_sheet.dart';
import '../state/app_scope.dart';
import '../theme/ambient_backdrop.dart';
import '../theme/glass.dart';
import '../theme/rp_tokens.dart';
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

    if (!ctrl.initialized) {
      return Scaffold(
        backgroundColor: tokens.scaffold,
        body: const Center(child: CircularProgressIndicator()),
      );
    }

    return Scaffold(
      backgroundColor: tokens.scaffold,
      body: AmbientBackdrop(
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
                        EclipseFoldLogo(tokens: tokens, size: 28, micro: true),
                        const SizedBox(width: 10),
                        Expanded(
                          child: Text(
                            _titles[tab],
                            style: Theme.of(context).textTheme.titleLarge,
                          ),
                        ),
                      ],
                    ),
                  ),
                  Expanded(
                    child: IndexedStack(
                      index: tab,
                      children: [
                        HomeScreen(
                          onAddPressed: () => showAddBillSheet(context),
                        ),
                        const CalendarScreen(),
                        const BillsScreen(),
                        const SettingsScreen(),
                      ],
                    ),
                  ),
                ],
              ),
            ),
            if (tab != 3 && !ctrl.settings.onboardingStep.isActive)
              Positioned(
                right: 20,
                bottom: 92 + MediaQuery.of(context).padding.bottom,
                child: _GlassFab(
                  tokens: tokens,
                  onPressed: () => showAddBillSheet(context),
                ),
              ),
            if (!ctrl.settings.onboardingStep.isActive)
              Positioned(
                left: 16,
                right: 16,
                bottom: 14 + MediaQuery.of(context).padding.bottom,
                child: _FloatingNavBar(
                  tokens: tokens,
                  currentIndex: tab,
                  onSelect: ctrl.setTab,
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

class _GlassFab extends StatelessWidget {
  const _GlassFab({required this.tokens, required this.onPressed});
  final RpTokens tokens;
  final VoidCallback onPressed;

  @override
  Widget build(BuildContext context) {
    return Tooltip(
      message: 'Add bill',
      child: RpPressButton(
        semanticLabel: 'Add bill',
        borderRadius: 28,
        onTap: onPressed,
        child: FrostedSurface(
          tokens: tokens,
          borderRadius: 28,
          blurSigma: tokens.isLiquidGlass ? 16 : 0,
          backgroundColor: tokens.primaryCtaBg.withValues(alpha: 0.92),
          borderColor: tokens.primaryCtaRim,
          padding: EdgeInsets.zero,
          child: SizedBox(
            width: 56,
            height: 56,
            child: Center(
              child: UiIcon('plus', size: 24, color: tokens.primaryCtaInk),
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
    return SizedBox(
      height: 64,
      child: FrostedSurface(
        tokens: tokens,
        borderRadius: RpTokens.navRadius,
        backgroundColor: tokens.navBg,
        blurSigma: tokens.blurSigma,
        padding: const EdgeInsets.symmetric(horizontal: 6, vertical: 6),
        child: Row(
          children: [
            for (int i = 0; i < _items.length; i++)
              Expanded(
                child: RpPressButton(
                  semanticLabel: _items[i].$2,
                  borderRadius: 22,
                  onTap: () => onSelect(i),
                  child: AnimatedContainer(
                    duration: const Duration(milliseconds: 160),
                    curve: Curves.easeOut,
                    height: 52,
                    decoration: BoxDecoration(
                      color: currentIndex == i
                          ? tokens.accentFill
                          : Colors.transparent,
                      borderRadius: BorderRadius.circular(22),
                      border: currentIndex == i
                          ? Border.all(color: tokens.accentBorder, width: 1)
                          : null,
                    ),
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
      ),
    );
  }
}
