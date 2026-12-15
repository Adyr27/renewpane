import 'package:flutter/material.dart';
import '../../core/ffi/dto.dart';
import '../../icons/brand_icon.dart';
import '../../icons/ui_icons.dart';
import '../../privacy/frost_money.dart';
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
      padding: const EdgeInsets.fromLTRB(16, 8, 16, 112),
      children: [
        MatteCard(
          tokens: tokens,
          padding: const EdgeInsets.symmetric(horizontal: 12, vertical: 10),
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
            crossAxisSpacing: 6,
            mainAxisSpacing: 6,
            childAspectRatio: 0.56,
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
          style: Theme.of(context).textTheme.bodySmall,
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
    final visibleIcons = items.take(2).toList();
    final overflow = items.length - visibleIcons.length;

    return MatteCard(
      tokens: tokens,
      padding: const EdgeInsets.all(5),
      borderColor: isToday ? tokens.accentBorder : tokens.hairline,
      backgroundColor: items.isEmpty ? tokens.scaffold : tokens.cardBg,
      borderRadius: 10,
      onTap: onTap,
      child: Column(
        crossAxisAlignment: CrossAxisAlignment.start,
        children: [
          FittedBox(
            fit: BoxFit.scaleDown,
            alignment: Alignment.centerLeft,
            child: Text(
              '$day',
              style: Theme.of(context).textTheme.bodySmall?.copyWith(
                    color: isToday ? tokens.primaryInk : tokens.mutedInk,
                    fontWeight: isToday ? FontWeight.w700 : FontWeight.w500,
                  ),
            ),
          ),
          const Spacer(),
          if (visibleIcons.isNotEmpty)
            FittedBox(
              fit: BoxFit.scaleDown,
              alignment: Alignment.centerLeft,
              child: Row(
                mainAxisSize: MainAxisSize.min,
                children: [
                  for (int idx = 0; idx < visibleIcons.length; idx++) ...[
                    if (idx > 0) const SizedBox(width: 2),
                    BrandIcon(
                      slug: visibleIcons[idx].iconSlug,
                      tokens: tokens,
                      size: 14,
                    ),
                  ],
                ],
              ),
            ),
          if (overflow > 0)
            FittedBox(
              fit: BoxFit.scaleDown,
              alignment: Alignment.centerLeft,
              child: Text(
                '+$overflow',
                style: TextStyle(
                  fontSize: 10,
                  fontWeight: FontWeight.w600,
                  color: tokens.primaryInk,
                ),
              ),
            ),
        ],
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
                      onPressed: () => Navigator.of(context).pop(),
                      icon: UiIcon('close', color: tokens.primaryInk),
                      tooltip: 'Close',
                    ),
                  ],
                ),
                const SizedBox(height: 10),
                Flexible(
                  child: ListView.separated(
                    shrinkWrap: true,
                    itemCount: items.length,
                    separatorBuilder: (_, _) => const SizedBox(height: 8),
                    itemBuilder: (c, i) {
                      final item = items[i];
                      return MatteCard(
                        tokens: tokens,
                        padding: const EdgeInsets.symmetric(
                            horizontal: 14, vertical: 12),
                        child: Row(
                          children: [
                            BrandIcon(
                              slug: item.iconSlug,
                              tokens: tokens,
                              size: 28,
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
                          ],
                        ),
                      );
                    },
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
