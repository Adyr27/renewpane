import 'dart:async';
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

class BillsScreen extends StatefulWidget {
  const BillsScreen({super.key});

  @override
  State<BillsScreen> createState() => _BillsScreenState();
}

class _BillsScreenState extends State<BillsScreen> {
  Timer? _searchDebounce;

  @override
  void dispose() {
    _searchDebounce?.cancel();
    super.dispose();
  }

  @override
  Widget build(BuildContext context) {
    final ctrl = AppScope.of(context);
    final tokens = ctrl.tokens;
    final bills = ctrl.bills;
    final frost = ctrl.settings.privacyFrost;
    final splitOn = ctrl.settings.paydaySplit.enabled;

    if (bills == null) {
      return const Center(child: CircularProgressIndicator());
    }

    return Column(
      children: [
        Padding(
          padding: const EdgeInsets.fromLTRB(16, 8, 16, 8),
          child: Column(
            crossAxisAlignment: CrossAxisAlignment.stretch,
            children: [
              TextField(
                onChanged: (v) {
                  _searchDebounce?.cancel();
                  _searchDebounce = Timer(const Duration(milliseconds: 100), () {
                    if (mounted) ctrl.setBillsFilter(query: v);
                  });
                },
                style: TextStyle(color: tokens.primaryInk),
                decoration: InputDecoration(
                  hintText: 'Search your bills',
                  hintStyle: TextStyle(color: tokens.mutedInk),
                  prefixIcon: Padding(
                    padding: const EdgeInsets.all(12),
                    child: UiIcon('search', size: 20, color: tokens.mutedInk),
                  ),
                  filled: true,
                  fillColor: tokens.cardBg,
                  border: OutlineInputBorder(
                    borderRadius: BorderRadius.circular(14),
                    borderSide: BorderSide(color: tokens.hairline),
                  ),
                  enabledBorder: OutlineInputBorder(
                    borderRadius: BorderRadius.circular(14),
                    borderSide: BorderSide(color: tokens.hairline),
                  ),
                ),
              ),
              const SizedBox(height: 10),
              SingleChildScrollView(
                scrollDirection: Axis.horizontal,
                child: Row(
                  children: [
                    _FilterChip(
                      tokens: tokens,
                      label: 'All (${bills.counts.all})',
                      selected: ctrl.billsFilter == 'all',
                      onTap: () => ctrl.setBillsFilter(filter: 'all'),
                    ),
                    const SizedBox(width: 6),
                    _FilterChip(
                      tokens: tokens,
                      label: 'Free trials (${bills.counts.trials})',
                      selected: ctrl.billsFilter == 'trials',
                      onTap: () => ctrl.setBillsFilter(filter: 'trials'),
                    ),
                    const SizedBox(width: 6),
                    _FilterChip(
                      tokens: tokens,
                      label: 'To cancel (${bills.counts.cancelList})',
                      selected: ctrl.billsFilter == 'cancel_list',
                      onTap: () => ctrl.setBillsFilter(filter: 'cancel_list'),
                    ),
                  ],
                ),
              ),
              const SizedBox(height: 8),
              GlassCard(
                tokens: tokens,
                padding:
                    const EdgeInsets.symmetric(horizontal: 14, vertical: 10),
                child: Row(
                  children: [
                    Expanded(
                      child: Column(
                        crossAxisAlignment: CrossAxisAlignment.start,
                        children: [
                          Text(
                            'Split by payday',
                            style: Theme.of(context).textTheme.titleMedium,
                          ),
                          if (splitOn) ...[
                            const SizedBox(height: 6),
                            InkWell(
                              borderRadius: BorderRadius.circular(10),
                              onTap: () => showPaydayDaysSheet(context),
                              child: Container(
                                padding: const EdgeInsets.symmetric(
                                    horizontal: 10, vertical: 5),
                                decoration: BoxDecoration(
                                  color: tokens.accentFill,
                                  borderRadius: BorderRadius.circular(10),
                                  border:
                                      Border.all(color: tokens.accentBorder),
                                ),
                                child: Text(
                                  'Paydays: ${ctrl.settings.paydaySplit.dayA} & ${ctrl.settings.paydaySplit.dayB} (Change)',
                                  style: TextStyle(
                                    fontSize: 13,
                                    fontWeight: FontWeight.w600,
                                    color: tokens.accentText,
                                  ),
                                ),
                              ),
                            ),
                          ],
                        ],
                      ),
                    ),
                    const SizedBox(width: 8),
                    Switch(
                      value: splitOn,
                      onChanged: (v) {
                        final cur = ctrl.settings.paydaySplit;
                        ctrl.updateSettings({
                          'paydaySplit': cur.copyWith(enabled: v).toJson(),
                        });
                      },
                    ),
                  ],
                ),
              ),
            ],
          ),
        ),
        Expanded(
          child: splitOn && ctrl.paydaySplit != null
              ? _PaydaySplitList(
                  tokens: tokens,
                  split: ctrl.paydaySplit!,
                  frost: frost,
                )
              : bills.items.isEmpty
                  ? Center(
                      child: Padding(
                        padding: const EdgeInsets.all(24),
                        child: Text(
                          'No matching bills.',
                          style: Theme.of(context).textTheme.bodyMedium,
                        ),
                      ),
                    )
                  : ListView.builder(
                      key: const PageStorageKey('bills_list'),
                      scrollCacheExtent: const ScrollCacheExtent.pixels(600.0),
                      padding: const EdgeInsets.fromLTRB(16, 4, 16, 136),
                      itemCount: bills.items.length,
                      itemExtent: (!ctrl.settings.largeText &&
                              MediaQuery.textScalerOf(context).scale(14) <= 15.5)
                          ? 86.0
                          : null,
                      itemBuilder: (ctx, i) {
                        final sub = bills.items[i];
                        return Padding(
                          padding: const EdgeInsets.only(bottom: 8),
                          child: _BillRow(
                            tokens: tokens,
                            sub: sub,
                            frost: frost,
                            onTap: () => showBillDetailSheet(context, sub: sub),
                          ),
                        );
                      },
                    ),
        ),
      ],
    );
  }
}

class _FilterChip extends StatelessWidget {
  const _FilterChip({
    required this.tokens,
    required this.label,
    required this.selected,
    required this.onTap,
  });

  final RpTokens tokens;
  final String label;
  final bool selected;
  final VoidCallback onTap;

  @override
  Widget build(BuildContext context) {
    return ChoiceChip(
      label: Text(label),
      selected: selected,
      selectedColor: tokens.accentFill,
      backgroundColor: tokens.cardBg,
      visualDensity: VisualDensity.compact,
      labelPadding: const EdgeInsets.symmetric(horizontal: 4),
      padding: const EdgeInsets.symmetric(horizontal: 8, vertical: 6),
      labelStyle: TextStyle(
        color: selected ? tokens.accentText : tokens.primaryInk,
        fontWeight: selected ? FontWeight.w600 : FontWeight.w400,
      ),
      side: BorderSide(
        color: selected ? tokens.accentBorder : tokens.hairline,
      ),
      onSelected: (_) => onTap(),
    );
  }
}

class _BillRow extends StatelessWidget {
  const _BillRow({
    required this.tokens,
    required this.sub,
    required this.frost,
    required this.onTap,
  });

  final RpTokens tokens;
  final SubscriptionItem sub;
  final bool frost;
  final VoidCallback onTap;

  @override
  Widget build(BuildContext context) {
    return MatteCard(
      tokens: tokens,
      showShadow: false,
      padding: const EdgeInsets.symmetric(horizontal: 16, vertical: 14),
      borderColor: sub.view.trialUrgent
          ? RpPalette.crimson600.withValues(alpha: 0.72)
          : tokens.hairline,
      onTap: onTap,
      child: Row(
        children: [
          GlassIconWell(
            tokens: tokens,
            size: 42,
            child: BrandIcon(slug: sub.view.iconSlug, tokens: tokens, size: 24),
          ),
          const SizedBox(width: 12),
          Expanded(
            child: Column(
              mainAxisAlignment: MainAxisAlignment.center,
              crossAxisAlignment: CrossAxisAlignment.start,
              children: [
                Row(
                  children: [
                    Flexible(
                      child: Text(
                        sub.name,
                        style: Theme.of(context).textTheme.titleMedium,
                        maxLines: 1,
                        overflow: TextOverflow.ellipsis,
                      ),
                    ),
                    if (sub.isCancelQueued) ...[
                      const SizedBox(width: 8),
                      Container(
                        padding: const EdgeInsets.symmetric(
                            horizontal: 8, vertical: 2),
                        decoration: BoxDecoration(
                          color: RpPalette.amber400.withValues(alpha: 0.2),
                          borderRadius: BorderRadius.circular(8),
                        ),
                        child: Text(
                          'To cancel',
                          style:
                              Theme.of(context).textTheme.bodySmall?.copyWith(
                                    color: tokens.primaryInk,
                                    fontSize: 12,
                                  ),
                        ),
                      ),
                    ],
                  ],
                ),
                const SizedBox(height: 2),
                sub.view.isTrial
                    ? FrostTrialText(
                        _compactTrialSubtitle(
                          sub.view.trialText ?? 'Due ${sub.view.nextDueText}',
                        ),
                        tokens: tokens,
                        frost: frost,
                        amountText: sub.view.amountText,
                        style: Theme.of(context).textTheme.bodySmall,
                        maxLines: 1,
                        overflow: TextOverflow.ellipsis,
                      )
                    : Text(
                        'Due ${sub.view.nextDueText}',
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
                sub.view.amountText,
                tokens: tokens,
                frost: frost,
                textAlign: TextAlign.end,
                style: Theme.of(context)
                    .textTheme
                    .titleMedium
                    ?.copyWith(fontWeight: FontWeight.w600),
              ),
            ),
          ),
        ],
      ),
    );
  }

  static final RegExp _endsInDaysRe = RegExp(r'^Ends in (\d+) days?');
  static final RegExp _endedDaysAgoRe = RegExp(r'^Ended (\d+) days? ago');
  static final RegExp _trailingCycleRe =
      RegExp(r'\s+(?:a\s+(?:day|week|month|year)|every\s+\d+\s+\w+)$');

  /// Shortens trial subtitles so the days left and post-trial price stay
  /// visible on narrow 360 dp phones without ellipsis truncation.
  static String _compactTrialSubtitle(String raw) {
    var out = raw
        .replaceFirstMapped(_endsInDaysRe, (m) => '${m[1]}d left')
        .replaceFirstMapped(_endedDaysAgoRe, (m) => 'Ended ${m[1]}d ago')
        .replaceFirst(', stops automatically', ', auto-stops');
    out = out.replaceFirst(_trailingCycleRe, '');
    return out;
  }
}

class _PaydaySplitList extends StatelessWidget {
  const _PaydaySplitList({
    required this.tokens,
    required this.split,
    required this.frost,
  });

  final RpTokens tokens;
  final PaydaySplitResult split;
  final bool frost;

  @override
  Widget build(BuildContext context) {
    return ListView(
      padding: const EdgeInsets.fromLTRB(16, 4, 16, 136),
      children: [
        for (final bucket in split.buckets) ...[
          MatteCard(
            tokens: tokens,
            padding: const EdgeInsets.all(14),
            child: Column(
              crossAxisAlignment: CrossAxisAlignment.start,
              children: [
                Row(
                  children: [
                    Expanded(
                      child: Column(
                        crossAxisAlignment: CrossAxisAlignment.start,
                        children: [
                          Text(
                            '${bucket.label}: ${bucket.rangeText}',
                            style: Theme.of(context).textTheme.titleMedium,
                          ),
                        ],
                      ),
                    ),
                    FrostMoney(
                      bucket.total.text,
                      tokens: tokens,
                      frost: frost,
                      hero: true,
                      style: Theme.of(context).textTheme.titleLarge,
                    ),
                  ],
                ),
                if (bucket.items.isEmpty) ...[
                  const SizedBox(height: 10),
                  Text(
                    'No bills due in this paycheck.',
                    style: Theme.of(context).textTheme.bodySmall,
                  ),
                ] else ...[
                  const SizedBox(height: 10),
                  for (final item in bucket.items) ...[
                    InkWell(
                      onTap: () => showBillDetailSheet(context, sub: item.sub),
                      child: Padding(
                        padding: const EdgeInsets.symmetric(vertical: 8),
                        child: Row(
                          children: [
                            BrandIcon(
                              slug: item.sub.view.iconSlug,
                              tokens: tokens,
                              size: 28,
                            ),
                            const SizedBox(width: 10),
                            Expanded(
                              child: Column(
                                crossAxisAlignment: CrossAxisAlignment.start,
                                children: [
                                  Text(
                                    item.sub.name,
                                    style:
                                        Theme.of(context).textTheme.bodyLarge,
                                  ),
                                  Text(
                                    item.dueText,
                                    style:
                                        Theme.of(context).textTheme.bodySmall,
                                  ),
                                ],
                              ),
                            ),
                            FrostMoney(
                              item.amount.text,
                              tokens: tokens,
                              frost: frost,
                              style: Theme.of(context)
                                  .textTheme
                                  .bodyLarge
                                  ?.copyWith(fontWeight: FontWeight.w600),
                            ),
                          ],
                        ),
                      ),
                    ),
                  ],
                ],
              ],
            ),
          ),
          const SizedBox(height: 12),
        ],
      ],
    );
  }
}

Future<void> showPaydayDaysSheet(BuildContext context) {
  final ctrl = AppScope.of(context);
  return showModalBottomSheet<void>(
    context: context,
    isScrollControlled: true,
    backgroundColor: Colors.transparent,
    builder: (ctx) => _PaydayDaysBody(initial: ctrl.settings.paydaySplit),
  );
}

class _PaydayDaysBody extends StatefulWidget {
  const _PaydayDaysBody({required this.initial});
  final PaydaySplitConfig initial;

  @override
  State<_PaydayDaysBody> createState() => _PaydayDaysBodyState();
}

class _PaydayDaysBodyState extends State<_PaydayDaysBody> {
  late int _dayA = widget.initial.dayA;
  late int _dayB = widget.initial.dayB;

  @override
  Widget build(BuildContext context) {
    final ctrl = AppScope.of(context);
    final tokens = ctrl.tokens;
    final valid = _dayA >= 1 && _dayB <= 31 && _dayA < _dayB;

    return FrostedSurface(
      tokens: tokens,
      borderRadius: RpTokens.sheetRadius,
      padding: const EdgeInsets.fromLTRB(20, 12, 20, 20),
      child: SafeArea(
        top: false,
        child: SizedBox(
          height: MediaQuery.of(context).size.height * 0.78,
          child: Column(
            crossAxisAlignment: CrossAxisAlignment.stretch,
            children: [
              Center(
                child: Container(
                  width: 40,
                  height: 4,
                  decoration: BoxDecoration(
                    color: tokens.mutedInk.withValues(alpha: 0.35),
                    borderRadius: BorderRadius.circular(2),
                  ),
                ),
              ),
              const SizedBox(height: 12),
              Row(
                children: [
                  Expanded(
                    child: Text(
                      'Change paydays',
                      style: Theme.of(context).textTheme.titleLarge,
                    ),
                  ),
                  IconButton(
                    onPressed: () => Navigator.of(context).pop(),
                    icon: UiIcon('close', color: tokens.primaryInk),
                    tooltip: 'Close',
                  ),
                ],
              ),
              Expanded(
                child: RepaintBoundary(
                  child: SingleChildScrollView(
                  child: Column(
                    crossAxisAlignment: CrossAxisAlignment.start,
                    children: [
                      Text(
                        'First payday: Pick a day',
                        style: Theme.of(context).textTheme.titleMedium,
                      ),
                      const SizedBox(height: 8),
                      _DayNumberGrid(
                        tokens: tokens,
                        selected: _dayA,
                        onPick: (d) => setState(() => _dayA = d),
                      ),
                      const SizedBox(height: 16),
                      Text(
                        'Second payday: Pick a day',
                        style: Theme.of(context).textTheme.titleMedium,
                      ),
                      const SizedBox(height: 8),
                      _DayNumberGrid(
                        tokens: tokens,
                        selected: _dayB,
                        onPick: (d) => setState(() => _dayB = d),
                      ),
                      if (!valid) ...[
                        const SizedBox(height: 10),
                        Text(
                          'Pick a second payday after the first one.',
                          style: Theme.of(context)
                              .textTheme
                              .bodySmall
                              ?.copyWith(color: RpPalette.crimson600),
                        ),
                      ],
                    ],
                  ),
                ),
                ),
              ),
              const SizedBox(height: 12),
              GlassPrimaryButton(
                tokens: tokens,
                onPressed: valid
                    ? () async {
                        await ctrl.updateSettings({
                          'paydaySplit': {
                            'enabled': true,
                            'dayA': _dayA,
                            'dayB': _dayB,
                          },
                        });
                        if (context.mounted) Navigator.of(context).pop();
                      }
                    : null,
                child: const Text('Save'),
              ),
            ],
          ),
        ),
      ),
    );
  }
}

class _DayNumberGrid extends StatelessWidget {
  const _DayNumberGrid({
    required this.tokens,
    required this.selected,
    required this.onPick,
  });

  final RpTokens tokens;
  final int selected;
  final ValueChanged<int> onPick;

  @override
  Widget build(BuildContext context) {
    return Wrap(
      spacing: 6,
      runSpacing: 6,
      children: [
        for (int day = 1; day <= 31; day++)
          SizedBox(
            width: 48,
            height: 48,
            child: InkWell(
              borderRadius: BorderRadius.circular(10),
              onTap: () => onPick(day),
              child: DecoratedBox(
                decoration: BoxDecoration(
                  color:
                      day == selected ? tokens.accentFill : tokens.cardBg,
                  borderRadius: BorderRadius.circular(10),
                  border: Border.all(
                    color:
                        day == selected ? tokens.accentBorder : tokens.hairline,
                  ),
                ),
                child: Center(
                  child: Text(
                    '$day',
                    style: TextStyle(
                      color: day == selected
                          ? tokens.accentText
                          : tokens.primaryInk,
                      fontWeight:
                          day == selected ? FontWeight.w700 : FontWeight.w500,
                    ),
                  ),
                ),
              ),
            ),
          ),
      ],
    );
  }
}
