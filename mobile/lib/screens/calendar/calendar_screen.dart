import 'dart:io' show Platform;
import 'dart:ui' as ui;
import 'package:flutter/foundation.dart' show kDebugMode;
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

class CalendarScreen extends StatefulWidget {
  const CalendarScreen({super.key});

  @override
  State<CalendarScreen> createState() => _CalendarScreenState();
}

class _CalendarScreenState extends State<CalendarScreen> {
  static final bool _isFlutterTest =
      Platform.environment.containsKey('FLUTTER_TEST');

  int? _selectedDay;
  int? _lastYear;
  int? _lastMonth;
  CalendarMonth? _cachedCal;
  List<({int day, CalendarItem item})> _cachedMonthBills = const [];

  final GlobalKey _gridBoundaryKey =
      GlobalKey(debugLabel: 'CalendarMonthGridBoundary');
  ui.Image? _bakedGrid;
  _CalendarGridBakeKey? _bakedGridKey;
  _CalendarGridBakeKey? _targetGridKey;
  double _targetDpr = 1.0;
  int _atlasVersion = 0;
  bool _bakeScheduled = false;
  bool _capturing = false;
  int _captureRetries = 0;

  @override
  void initState() {
    super.initState();
    IconRegistry.addListener(_onAtlasReady);
  }

  @override
  void dispose() {
    IconRegistry.removeListener(_onAtlasReady);
    _disposeImageLater(_bakedGrid);
    _bakedGrid = null;
    _bakedGridKey = null;
    _targetGridKey = null;
    super.dispose();
  }

  void _disposeImageLater(ui.Image? img) {
    if (img == null) return;
    WidgetsBinding.instance.addPostFrameCallback((_) => img.dispose());
  }

  void _onAtlasReady() {
    if (!mounted || _isFlutterTest) return;
    final prev = _bakedGrid;
    setState(() {
      _atlasVersion++;
      _bakedGrid = null;
      _bakedGridKey = null;
    });
    _disposeImageLater(prev);
  }

  void _scheduleGridBake() {
    if (_bakeScheduled || _capturing) return;
    _bakeScheduled = true;
    WidgetsBinding.instance.addPostFrameCallback((_) {
      _bakeScheduled = false;
      if (!mounted || _capturing) return;
      final target = _targetGridKey;
      if (target == null || _bakedGridKey == target) return;
      final boundary = _gridBoundaryKey.currentContext?.findRenderObject()
          as RenderRepaintBoundary?;
      if (boundary == null || !boundary.attached || boundary.size.isEmpty) {
        return;
      }
      if (kDebugMode && boundary.debugNeedsPaint) {
        if (_captureRetries < 2) {
          _captureRetries++;
          _scheduleGridBake();
        }
        return;
      }
      _captureGrid(boundary, target, _targetDpr);
    });
  }

  Future<void> _captureGrid(
    RenderRepaintBoundary boundary,
    _CalendarGridBakeKey key,
    double dpr,
  ) async {
    _capturing = true;
    var shouldReschedule = false;
    ui.Image? img;
    try {
      img = await boundary.toImage(pixelRatio: dpr);
      if (!mounted || img.width <= 0 || img.height <= 0) {
        img.dispose();
        return;
      }
      if (_targetGridKey != key) {
        img.dispose();
        shouldReschedule = true;
        return;
      }
      final captured = img;
      img = null;
      final prev = _bakedGrid;
      setState(() {
        _bakedGrid = captured;
        _bakedGridKey = key;
      });
      if (prev != null && !identical(prev, captured)) {
        _disposeImageLater(prev);
      }
    } catch (_) {
      img?.dispose();
      if (_targetGridKey != key) {
        shouldReschedule = true;
      }
    } finally {
      _capturing = false;
      if (mounted && shouldReschedule && _bakedGridKey != _targetGridKey) {
        _scheduleGridBake();
      }
    }
  }

  static String _monthFull(String title) {
    final trimmed = title.trim();
    if (trimmed.isEmpty) return 'this month';
    return trimmed.split(' ').first;
  }

  static String _monthShort(String title) {
    final full = _monthFull(title);
    if (full.length <= 3) return full;
    return full.substring(0, 3);
  }

  @override
  Widget build(BuildContext context) {
    final ctrl = AppScope.of(context);
    final tokens = ctrl.tokens;
    final cal = ctrl.calendar;
    final frost = ctrl.settings.privacyFrost;

    if (cal == null) {
      return const Center(child: CircularProgressIndicator());
    }

    // Reset day selection if the displayed month changed.
    if (_lastYear != ctrl.calYear || _lastMonth != ctrl.calMonth) {
      _lastYear = ctrl.calYear;
      _lastMonth = ctrl.calMonth;
      _selectedDay = null;
    }

    final todayParts = ctrl.today.split('-');
    final todayYear = int.tryParse(todayParts[0]) ?? 0;
    final todayMonth = int.tryParse(todayParts[1]) ?? 0;
    final todayDay = int.tryParse(todayParts[2]) ?? 0;
    final isCurrentMonth =
        ctrl.calYear == todayYear && ctrl.calMonth == todayMonth;

    final totalCells = cal.firstWeekday + cal.daysInMonth;
    final rows = (totalCells / 7).ceil();

    final monthFull = _monthFull(cal.title);
    final monthShort = _monthShort(cal.title);

    // Cache flattened & sorted month bills per CalendarMonth instance so
    // tapping individual days does ZERO re-sorting!
    if (!identical(_cachedCal, cal)) {
      _cachedCal = cal;
      final sortedDays = cal.days.keys.toList()..sort();
      _cachedMonthBills = [
        for (final d in sortedDays)
          for (final item in (cal.days[d] ?? const <CalendarItem>[]))
            (day: d, item: item),
      ];
    }
    final monthBills = _cachedMonthBills;

    final int? selectedDay = _selectedDay;
    final List<({int day, CalendarItem item})> visibleAgenda = selectedDay == null
        ? monthBills
        : [
            for (final item in (cal.days[selectedDay] ?? const <CalendarItem>[]))
              (day: selectedDay, item: item),
          ];

    return ListView(
      key: const PageStorageKey('calendar_list'),
      scrollCacheExtent: const ScrollCacheExtent.pixels(600.0),
      padding: const EdgeInsets.fromLTRB(10, 6, 10, 116),
      children: [
        GlassCard(
          tokens: tokens,
          showShadow: false,
          padding: const EdgeInsets.symmetric(horizontal: 10, vertical: 8),
          child: Row(
            children: [
              SizedBox(
                width: 48,
                height: 48,
                child: IconButton(
                  onPressed: () {
                    setState(() => _selectedDay = null);
                    ctrl.prevMonth();
                  },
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
                  onPressed: () {
                    setState(() => _selectedDay = null);
                    ctrl.nextMonth();
                  },
                  icon: UiIcon('chevron_right', color: tokens.primaryInk),
                  tooltip: 'Next month',
                ),
              ),
            ],
          ),
        ),
        const SizedBox(height: 10),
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
        Builder(
          builder: (context) {
            // Compute cell width & icon size ONCE instead of 35 LayoutBuilders
            // and avoid shrinkWrap GridView double-layout pass!
            final availW = MediaQuery.sizeOf(context).width - 20.0;
            final dpr = MediaQuery.devicePixelRatioOf(context);
            final textScale = MediaQuery.textScalerOf(context).scale(1.0);
            final cellW = (availW - 24.0) / 7.0;
            final cellH = cellW / 0.86;
            final iconSize = cellW >= 46.0 ? 26.0 : 22.0;

            final gridKey = _CalendarGridBakeKey(
              cal: cal,
              selectedDay: selectedDay,
              todayDay: todayDay,
              isCurrentMonth: isCurrentMonth,
              isLight: tokens.isLight,
              isLiquidGlass: tokens.isLiquidGlass,
              accent: tokens.accent,
              availW: availW,
              dpr: dpr,
              textScale: textScale,
              atlasVersion: _atlasVersion,
            );

            final ui.Image? activeBaked;
            if (_isFlutterTest) {
              activeBaked = null;
            } else if (_bakedGrid != null && _bakedGridKey == gridKey) {
              activeBaked = _bakedGrid;
              _targetGridKey = gridKey;
              _targetDpr = dpr;
            } else {
              activeBaked = null;
              if (_targetGridKey != gridKey) {
                _targetGridKey = gridKey;
                _captureRetries = 0;
              }
              _targetDpr = dpr;
              final stale = _bakedGrid;
              if (stale != null) {
                _bakedGrid = null;
                _bakedGridKey = null;
                _disposeImageLater(stale);
              }
              _scheduleGridBake();
            }

            return RepaintBoundary(
              key: _gridBoundaryKey,
              child: _BakedGridHost(
                bakedImage: activeBaked,
                child: Column(
                  children: [
                    for (int r = 0; r < rows; r++) ...[
                      if (r > 0) const SizedBox(height: 4),
                      SizedBox(
                        height: cellH,
                        child: Row(
                          children: [
                            for (int c = 0; c < 7; c++) ...[
                              if (c > 0) const SizedBox(width: 4),
                              Expanded(
                                child: () {
                                  final index = r * 7 + c;
                                  final dayNum = index - cal.firstWeekday + 1;
                                  if (dayNum < 1 || dayNum > cal.daysInMonth) {
                                    return const SizedBox.shrink();
                                  }
                                  final items =
                                      cal.days[dayNum] ?? const <CalendarItem>[];
                                  final isToday =
                                      isCurrentMonth && dayNum == todayDay;
                                  final isSelected = selectedDay == dayNum;
                                  return _DayCell(
                                    tokens: tokens,
                                    day: dayNum,
                                    items: items,
                                    isToday: isToday,
                                    isSelected: isSelected,
                                    iconSize: iconSize,
                                    onTap: () {
                                      setState(() {
                                        _selectedDay = (_selectedDay == dayNum)
                                            ? null
                                            : dayNum;
                                      });
                                    },
                                  );
                                }(),
                              ),
                            ],
                          ],
                        ),
                      ),
                    ],
                  ],
                ),
              ),
            );
          },
        ),
        const SizedBox(height: 16),
        Padding(
          padding: const EdgeInsets.symmetric(horizontal: 4),
          child: Row(
            children: [
              Expanded(
                child: Text(
                  selectedDay == null
                      ? 'Bills in $monthFull (${monthBills.length})'
                      : '$monthShort $selectedDay',
                  style: Theme.of(context).textTheme.titleLarge,
                  maxLines: 1,
                  overflow: TextOverflow.ellipsis,
                ),
              ),
              if (selectedDay != null)
                RpPressButton(
                  semanticLabel: 'Show all bills in $monthFull',
                  borderRadius: 12,
                  onTap: () => setState(() => _selectedDay = null),
                  child: Container(
                    padding:
                        const EdgeInsets.symmetric(horizontal: 12, vertical: 6),
                    decoration: BoxDecoration(
                      color: tokens.accentFill,
                      borderRadius: BorderRadius.circular(12),
                      border: Border.all(color: tokens.accentBorder),
                    ),
                    child: Text(
                      'Show all',
                      style: TextStyle(
                        fontSize: 13,
                        fontWeight: FontWeight.w600,
                        color: tokens.accentText,
                      ),
                    ),
                  ),
                ),
            ],
          ),
        ),
        const SizedBox(height: 10),
        if (visibleAgenda.isEmpty)
          GlassCard(
            tokens: tokens,
            showShadow: false,
            padding: const EdgeInsets.symmetric(horizontal: 16, vertical: 16),
            child: Text(
              selectedDay == null
                  ? 'Nothing due in $monthFull.'
                  : 'Nothing due on $monthShort $selectedDay.',
              style: Theme.of(context).textTheme.bodyMedium,
            ),
          )
        else
          for (final entry in visibleAgenda) ...[
            _CalendarAgendaRow(
              tokens: tokens,
              item: entry.item,
              dateLabel: '$monthShort ${entry.day}',
              frost: frost,
              onTap: () async {
                final sub = await ctrl.findBillById(entry.item.id);
                if (sub != null && context.mounted) {
                  await showBillDetailSheet(context, sub: sub);
                }
              },
            ),
            const SizedBox(height: 8),
          ],
      ],
    );
  }
}

class _CalendarGridBakeKey {
  const _CalendarGridBakeKey({
    required this.cal,
    required this.selectedDay,
    required this.todayDay,
    required this.isCurrentMonth,
    required this.isLight,
    required this.isLiquidGlass,
    required this.accent,
    required this.availW,
    required this.dpr,
    required this.textScale,
    required this.atlasVersion,
  });

  final CalendarMonth cal;
  final int? selectedDay;
  final int todayDay;
  final bool isCurrentMonth;
  final bool isLight;
  final bool isLiquidGlass;
  final GlassAccentId accent;
  final double availW;
  final double dpr;
  final double textScale;
  final int atlasVersion;

  @override
  bool operator ==(Object other) {
    if (identical(this, other)) return true;
    return other is _CalendarGridBakeKey &&
        identical(cal, other.cal) &&
        selectedDay == other.selectedDay &&
        todayDay == other.todayDay &&
        isCurrentMonth == other.isCurrentMonth &&
        isLight == other.isLight &&
        isLiquidGlass == other.isLiquidGlass &&
        accent == other.accent &&
        availW == other.availW &&
        dpr == other.dpr &&
        textScale == other.textScale &&
        atlasVersion == other.atlasVersion;
  }

  @override
  int get hashCode => Object.hash(
        identityHashCode(cal),
        selectedDay,
        todayDay,
        isCurrentMonth,
        isLight,
        isLiquidGlass,
        accent,
        availW,
        dpr,
        textScale,
        atlasVersion,
      );
}

/// Hosts the live 31-cell calendar grid for layout, hit-testing, semantics,
/// and `find.text(...)` compatibility while painting only a single baked GPU
/// `ui.Image` quad during scrolling.
class _BakedGridHost extends SingleChildRenderObjectWidget {
  const _BakedGridHost({
    required this.bakedImage,
    required super.child,
  });

  final ui.Image? bakedImage;

  @override
  _RenderBakedGridHost createRenderObject(BuildContext context) {
    return _RenderBakedGridHost(bakedImage: bakedImage);
  }

  @override
  void updateRenderObject(
    BuildContext context,
    _RenderBakedGridHost renderObject,
  ) {
    renderObject.bakedImage = bakedImage;
  }
}

class _RenderBakedGridHost extends RenderProxyBox {
  _RenderBakedGridHost({ui.Image? bakedImage}) : _bakedImage = bakedImage;

  ui.Image? _bakedImage;
  static final Paint _bakePaint = Paint()
    ..filterQuality = FilterQuality.none
    ..isAntiAlias = false;

  ui.Image? get bakedImage => _bakedImage;
  set bakedImage(ui.Image? value) {
    if (identical(_bakedImage, value)) return;
    _bakedImage = value;
    markNeedsPaint();
  }

  @override
  void paint(PaintingContext context, Offset offset) {
    final img = _bakedImage;
    if (img == null) {
      super.paint(context, offset);
      return;
    }
    final dst = offset & size;
    final src = Rect.fromLTWH(
      0,
      0,
      img.width.toDouble(),
      img.height.toDouble(),
    );
    context.canvas.drawImageRect(img, src, dst, _bakePaint);
  }
}

class _CalendarAgendaRow extends StatelessWidget {
  const _CalendarAgendaRow({
    required this.tokens,
    required this.item,
    required this.dateLabel,
    required this.frost,
    required this.onTap,
  });

  final RpTokens tokens;
  final CalendarItem item;
  final String dateLabel;
  final bool frost;
  final VoidCallback onTap;

  @override
  Widget build(BuildContext context) {
    return GlassCard(
      tokens: tokens,
      showShadow: false,
      borderColor: item.isTrial
          ? RpPalette.crimson600.withValues(alpha: 0.65)
          : null,
      padding: const EdgeInsets.symmetric(horizontal: 14, vertical: 12),
      onTap: onTap,
      child: Row(
        children: [
          GlassIconWell(
            tokens: tokens,
            size: 40,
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
                  style: Theme.of(context).textTheme.titleMedium,
                  maxLines: 1,
                  overflow: TextOverflow.ellipsis,
                ),
                const SizedBox(height: 2),
                Wrap(
                  spacing: 8,
                  runSpacing: 4,
                  crossAxisAlignment: WrapCrossAlignment.center,
                  children: [
                    Text(
                      dateLabel,
                      style: Theme.of(context).textTheme.bodySmall,
                    ),
                    if (item.isTrial)
                      Container(
                        padding: const EdgeInsets.symmetric(
                            horizontal: 7, vertical: 1.5),
                        decoration: BoxDecoration(
                          color: RpPalette.crimson600.withValues(alpha: 0.16),
                          borderRadius: BorderRadius.circular(6),
                          border: Border.all(
                            color: RpPalette.crimson600.withValues(alpha: 0.55),
                            width: 0.75,
                          ),
                        ),
                        child: Text(
                          'Free trial',
                          style: TextStyle(
                            fontSize: 11,
                            fontWeight: FontWeight.w600,
                            color: tokens.isLight
                                ? RpPalette.crimson600
                                : RpPalette.paper50,
                          ),
                        ),
                      ),
                  ],
                ),
              ],
            ),
          ),
          const SizedBox(width: 10),
          ConstrainedBox(
            constraints: const BoxConstraints(maxWidth: 116),
            child: FittedBox(
              fit: BoxFit.scaleDown,
              alignment: Alignment.centerRight,
              child: FrostMoney(
                item.amount.text,
                tokens: tokens,
                frost: frost,
                textAlign: TextAlign.end,
                style: Theme.of(context).textTheme.titleMedium?.copyWith(
                      fontWeight: FontWeight.w600,
                    ),
              ),
            ),
          ),
          const SizedBox(width: 6),
          UiIcon('chevron_right', size: 16, color: tokens.mutedInk),
        ],
      ),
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
    required this.isSelected,
    required this.iconSize,
    this.onTap,
  });

  final RpTokens tokens;
  final int day;
  final List<CalendarItem> items;
  final bool isToday;
  final bool isSelected;
  final double iconSize;
  final VoidCallback? onTap;

  @override
  Widget build(BuildContext context) {
    final hasTrial = items.any((i) => i.isTrial);
    final overflow = items.length > 1 ? items.length - 1 : 0;

    final Color? cellBorder = isSelected
        ? tokens.accentBorder
        : (isToday
            ? tokens.accentBorder
            : (hasTrial
                ? RpPalette.crimson600.withValues(alpha: 0.65)
                : null));

    final Color? cellBg = isSelected
        ? tokens.accentFill
        : (items.isEmpty
            ? tokens.cardFillBottom
                .withValues(alpha: tokens.isLiquidGlass ? 0.30 : 0.45)
            : (isToday ? tokens.accentFill : null));

    return GlassCard(
      tokens: tokens,
      showShadow: false,
      sampleBackdrop: false,
      padding: const EdgeInsets.all(4),
      borderColor: cellBorder,
      backgroundColor: cellBg,
      borderRadius: 12.0,
      onTap: onTap,
      child: Stack(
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
                        fontSize: 11,
                        fontWeight: FontWeight.w700,
                        height: 1.15,
                        color: tokens.primaryCtaInk,
                      ),
                    ),
                  )
                : Text(
                    '$day',
                    style: TextStyle(
                      fontSize: 12,
                      fontWeight: (items.isNotEmpty || isSelected)
                          ? FontWeight.w700
                          : FontWeight.w500,
                      height: 1.1,
                      color: isSelected
                          ? tokens.accentText
                          : (items.isNotEmpty
                              ? tokens.primaryInk
                              : tokens.mutedInk),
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
              alignment: const Alignment(0, 0.36),
              child: BrandIcon(
                slug: items.first.iconSlug,
                tokens: tokens,
                size: iconSize,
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
                          showShadow: false,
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
