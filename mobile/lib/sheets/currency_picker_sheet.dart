import 'package:flutter/material.dart';
import 'package:flutter/rendering.dart';
import '../core/ffi/dto.dart';
import '../icons/ui_icons.dart';
import '../theme/glass.dart';
import '../theme/rp_tokens.dart';

Future<String?> showCurrencyPickerSheet(
  BuildContext context, {
  required RpTokens tokens,
  required List<CurrencyInfo> currencies,
  required String selectedCode,
}) {
  return showModalBottomSheet<String>(
    context: context,
    isScrollControlled: true,
    backgroundColor: Colors.transparent,
    builder: (ctx) => _CurrencyPickerBody(
      tokens: tokens,
      currencies: currencies,
      selectedCode: selectedCode,
    ),
  );
}

class _CurrencyPickerBody extends StatefulWidget {
  const _CurrencyPickerBody({
    required this.tokens,
    required this.currencies,
    required this.selectedCode,
  });

  final RpTokens tokens;
  final List<CurrencyInfo> currencies;
  final String selectedCode;

  @override
  State<_CurrencyPickerBody> createState() => _CurrencyPickerBodyState();
}

class _CurrencyPickerBodyState extends State<_CurrencyPickerBody> {
  String _query = '';

  @override
  Widget build(BuildContext context) {
    final q = _query.trim().toLowerCase();
    final sorted = List<CurrencyInfo>.from(widget.currencies)
      ..sort((a, b) {
        final ra = a.popularRank ?? 9999;
        final rb = b.popularRank ?? 9999;
        if (ra != rb) return ra.compareTo(rb);
        return a.code.compareTo(b.code);
      });

    final filtered = sorted.where((c) {
      if (q.isEmpty) return true;
      return c.code.toLowerCase().contains(q) ||
          c.name.toLowerCase().contains(q) ||
          c.symbol.toLowerCase().contains(q);
    }).toList();

    final maxHeight = MediaQuery.of(context).size.height * 0.78;
    return Padding(
      padding: EdgeInsets.only(bottom: MediaQuery.of(context).viewInsets.bottom),
      child: SizedBox(
        height: maxHeight,
        child: FrostedSurface(
          tokens: widget.tokens,
          borderRadius: RpTokens.sheetRadius,
          padding: const EdgeInsets.fromLTRB(16, 12, 16, 16),
          child: Column(
            children: [
              Container(
                width: 40,
                height: 4,
                decoration: BoxDecoration(
                  color: widget.tokens.mutedInk.withValues(alpha: 0.35),
                  borderRadius: BorderRadius.circular(2),
                ),
              ),
              const SizedBox(height: 12),
              Row(
                children: [
                  Expanded(
                    child: Text(
                      'Pick a currency',
                      style: Theme.of(context).textTheme.titleLarge,
                    ),
                  ),
                  IconButton(
                    onPressed: () => Navigator.of(context).pop(),
                    icon: UiIcon('close', color: widget.tokens.primaryInk),
                    tooltip: 'Close',
                  ),
                ],
              ),
              const SizedBox(height: 8),
              TextField(
                onChanged: (v) => setState(() => _query = v),
                style: TextStyle(color: widget.tokens.primaryInk),
                decoration: InputDecoration(
                  hintText: 'Search currencies',
                  hintStyle: TextStyle(color: widget.tokens.mutedInk),
                  prefixIcon: Padding(
                    padding: const EdgeInsets.all(12),
                    child: UiIcon('search', size: 20, color: widget.tokens.mutedInk),
                  ),
                  filled: true,
                  fillColor: widget.tokens.elevatedGlass,
                  border: OutlineInputBorder(
                    borderRadius: BorderRadius.circular(12),
                    borderSide: BorderSide(color: widget.tokens.hairline),
                  ),
                  enabledBorder: OutlineInputBorder(
                    borderRadius: BorderRadius.circular(12),
                    borderSide: BorderSide(color: widget.tokens.hairline),
                  ),
                ),
              ),
              const SizedBox(height: 12),
              Expanded(
                child: RepaintBoundary(
                  child: ListView.builder(
                    itemCount: filtered.length,
                    itemExtent: 84.0,
                    scrollCacheExtent: const ScrollCacheExtent.pixels(600.0),
                    itemBuilder: (ctx, i) {
                      final item = filtered[i];
                      final selected = item.code == widget.selectedCode;
                      return Padding(
                        padding: const EdgeInsets.only(bottom: 8),
                        child: GlassCard(
                          tokens: widget.tokens,
                          showShadow: false,
                          borderColor: selected
                              ? widget.tokens.accentBorder
                              : null,
                          padding: const EdgeInsets.symmetric(
                              horizontal: 14, vertical: 8),
                          onTap: () => Navigator.of(context).pop(item.code),
                          child: Row(
                            children: [
                              SizedBox(
                                width: 44,
                                child: Text(
                                  item.symbol,
                                  style: Theme.of(context)
                                      .textTheme
                                      .titleMedium
                                      ?.copyWith(fontWeight: FontWeight.w600),
                                ),
                              ),
                              Expanded(
                                child: Column(
                                  mainAxisAlignment: MainAxisAlignment.center,
                                  crossAxisAlignment: CrossAxisAlignment.start,
                                  children: [
                                    Text(
                                      item.code,
                                      style: Theme.of(context)
                                          .textTheme
                                          .titleMedium,
                                      maxLines: 1,
                                      overflow: TextOverflow.ellipsis,
                                    ),
                                    Text(
                                      item.name,
                                      style:
                                          Theme.of(context).textTheme.bodySmall,
                                      maxLines: 1,
                                      overflow: TextOverflow.ellipsis,
                                    ),
                                  ],
                                ),
                              ),
                              if (selected)
                                UiIcon('check',
                                    size: 20, color: widget.tokens.primaryInk),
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
      ),
    );
  }
}
