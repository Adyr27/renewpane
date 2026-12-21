import 'package:flutter/material.dart';
import 'package:flutter/rendering.dart';
import '../../core/ffi/dto.dart';
import '../../icons/brand_icon.dart';
import '../../icons/ui_icons.dart';
import '../../privacy/frost_money.dart';
import '../../sheets/bill_detail_sheet.dart';
import '../../state/app_scope.dart';
import '../../theme/glass.dart';
import '../../theme/rp_palette.dart';
import '../../theme/rp_tokens.dart';

class HomeScreen extends StatelessWidget {
  const HomeScreen({super.key, this.onAddPressed});

  final VoidCallback? onAddPressed;

  @override
  Widget build(BuildContext context) {
    final ctrl = AppScope.of(context);
    final tokens = ctrl.tokens;
    final home = ctrl.home;
    final frost = ctrl.settings.privacyFrost;

    if (home == null) {
      return const Center(child: CircularProgressIndicator());
    }

    return ListView(
      key: const PageStorageKey('home_list'),
      scrollCacheExtent: const ScrollCacheExtent.pixels(600.0),
      padding: const EdgeInsets.fromLTRB(16, 6, 16, 136),
      children: [
        if (ctrl.updateResult != null &&
            ctrl.updateResult!.isUpdateAvailable) ...[
          _UpdateBanner(
            tokens: tokens,
            latest: ctrl.updateResult!.latest,
            onGetIt: () {
              final url = ctrl.updateResult!.releasePageUrl;
              if (url != null) {
                ctrl.nativeBridge.openUrl(url);
              }
            },
          ),
          const SizedBox(height: 12),
        ],
        if (home.samplesPresent) ...[
          _SampleBanner(
            tokens: tokens,
            onClear: ctrl.clearSamples,
          ),
          const SizedBox(height: 12),
        ],
        _HeroTotalCard(
          tokens: tokens,
          monthlyText: home.monthlyTotal.text,
          yearlyText: home.yearlyTotal.text,
          frost: frost,
          onToggleFrost: ctrl.togglePrivacyFrost,
        ),
        if (home.trialAlerts.isNotEmpty) ...[
          const SizedBox(height: 20),
          Text(
            'Free trial alerts',
            style: Theme.of(context).textTheme.titleLarge,
          ),
          const SizedBox(height: 10),
          for (final trial in home.trialAlerts) ...[
            _TrialAlertCard(
              tokens: tokens,
              sub: trial,
              frost: frost,
              onKeep: () => ctrl.keepTrialFromAlert(trial),
              onCancelIt: () => showBillDetailSheet(
                context,
                sub: trial,
                cancelFocus: true,
              ),
              onTap: () => showBillDetailSheet(context, sub: trial),
            ),
            const SizedBox(height: 10),
          ],
        ],
        const SizedBox(height: 20),
        Text(
          'Next 7 days',
          style: Theme.of(context).textTheme.titleLarge,
        ),
        const SizedBox(height: 10),
        if (home.billCount == 0)
          MatteCard(
            tokens: tokens,
            padding: const EdgeInsets.all(20),
            onTap: onAddPressed,
            child: Column(
              children: [
                Text(
                  'No bills yet. Tap + to add your first one.',
                  style: Theme.of(context).textTheme.bodyLarge,
                  textAlign: TextAlign.center,
                ),
              ],
            ),
          )
        else if (home.next7Days.isEmpty)
          MatteCard(
            tokens: tokens,
            padding: const EdgeInsets.all(18),
            child: Text(
              'Nothing due in the next 7 days.',
              style: Theme.of(context).textTheme.bodyMedium,
            ),
          )
        else
          for (final group in home.next7Days) ...[
            Padding(
              padding: const EdgeInsets.only(top: 6, bottom: 8),
              child: Text(
                group.dateText,
                style: Theme.of(context).textTheme.bodySmall?.copyWith(
                      fontWeight: FontWeight.w600,
                      color: tokens.mutedInk,
                    ),
              ),
            ),
            for (final item in group.items) ...[
              MatteCard(
                tokens: tokens,
                showShadow: false,
                padding:
                    const EdgeInsets.symmetric(horizontal: 16, vertical: 14),
                onTap: () => showBillDetailSheet(context, sub: item.sub),
                child: Row(
                  children: [
                    GlassIconWell(
                      tokens: tokens,
                      size: 42,
                      child: BrandIcon(
                        slug: item.sub.view.iconSlug,
                        tokens: tokens,
                        size: 24,
                      ),
                    ),
                    const SizedBox(width: 12),
                    Expanded(
                      child: Column(
                        crossAxisAlignment: CrossAxisAlignment.start,
                        children: [
                          Text(
                            item.sub.name,
                            style: Theme.of(context).textTheme.titleMedium,
                            maxLines: 1,
                            overflow: TextOverflow.ellipsis,
                          ),
                          Text(
                            item.sub.view.cycleText,
                            style: Theme.of(context).textTheme.bodySmall,
                            maxLines: 1,
                            overflow: TextOverflow.ellipsis,
                          ),
                        ],
                      ),
                    ),
                    const SizedBox(width: 12),
                    ConstrainedBox(
                      constraints: const BoxConstraints(maxWidth: 120),
                      child: FittedBox(
                        fit: BoxFit.scaleDown,
                        alignment: Alignment.centerRight,
                        child: FrostMoney(
                          item.amountDue.text,
                          tokens: tokens,
                          frost: frost,
                          textAlign: TextAlign.end,
                          style:
                              Theme.of(context).textTheme.titleMedium?.copyWith(
                                    fontWeight: FontWeight.w600,
                                  ),
                        ),
                      ),
                    ),
                  ],
                ),
              ),
              const SizedBox(height: 8),
            ],
          ],
      ],
    );
  }
}

class _HeroTotalCard extends StatelessWidget {
  const _HeroTotalCard({
    required this.tokens,
    required this.monthlyText,
    required this.yearlyText,
    required this.frost,
    required this.onToggleFrost,
  });

  final RpTokens tokens;
  final String monthlyText;
  final String yearlyText;
  final bool frost;
  final VoidCallback onToggleFrost;

  @override
  Widget build(BuildContext context) {
    return GlassCard(
      tokens: tokens,
      elevated: true,
      borderRadius: 20,
      padding: const EdgeInsets.fromLTRB(20, 12, 16, 20),
      child: Column(
        crossAxisAlignment: CrossAxisAlignment.start,
        children: [
          Row(
            crossAxisAlignment: CrossAxisAlignment.center,
            children: [
              Text(
                'This month',
                style: Theme.of(context).textTheme.bodyMedium,
              ),
              const SizedBox(width: 4),
              SizedBox(
                width: 44,
                height: 44,
                child: IconButton(
                  padding: EdgeInsets.zero,
                  tooltip: frost ? 'Show prices' : 'Hide prices',
                  onPressed: onToggleFrost,
                  icon: UiIcon(
                    frost ? 'eye_off' : 'eye',
                    size: 20,
                    color: tokens.mutedInk,
                  ),
                ),
              ),
            ],
          ),
          const SizedBox(height: 2),
          FrostMoney(
            monthlyText,
            tokens: tokens,
            frost: frost,
            hero: true,
            style: Theme.of(context).textTheme.displaySmall,
          ),
          const SizedBox(height: 8),
          Wrap(
            crossAxisAlignment: WrapCrossAlignment.center,
            children: [
              Text(
                'About ',
                style: Theme.of(context).textTheme.bodyMedium,
              ),
              FrostMoney(
                yearlyText,
                tokens: tokens,
                frost: frost,
                hero: true,
                style: Theme.of(context).textTheme.bodyMedium?.copyWith(
                      color: tokens.primaryInk,
                      fontWeight: FontWeight.w600,
                    ),
              ),
              Text(
                ' a year',
                style: Theme.of(context).textTheme.bodyMedium,
              ),
            ],
          ),
        ],
      ),
    );
  }
}

class _TrialAlertCard extends StatelessWidget {
  const _TrialAlertCard({
    required this.tokens,
    required this.sub,
    required this.frost,
    required this.onKeep,
    required this.onCancelIt,
    required this.onTap,
  });

  final RpTokens tokens;
  final SubscriptionItem sub;
  final bool frost;
  final VoidCallback onKeep;
  final VoidCallback onCancelIt;
  final VoidCallback onTap;

  @override
  Widget build(BuildContext context) {
    final rimColor =
        sub.view.trialUrgent ? RpPalette.crimson600 : RpPalette.amber400;
    return MatteCard(
      tokens: tokens,
      borderColor: rimColor.withValues(alpha: 0.78),
      padding: const EdgeInsets.all(14),
      onTap: onTap,
      child: Column(
        crossAxisAlignment: CrossAxisAlignment.start,
        children: [
          Row(
            children: [
              GlassIconWell(
                tokens: tokens,
                size: 42,
                child: BrandIcon(
                  slug: sub.view.iconSlug,
                  tokens: tokens,
                  size: 24,
                ),
              ),
              const SizedBox(width: 12),
              Expanded(
                child: Column(
                  crossAxisAlignment: CrossAxisAlignment.start,
                  children: [
                    Text(
                      sub.name,
                      style: Theme.of(context).textTheme.titleMedium,
                      maxLines: 1,
                      overflow: TextOverflow.ellipsis,
                    ),
                    const SizedBox(height: 2),
                    FrostTrialText(
                      sub.view.trialText ?? 'Free trial',
                      tokens: tokens,
                      frost: frost,
                      amountText: sub.view.amountText,
                      style: Theme.of(context).textTheme.bodySmall?.copyWith(
                            color: sub.view.trialUrgent
                                ? RpPalette.crimson600
                                : RpPalette.amber400,
                            fontWeight: FontWeight.w500,
                          ),
                    ),
                  ],
                ),
              ),
            ],
          ),
          const SizedBox(height: 12),
          Row(
            children: [
              Expanded(
                child: SizedBox(
                  height: 48,
                  child: OutlinedButton(
                    style: OutlinedButton.styleFrom(
                      foregroundColor: tokens.primaryInk,
                      side: BorderSide(color: tokens.hairline),
                      shape: RoundedRectangleBorder(
                        borderRadius: BorderRadius.circular(12),
                      ),
                    ),
                    onPressed: onKeep,
                    child: const Text('Keep'),
                  ),
                ),
              ),
              const SizedBox(width: 10),
              Expanded(
                child: SizedBox(
                  height: 48,
                  child: ElevatedButton(
                    style: ElevatedButton.styleFrom(
                      backgroundColor: sub.view.trialUrgent
                          ? RpPalette.crimson600
                          : tokens.primaryCtaBg,
                      foregroundColor: sub.view.trialUrgent
                          ? RpPalette.paper50
                          : tokens.primaryCtaInk,
                      side: BorderSide(
                        color: sub.view.trialUrgent
                            ? RpPalette.crimson600
                            : tokens.primaryCtaRim,
                        width: 1,
                      ),
                      shape: RoundedRectangleBorder(
                        borderRadius: BorderRadius.circular(12),
                      ),
                    ),
                    onPressed: onCancelIt,
                    child: const Text('Cancel it'),
                  ),
                ),
              ),
            ],
          ),
        ],
      ),
    );
  }
}

class _SampleBanner extends StatelessWidget {
  const _SampleBanner({required this.tokens, required this.onClear});

  final RpTokens tokens;
  final VoidCallback onClear;

  @override
  Widget build(BuildContext context) {
    return MatteCard(
      tokens: tokens,
      backgroundColor: tokens.elevatedGlass,
      padding: const EdgeInsets.symmetric(horizontal: 14, vertical: 10),
      child: Row(
        children: [
          UiIcon('sparkle', size: 18, color: tokens.primaryInk),
          const SizedBox(width: 10),
          Expanded(
            child: Text(
              'You are looking at 3 sample bills.',
              style: Theme.of(context).textTheme.bodySmall?.copyWith(
                    color: tokens.primaryInk,
                  ),
            ),
          ),
          TextButton(
            onPressed: onClear,
            child: Text(
              'Clear samples',
              style: TextStyle(
                color: tokens.primaryInk,
                fontWeight: FontWeight.w600,
              ),
            ),
          ),
        ],
      ),
    );
  }
}

class _UpdateBanner extends StatelessWidget {
  const _UpdateBanner({
    required this.tokens,
    required this.latest,
    required this.onGetIt,
  });

  final RpTokens tokens;
  final String latest;
  final VoidCallback onGetIt;

  @override
  Widget build(BuildContext context) {
    return MatteCard(
      tokens: tokens,
      borderColor: tokens.accentBorder,
      padding: const EdgeInsets.symmetric(horizontal: 14, vertical: 10),
      child: Row(
        children: [
          UiIcon('download', size: 18, color: tokens.primaryInk),
          const SizedBox(width: 10),
          Expanded(
            child: Text(
              'New version ready ($latest)',
              style: Theme.of(context).textTheme.bodySmall?.copyWith(
                    color: tokens.primaryInk,
                    fontWeight: FontWeight.w500,
                  ),
            ),
          ),
          ElevatedButton(
            style: ElevatedButton.styleFrom(
              backgroundColor: tokens.primaryCtaBg,
              foregroundColor: tokens.primaryCtaInk,
              minimumSize: const Size(76, 40),
              shape: RoundedRectangleBorder(
                borderRadius: BorderRadius.circular(10),
              ),
            ),
            onPressed: onGetIt,
            child: const Text('Get it'),
          ),
        ],
      ),
    );
  }
}
