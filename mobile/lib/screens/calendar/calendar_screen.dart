import 'package:flutter/material.dart';
import '../../core/ffi/dto.dart';
import '../../icons/brand_icon.dart';
import '../../icons/ui_icons.dart';
import '../../privacy/frost_money.dart';
import '../../sheets/bill_detail_sheet.dart';
import '../../state/app_scope.dart';
import '../../theme/glass.dart';
import '../../theme/rp_palette.dart';
import '../../theme/rp_tokens.dart';

class CalendarScreen extends StatelessWidget {
  const CalendarScreen({super.key});

  @override
  Widget build(BuildContext context) {
    final ctrl = AppScope.of(context);
    final tokens = ctrl.tokens;
    final cal = ctrl.calendar;
    final frost = ctrl.settings.privacyFrost;

    if (cal == null) {
      return const Center(child: CircularProgressIndicator());
    }

    final todayParts = ctrl.today.split('-');
    final todayYear = int.tryParse(todayParts[0]) ?? 0;
    final todayMonth = int.tryParse(todayParts[1]) ?? 0;
    final todayDay = int.tryParse(todayParts[2]) ?? 0;
    final isCurrentMonth =
        ctrl.calYear == todayYear && ctrl.calMonth == todayMonth;

    final totalCells = cal.firstWeekday + cal.daysInMonth;
    final rows = (totalCells / 7).ceil();

    return ListView(
      padding: const EdgeInsets.fromLTRB(12, 8, 12, 112),
      children: [
        GlassCard(
          tokens: tokens,
          padding: const EdgeInsets.symmetric(horizontal: 10, vertical: 10),
          child: Row(
            children: [
              SizedBox(
                width: 48,
                height: 48,
                child: IconButton(
                  onPressed: ctrl.prevMonth,
                  icon: UiIcon('chevron_left', color: tokens.primaryInk),
                  tooltip: 'Previous month',
                ),
              ),
              Expanded(
                child: Column(
                  children: [
                    Text(
                      cal.title,
                      style: Theme.of(context).textTheme.titleLarge,
                    ),
                    const SizedBox(height: 2),
                    FrostMoney(
                      cal.monthTotal.text,
                      tokens: tokens,
                      frost: frost,
                      hero: true,
                      style: Theme.of(context).textTheme.bodySmall,
                    ),
                  ],
                ),
              ),
              SizedBox(
                width: 48,
                height: 48,
                child: IconButton(
                  onPressed: ctrl.nextMonth,
                  icon: UiIcon('chevron_right', color: tokens.primaryInk),
                  tooltip: 'Next month',
                ),
              ),
            ],
          ),
        ),
        const SizedBox(height: 12),
        Row(
          children: const [
            _WeekdayLabel('Sun'),
            _WeekdayLabel('Mon'),
            _WeekdayLabel('Tue'),
            _WeekdayLabel('Wed'),
            _WeekdayLabel('Thu'),
            _WeekdayLabel('Fri'),
            _WeekdayLabel('Sat'),
          ],
        ),
        const SizedBox(height: 6),
        GridView.builder(
          shrinkWrap: true,
          physics: const NeverScrollableScrollPhysics(),
          itemCount: rows * 7,
          gridDelegate: const SliverGridDelegateWithFixedCrossAxisCount(
            crossAxisCount: 7,
            crossAxisSpacing: 5,
            mainAxisSpacing: 5,
            childAspectRatio: 1.0,
          ),
          itemBuilder: (ctx, index) {
            final dayNum = index - cal.firstWeekday + 1;
            if (dayNum < 1 || dayNum > cal.daysInMonth) {
              return const SizedBox.shrink();
            }
            final items = cal.days[dayNum] ?? const <CalendarItem>[];
            final isToday = isCurrentMonth && dayNum == todayDay;
            return _DayCell(
              tokens: tokens,
              day: dayNum,
              items: items,
              isToday: isToday,
              onTap: items.isEmpty
                  ? null
                  : () => showCalendarDaySheet(
                        context,
                        tokens: tokens,
                        title: '${cal.title.split(' ').first} $dayNum',
                        items: items,
                        frost: frost,
                      ),
            );
          },
        ),
      ],
    );
  }
}

class _WeekdayLabel extends StatelessWidget {
  const _WeekdayLabel(this.label);
  final String label;

  @override
  Widget build(BuildContext context) {
    return Expanded(
      child: Center(
        child: Text(
          label,
          style: Theme.of(context).textTheme.bodySmall?.copyWith(
                fontSize: 12,
                fontWeight: FontWeight.w500,
              ),
          maxLines: 1,
          overflow: TextOverflow.clip,
        ),
      ),
    );
  }
}

class _DayCell extends StatelessWidget {
  const _DayCell({
    required this.tokens,
    required this.day,
    required this.items,
    required this.isToday,
    this.onTap,
  });

  final RpTokens tokens;
  final int day;
  final List<CalendarItem> items;
  final bool isToday;
  final VoidCallback? onTap;

  @override
  Widget build(BuildContext context) {
    final hasTrial = items.any((i) => i.isTrial);
    final overflow = items.length > 1 ? items.length - 1 : 0;

    return GlassCard(
      tokens: tokens,
      showShadow: items.isNotEmpty,
      padding: const EdgeInsets.all(4),
      borderColor: isToday
          ? tokens.accentBorder
          : (hasTrial
              ? RpPalette.crimson600.withValues(alpha: 0.65)
              : null),
      backgroundColor: items.isEmpty
          ? tokens.cardFillBottom.withValues(alpha: tokens.isLiquidGlass ? 0.34 : 0.45)
          : (isToday ? tokens.accentFill : null),
      borderRadius: 12.0,
      onTap: onTap,
      child: LayoutBuilder(
        builder: (context, constraints) {
          final iconSize = constraints.maxWidth >= 46 ? 24.0 : 20.0;
          return Stack(
            children: [
              // Top-left day number
              Positioned(
                top: 0,
                left: 1,
                child: isToday
                    ? Container(
                        padding: const EdgeInsets.symmetric(
                            horizontal: 4, vertical: 0.5),
                        decoration: BoxDecoration(
                          color: tokens.primaryCtaBg,
                          borderRadius: BorderRadius.circular(5),
                        ),
                        child: Text(
                          '$day',
                          style: TextStyle(
                            fontSize: 10,
                            fontWeight: FontWeight.w700,
                            height: 1.15,
                            color: tokens.primaryCtaInk,
                          ),
                        ),
                      )
                    : Text(
                        '$day',
                        style: TextStyle(
                          fontSize: 11,
                          fontWeight: items.isNotEmpty
                              ? FontWeight.w700
                              : FontWeight.w500,
                          height: 1.1,
                          color: items.isNotEmpty
                              ? tokens.primaryInk
                              : tokens.mutedInk,
                        ),
                      ),
              ),
              // Top-right +N badge or Crimson trial dot
              if (overflow > 0)
                Positioned(
                  top: 0,
                  right: 0,
                  child: Container(
                    padding:
                        const EdgeInsets.symmetric(horizontal: 4, vertical: 1),
                    decoration: BoxDecoration(
                      color: hasTrial
                          ? RpPalette.crimson600.withValues(alpha: 0.88)
                          : tokens.iconWellBg,
                      borderRadius: BorderRadius.circular(6),
                      border: Border.all(
                        color: hasTrial
                            ? RpPalette.crimson600
                            : tokens.iconWellRim,
                        width: 0.75,
                      ),
                    ),
                    child: Text(
                      '+$overflow',
                      style: TextStyle(
                        fontSize: 9,
                        fontWeight: FontWeight.w700,
                        height: 1.1,
                        color: hasTrial ? RpPalette.paper50 : tokens.primaryInk,
                      ),
                    ),
                  ),
                )
              else if (hasTrial)
                Positioned(
                  top: 2,
                  right: 2,
                  child: Container(
                    width: 6,
                    height: 6,
                    decoration: const BoxDecoration(
                      shape: BoxShape.circle,
                      color: RpPalette.crimson600,
                    ),
                  ),
                ),
              // Centered enlarged primary brand icon
              if (items.isNotEmpty)
                Align(
                  alignment: const Alignment(0, 0.38),
                  child: BrandIcon(
                    slug: items.first.iconSlug,
                    tokens: tokens,
                    size: iconSize,
                  ),
                ),
            ],
          );
        },
      ),
    );
  }
}

Future<void> showCalendarDaySheet(
  BuildContext context, {
  required RpTokens tokens,
  required String title,
  required List<CalendarItem> items,
  required bool frost,
}) {
  return showModalBottomSheet<void>(
    context: context,
    isScrollControlled: true,
    backgroundColor: Colors.transparent,
    builder: (ctx) {
      return FrostedSurface(
        tokens: tokens,
        borderRadius: RpTokens.sheetRadius,
        padding: const EdgeInsets.fromLTRB(20, 12, 20, 24),
        child: SafeArea(
          top: false,
          child: ConstrainedBox(
            constraints: BoxConstraints(
              maxHeight: MediaQuery.of(context).size.height * 0.65,
            ),
            child: Column(
              mainAxisSize: MainAxisSize.min,
              children: [
                Container(
                  width: 40,
                  height: 4,
                  decoration: BoxDecoration(
                    color: tokens.mutedInk.withValues(alpha: 0.35),
                    borderRadius: BorderRadius.circular(2),
                  ),
                ),
                const SizedBox(height: 12),
                Row(
                  children: [
                    Expanded(
                      child: Text(
                        title,
                        style: Theme.of(context).textTheme.titleLarge,
                      ),
                    ),
                    IconButton(
                      onPressed: () => Navigator.of(ctx).pop(),
                      icon: UiIcon('close', color: tokens.primaryInk),
                      tooltip: 'Close',
                    ),
                  ],
                ),
                const SizedBox(height: 10),
                Flexible(
                  child: RepaintBoundary(
                    child: ListView.separated(
                      shrinkWrap: true,
                      itemCount: items.length,
                      separatorBuilder: (_, _) => const SizedBox(height: 8),
                      itemBuilder: (c, i) {
                        final item = items[i];
                        return GlassCard(
                          tokens: tokens,
                          padding: const EdgeInsets.symmetric(
                              horizontal: 14, vertical: 12),
                          onTap: () async {
                            final ctrl = AppScope.of(context);
                            final sub = await ctrl.findBillById(item.id);
                            if (sub != null && context.mounted) {
                              Navigator.of(ctx).pop();
                              await showBillDetailSheet(context, sub: sub);
                            }
                          },
                          child: Row(
                            children: [
                              GlassIconWell(
                                tokens: tokens,
                                size: 38,
                                child: BrandIcon(
                                  slug: item.iconSlug,
                                  tokens: tokens,
                                  size: 22,
                                ),
                              ),
                              const SizedBox(width: 12),
                              Expanded(
                                child: Column(
                                  crossAxisAlignment: CrossAxisAlignment.start,
                                  children: [
                                    Text(
                                      item.name,
                                      style: Theme.of(context)
                                          .textTheme
                                          .titleMedium,
                                    ),
                                    if (item.isTrial)
                                      Text(
                                        'Free trial ends',
                                        style: Theme.of(context)
                                            .textTheme
                                            .bodySmall
                                            ?.copyWith(
                                                color: RpPalette.crimson600),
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
                                    .titleMedium
                                    ?.copyWith(fontWeight: FontWeight.w600),
                              ),
                              const SizedBox(width: 6),
                              UiIcon('chevron_right',
                                  size: 16, color: tokens.mutedInk),
                            ],
                          ),
                        );
                      },
                    ),
                  ),
                ),
              ],
            ),
          ),
        ),
      );
    },
  );
}
