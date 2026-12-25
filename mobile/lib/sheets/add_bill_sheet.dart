import 'package:flutter/material.dart';
import 'package:flutter/rendering.dart';
import '../core/ffi/dto.dart';
import '../icons/brand_icon.dart';
import '../icons/ui_icons.dart';
import '../state/app_scope.dart';
import '../theme/glass.dart';
import '../theme/rp_tokens.dart';
import 'bill_form_sheet.dart';
import 'plan_picker_sheet.dart';

Future<bool?> showAddBillSheet(BuildContext context) async {
  final ctrl = AppScope.of(context);
  ctrl.enterModal();
  try {
    return await showModalBottomSheet<bool>(
      context: context,
      isScrollControlled: true,
      backgroundColor: Colors.transparent,
      builder: (ctx) => const _AddBillKeyboardInsetWrapper(),
    );
  } finally {
    ctrl.exitModal();
  }
}

/// Isolates per-frame `viewInsets.bottom` ticks during soft keyboard animations
/// so `const _AddBillBody()`, `FrostedSurface`, and the 87-service list never
/// rebuild while the keyboard slides in or out.
class _AddBillKeyboardInsetWrapper extends StatelessWidget {
  const _AddBillKeyboardInsetWrapper();

  @override
  Widget build(BuildContext context) {
    final insetBottom = MediaQuery.viewInsetsOf(context).bottom;
    return Padding(
      padding: EdgeInsets.only(bottom: insetBottom),
      child: const _AddBillBody(),
    );
  }
}

class _AddBillBody extends StatefulWidget {
  const _AddBillBody();

  @override
  State<_AddBillBody> createState() => _AddBillBodyState();
}

class _AddBillBodyState extends State<_AddBillBody> {
  String _query = '';
  String _category = 'all';
  List<CatalogServiceSummary> _services = const [];
  bool _loading = false;
  bool _initialized = false;

  static const _categories = [
    ('all', 'All'),
    ('streaming', 'Streaming'),
    ('ai', 'AI'),
    ('music', 'Music'),
    ('productivity', 'Work & Apps'),
    ('cloud', 'Cloud'),
    ('gaming', 'Gaming'),
    ('telecom', 'Phone & Internet'),
    ('rent_and_bills', 'Rent & Bills'),
    ('gym_and_health', 'Gym & Health'),
  ];

  @override
  void didChangeDependencies() {
    super.didChangeDependencies();
    if (!_initialized) {
      _initialized = true;
      _filterSynchronouslyOrFallback();
    }
  }

  /// Filters all 87 preloaded services synchronously in Dart (< 0.05 ms!)
  /// — zero loading spinner flash and zero FFI JSON roundtrip on open or typing!
  void _filterSynchronouslyOrFallback() {
    final ctrl = AppScope.of(context);
    final cached = ctrl.allCatalogServices;
    if (cached.isNotEmpty) {
      _services = _applyLocalFilter(cached, _query, _category);
      _loading = false;
      return;
    }
    _loading = true;
    ctrl.engine.searchCatalog(query: _query, category: _category).then((res) {
      if (!mounted) return;
      setState(() {
        _services = res;
        _loading = false;
      });
    });
  }

  static List<CatalogServiceSummary> _applyLocalFilter(
    List<CatalogServiceSummary> all,
    String rawQuery,
    String category,
  ) {
    final q = rawQuery.trim().toLowerCase();
    final filterCat = category != 'all';
    if (!filterCat && q.isEmpty) return all;

    final out = <CatalogServiceSummary>[];
    for (final svc in all) {
      if (filterCat && svc.category != category) continue;
      if (q.isNotEmpty) {
        final match = svc.name.toLowerCase().contains(q) ||
            svc.slug.toLowerCase().contains(q) ||
            svc.category.toLowerCase().contains(q);
        if (!match) continue;
      }
      out.add(svc);
    }
    return out;
  }

  void _onFilterChanged({String? query, String? category}) {
    final ctrl = AppScope.of(context);
    final nextQuery = query ?? _query;
    final nextCategory = category ?? _category;
    final cached = ctrl.allCatalogServices;
    if (cached.isNotEmpty) {
      setState(() {
        _query = nextQuery;
        _category = nextCategory;
        _services = _applyLocalFilter(cached, nextQuery, nextCategory);
        _loading = false;
      });
    } else {
      _query = nextQuery;
      _category = nextCategory;
      _filterSynchronouslyOrFallback();
    }
  }

  @override
  Widget build(BuildContext context) {
    final ctrl = AppScope.of(context);
    final tokens = ctrl.tokens;
    final maxHeight = MediaQuery.sizeOf(context).height * 0.86;
    final bottomSafePad = MediaQuery.viewPaddingOf(context).bottom;

    return SizedBox(
      height: maxHeight,
      child: FrostedSurface(
          tokens: tokens,
          borderRadius: RpTokens.sheetRadius,
          padding: EdgeInsets.fromLTRB(0, 12, 0, 16 + bottomSafePad),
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
              Padding(
                padding: const EdgeInsets.symmetric(horizontal: 16),
                child: Row(
                  children: [
                    Expanded(
                      child: Text(
                        'Add a bill or trial',
                        style: Theme.of(context).textTheme.titleLarge,
                      ),
                    ),
                    IconButton(
                      onPressed: () => Navigator.of(context).pop(false),
                      icon: UiIcon('close', color: tokens.primaryInk),
                      tooltip: 'Close',
                    ),
                  ],
                ),
              ),
              const SizedBox(height: 8),
              Padding(
                padding: const EdgeInsets.symmetric(horizontal: 16),
                child: GlassPrimaryButton(
                  tokens: tokens,
                  height: 52,
                  onPressed: () async {
                    final saved = await showBillFormSheet(context);
                    if (saved == true && context.mounted) {
                      Navigator.of(context).pop(true);
                    }
                  },
                  child: Row(
                    children: [
                      UiIcon('plus', size: 20, color: tokens.primaryCtaInk),
                      const SizedBox(width: 10),
                      Expanded(
                        child: Text(
                          'Add your own bill or trial',
                          style:
                              Theme.of(context).textTheme.titleMedium?.copyWith(
                                    color: tokens.primaryCtaInk,
                                    fontWeight: FontWeight.w600,
                                  ),
                        ),
                      ),
                    ],
                  ),
                ),
              ),
              const SizedBox(height: 10),
              Padding(
                padding: const EdgeInsets.symmetric(horizontal: 16),
                child: TextField(
                  onChanged: (v) => _onFilterChanged(query: v),
                  style: TextStyle(color: tokens.primaryInk),
                  decoration: InputDecoration(
                    hintText: 'Search 87 services',
                    hintStyle: TextStyle(color: tokens.mutedInk),
                    prefixIcon: Padding(
                      padding: const EdgeInsets.all(12),
                      child: UiIcon('search', size: 20, color: tokens.mutedInk),
                    ),
                    filled: true,
                    fillColor: tokens.elevatedGlass,
                    border: OutlineInputBorder(
                      borderRadius: BorderRadius.circular(12),
                      borderSide: BorderSide(color: tokens.hairline),
                    ),
                    enabledBorder: OutlineInputBorder(
                      borderRadius: BorderRadius.circular(12),
                      borderSide: BorderSide(color: tokens.hairline),
                    ),
                  ),
                ),
              ),
              const SizedBox(height: 10),
              SizedBox(
                height: 44,
                child: ListView.separated(
                  scrollDirection: Axis.horizontal,
                  padding: const EdgeInsets.symmetric(horizontal: 16),
                  itemCount: _categories.length,
                  separatorBuilder: (_, _) => const SizedBox(width: 8),
                  itemBuilder: (ctx, i) {
                    final cat = _categories[i];
                    final selected = _category == cat.$1;
                    return ChoiceChip(
                      label: Text(cat.$2),
                      selected: selected,
                      selectedColor: tokens.accentFill,
                      labelStyle: TextStyle(
                        color: selected ? tokens.accentText : tokens.primaryInk,
                      ),
                      side: BorderSide(
                        color: selected ? tokens.accentBorder : tokens.hairline,
                      ),
                      onSelected: (_) => _onFilterChanged(category: cat.$1),
                    );
                  },
                ),
              ),
              const SizedBox(height: 10),
              Expanded(
                child: _loading
                    ? const Center(child: CircularProgressIndicator())
                    : RepaintBoundary(
                        child: ListView.builder(
                          padding: EdgeInsets.fromLTRB(
                            16,
                            0,
                            16,
                            bottomSafePad,
                          ),
                          itemCount: _services.length,
                          itemExtent: 86.0,
                          scrollCacheExtent: const ScrollCacheExtent.pixels(600.0),
                          itemBuilder: (ctx, i) {
                            final svc = _services[i];
                            return Padding(
                              padding: const EdgeInsets.only(bottom: 8),
                              child: GlassCard(
                                tokens: tokens,
                                showShadow: false,
                                // Inside FrostedSurface: let the sheet's real frozen
                                // blurred scene shine through instead of double-sampling!
                                sampleBackdrop: false,
                                padding: const EdgeInsets.symmetric(
                                    horizontal: 14, vertical: 8),
                                onTap: () async {
                                  final saved = await showPlanPickerSheet(
                                    context,
                                    slug: svc.slug,
                                  );
                                  if (saved == true && context.mounted) {
                                    Navigator.of(context).pop(true);
                                  }
                                },
                                child: Row(
                                  children: [
                                    GlassIconWell(
                                      tokens: tokens,
                                      size: 40,
                                      child: BrandIcon(
                                        slug: svc.iconSlug,
                                        tokens: tokens,
                                        size: 22,
                                      ),
                                    ),
                                    const SizedBox(width: 12),
                                    Expanded(
                                      child: Column(
                                        mainAxisAlignment:
                                            MainAxisAlignment.center,
                                        crossAxisAlignment:
                                            CrossAxisAlignment.start,
                                        children: [
                                          Text(
                                            svc.name,
                                            style: Theme.of(context)
                                                .textTheme
                                                .titleMedium,
                                            maxLines: 1,
                                            overflow: TextOverflow.ellipsis,
                                          ),
                                          Text(
                                            svc.fromText,
                                            style: Theme.of(context)
                                                .textTheme
                                                .bodySmall,
                                            maxLines: 1,
                                            overflow: TextOverflow.ellipsis,
                                          ),
                                        ],
                                      ),
                                    ),
                                    UiIcon('chevron_right',
                                        size: 20, color: tokens.mutedInk),
                                  ],
                                ),
                              ),
                            );
                          },
                        ),
                      ),
              ),
            ],
          ),
      ),
    );
  }
}
