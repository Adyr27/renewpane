import 'dart:math' as math;
import 'package:flutter/material.dart';
import '../core/ffi/dto.dart';
import '../core/format/plain_time.dart';
import '../icons/brand_icon.dart';
import '../icons/ui_icons.dart';
import '../state/app_scope.dart';
import '../theme/glass.dart';
import '../theme/rp_palette.dart';
import '../theme/rp_tokens.dart';
import 'currency_picker_sheet.dart';

class BillFormPrefill {
  const BillFormPrefill({
    required this.name,
    required this.serviceSlug,
    required this.category,
    required this.amountMinor,
    required this.currencyCode,
    required this.cycleKind,
    this.trialDays,
    this.trialAutoRenews = true,
    this.brandColor,
    this.cancelUrl,
    this.cancelStepsHint,
  });

  final String name;
  final String serviceSlug;
  final String category;
  final int amountMinor;
  final String currencyCode;
  final String cycleKind;
  final int? trialDays;
  final bool trialAutoRenews;
  final String? brandColor;
  final String? cancelUrl;
  final String? cancelStepsHint;
}

Future<bool?> showBillFormSheet(
  BuildContext context, {
  SubscriptionItem? existing,
  BillFormPrefill? prefill,
}) {
  return showModalBottomSheet<bool>(
    context: context,
    isScrollControlled: true,
    backgroundColor: Colors.transparent,
    builder: (ctx) => _BillFormBody(existing: existing, prefill: prefill),
  );
}

class _BillFormBody extends StatefulWidget {
  const _BillFormBody({this.existing, this.prefill});

  final SubscriptionItem? existing;
  final BillFormPrefill? prefill;

  @override
  State<_BillFormBody> createState() => _BillFormBodyState();
}

class _BillFormBodyState extends State<_BillFormBody> {
  final _nameCtrl = TextEditingController();
  final _priceCtrl = TextEditingController();
  final _postPriceCtrl = TextEditingController();
  final _customEveryCtrl = TextEditingController(text: '2');
  final _cancelUrlCtrl = TextEditingController();
  final _notesCtrl = TextEditingController();

  String _currency = 'USD';
  String _category = 'streaming';
  String _iconSlug = 'icon-tv';
  String _cycleKind = 'monthly'; // weekly, monthly, quarterly, yearly, custom_interval
  String _customUnit = 'weeks'; // days, weeks, months
  DateTime _nextDate = DateTime.now().add(const Duration(days: 7));
  bool _isTrial = false;
  DateTime _trialEndsOn = DateTime.now().add(const Duration(days: 7));
  bool _autoRenews = true;
  String? _brandColor;
  String? _cancelStepsHint;
  String? _error;
  bool _saving = false;
  bool _seeded = false;

  @override
  void didChangeDependencies() {
    super.didChangeDependencies();
    if (_seeded) return;
    _seeded = true;
    final ctrl = AppScope.of(context);
    _currency = ctrl.settings.homeCurrency;

    if (widget.existing != null) {
      final s = widget.existing!;
      _nameCtrl.text = s.name;
      _currency = s.currencyCode;
      _category = s.category;
      _iconSlug = s.serviceSlug ?? s.view.iconSlug;
      _brandColor = s.brandColor;
      _cancelStepsHint = s.cancelStepsHint;
      _cancelUrlCtrl.text = s.cancelUrl ?? '';
      _notesCtrl.text = s.notes;

      final c = s.cycle;
      final kind = c['kind'] as String? ?? 'monthly';
      if (kind == 'trial') {
        _isTrial = true;
        _trialEndsOn = DateTime.tryParse(c['trialEndsOn'] as String? ?? '') ??
            _trialEndsOn;
        _autoRenews = c['autoRenews'] as bool? ?? true;
        _cycleKind = c['postTrialCycle'] as String? ?? 'monthly';
        final postMinor = (c['postTrialAmountMinor'] as num?)?.toInt() ?? 0;
        _postPriceCtrl.text = _formatMinorInput(postMinor, _currency, ctrl.currencies);
        _priceCtrl.text = _postPriceCtrl.text;
      } else {
        _cycleKind = kind;
        if (kind == 'custom_interval') {
          _customEveryCtrl.text = '${c['every'] ?? 2}';
          _customUnit = c['unit'] as String? ?? 'weeks';
        }
        _nextDate =
            DateTime.tryParse(c['anchorDate'] as String? ?? '') ?? _nextDate;
        _priceCtrl.text =
            _formatMinorInput(s.amountMinor, _currency, ctrl.currencies);
      }
    } else if (widget.prefill != null) {
      final p = widget.prefill!;
      _nameCtrl.text = p.name;
      _currency = p.currencyCode;
      _category = p.category;
      _iconSlug = p.serviceSlug;
      _brandColor = p.brandColor;
      _cancelStepsHint = p.cancelStepsHint;
      _cancelUrlCtrl.text = p.cancelUrl ?? '';
      _cycleKind = p.cycleKind;
      final formatted =
          _formatMinorInput(p.amountMinor, _currency, ctrl.currencies);
      _priceCtrl.text = formatted;
      _postPriceCtrl.text = formatted;
      if (p.trialDays != null && p.trialDays! > 0) {
        _isTrial = true;
        _autoRenews = p.trialAutoRenews;
        _trialEndsOn = DateTime.now().add(Duration(days: p.trialDays!));
      }
    } else {
      _priceCtrl.text = '0.00';
      _postPriceCtrl.text = '0.00';
    }
  }

  @override
  void dispose() {
    _nameCtrl.dispose();
    _priceCtrl.dispose();
    _postPriceCtrl.dispose();
    _customEveryCtrl.dispose();
    _cancelUrlCtrl.dispose();
    _notesCtrl.dispose();
    super.dispose();
  }

  int _decimalsFor(String code, List<CurrencyInfo> list) {
    for (final c in list) {
      if (c.code == code) return c.decimals;
    }
    return 2;
  }

  String _formatMinorInput(
      int minor, String code, List<CurrencyInfo> list) {
    final dec = _decimalsFor(code, list);
    if (dec == 0) return minor.toString();
    final factor = math.pow(10, dec).toInt();
    final whole = minor ~/ factor;
    final frac = (minor % factor).abs().toString().padLeft(dec, '0');
    return '$whole.$frac';
  }

  int? _parseMajorToMinor(String raw, String code, List<CurrencyInfo> list) {
    final clean = raw.trim().replaceAll(',', '');
    if (clean.isEmpty) return 0;
    final val = double.tryParse(clean);
    if (val == null || val.isNaN || val.isInfinite || val < 0) return null;
    final dec = _decimalsFor(code, list);
    final factor = math.pow(10, dec).toDouble();
    return (val * factor).round();
  }

  Future<void> _pickDate({required bool trial}) async {
    final initial = trial ? _trialEndsOn : _nextDate;
    final picked = await showDatePicker(
      context: context,
      initialDate: initial,
      firstDate: DateTime(2020),
      lastDate: DateTime(2040),
    );
    if (picked != null) {
      setState(() {
        if (trial) {
          _trialEndsOn = picked;
        } else {
          _nextDate = picked;
        }
      });
    }
  }

  Future<void> _save() async {
    final ctrl = AppScope.of(context);
    final name = _nameCtrl.text.trim();
    if (name.isEmpty || name.length > 80) {
      setState(() => _error = 'Please enter a bill name.');
      return;
    }

    final minor = _parseMajorToMinor(
      _isTrial ? '0' : _priceCtrl.text,
      _currency,
      ctrl.currencies,
    );
    if (minor == null) {
      setState(() => _error = 'The price must be 0 or more.');
      return;
    }

    late final Map<String, dynamic> cycle;
    if (_isTrial) {
      final postMinor = _parseMajorToMinor(
        _autoRenews
            ? (_postPriceCtrl.text.trim().isEmpty
                ? _priceCtrl.text
                : _postPriceCtrl.text)
            : '0',
        _currency,
        ctrl.currencies,
      );
      if (postMinor == null) {
        setState(() => _error = 'The price after the trial must be 0 or more.');
        return;
      }
      final days = _trialEndsOn.difference(DateTime.now()).inDays.clamp(1, 3650);
      final postCycle = (_cycleKind == 'custom_interval') ? 'monthly' : _cycleKind;
      cycle = {
        'kind': 'trial',
        'durationDays': days,
        'trialEndsOn': todayIsoDate(_trialEndsOn),
        'postTrialCycle': postCycle,
        'postTrialAmountMinor': postMinor,
        'autoRenews': _autoRenews,
      };
    } else {
      final anchor = todayIsoDate(_nextDate);
      switch (_cycleKind) {
        case 'weekly':
          cycle = {'kind': 'weekly', 'anchorDate': anchor};
        case 'quarterly':
          cycle = {
            'kind': 'quarterly',
            'dayOfMonth': _nextDate.day,
            'anchorDate': anchor,
          };
        case 'yearly':
          cycle = {
            'kind': 'yearly',
            'month': _nextDate.month,
            'dayOfMonth': _nextDate.day,
            'anchorDate': anchor,
          };
        case 'custom_interval':
          final every = int.tryParse(_customEveryCtrl.text.trim()) ?? 0;
          if (every < 1) {
            setState(() => _error = 'Custom repeat must be 1 or more.');
            return;
          }
          cycle = {
            'kind': 'custom_interval',
            'every': every,
            'unit': _customUnit,
            'anchorDate': anchor,
          };
        default:
          cycle = {
            'kind': 'monthly',
            'dayOfMonth': _nextDate.day,
            'anchorDate': anchor,
          };
      }
    }

    setState(() {
      _saving = true;
      _error = null;
    });

    try {
      final draft = <String, dynamic>{
        if (widget.existing != null) 'id': widget.existing!.id,
        'name': name,
        'serviceSlug': _iconSlug,
        'category': _category,
        'amountMinor': minor,
        'currencyCode': _currency,
        'cycle': cycle,
        'cancelUrl': _cancelUrlCtrl.text.trim().isEmpty
            ? null
            : _cancelUrlCtrl.text.trim(),
        'cancelStepsHint': _cancelStepsHint,
        'notes': _notesCtrl.text.trim(),
        if (_brandColor != null) 'brandColor': _brandColor,
      };
      await ctrl.upsertBill(draft);
      if (mounted) Navigator.of(context).pop(true);
    } on RenewpaneException catch (e) {
      setState(() => _error = e.message);
    } finally {
      if (mounted) setState(() => _saving = false);
    }
  }

  @override
  Widget build(BuildContext context) {
    final ctrl = AppScope.of(context);
    final tokens = ctrl.tokens;
    final customIcons = IconRegistry.bundle?.custom ?? const <IconVectorEntry>[];
    final maxHeight = MediaQuery.of(context).size.height * 0.88;

    return Padding(
      padding: EdgeInsets.only(bottom: MediaQuery.of(context).viewInsets.bottom),
      child: SizedBox(
        height: maxHeight,
        child: FrostedSurface(
          tokens: tokens,
          borderRadius: RpTokens.sheetRadius,
          padding: const EdgeInsets.fromLTRB(20, 12, 20, 20),
          child: Column(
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
                  BrandIcon(slug: _iconSlug, tokens: tokens, size: 30),
                  const SizedBox(width: 10),
                  Expanded(
                    child: Text(
                      widget.existing == null ? 'Add bill' : 'Edit bill',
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
              const SizedBox(height: 8),
              Expanded(
                child: SingleChildScrollView(
                  padding: const EdgeInsets.only(top: 12),
                  child: Column(
                    crossAxisAlignment: CrossAxisAlignment.stretch,
                    children: [
                      TextField(
                        controller: _nameCtrl,
                        maxLength: 80,
                        style: TextStyle(color: tokens.primaryInk),
                        decoration: _inputDeco(tokens, 'Name'),
                      ),
                      const SizedBox(height: 10),
                      Row(
                        children: [
                          if (!_isTrial)
                            Expanded(
                              flex: 2,
                              child: TextField(
                                controller: _priceCtrl,
                                keyboardType:
                                    const TextInputType.numberWithOptions(
                                        decimal: true),
                                style: TextStyle(color: tokens.primaryInk),
                                decoration: _inputDeco(tokens, 'Price'),
                              ),
                            ),
                          if (!_isTrial) const SizedBox(width: 10),
                          Expanded(
                            child: SizedBox(
                              height: 54,
                              child: OutlinedButton(
                                style: OutlinedButton.styleFrom(
                                  foregroundColor: tokens.primaryInk,
                                  side: BorderSide(color: tokens.hairline),
                                  shape: RoundedRectangleBorder(
                                    borderRadius: BorderRadius.circular(12),
                                  ),
                                ),
                                onPressed: () async {
                                  final picked = await showCurrencyPickerSheet(
                                    context,
                                    tokens: tokens,
                                    currencies: ctrl.currencies,
                                    selectedCode: _currency,
                                  );
                                  if (picked != null) {
                                    setState(() => _currency = picked);
                                  }
                                },
                                child: Text(_currency),
                              ),
                            ),
                          ),
                        ],
                      ),
                      const SizedBox(height: 14),
                      SwitchListTile(
                        contentPadding: EdgeInsets.zero,
                        title: Text(
                          'This is a free trial',
                          style: Theme.of(context).textTheme.titleMedium,
                        ),
                        value: _isTrial,
                        onChanged: (v) => setState(() => _isTrial = v),
                      ),
                      if (_isTrial) ...[
                        const SizedBox(height: 8),
                        _DatePickerRow(
                          tokens: tokens,
                          label: 'Trial ends on',
                          value: formatPlainDate(_trialEndsOn),
                          onTap: () => _pickDate(trial: true),
                        ),
                        const SizedBox(height: 10),
                        SwitchListTile(
                          contentPadding: EdgeInsets.zero,
                          title: Text(
                            'Will it charge after the trial?',
                            style: Theme.of(context).textTheme.bodyLarge,
                          ),
                          value: _autoRenews,
                          onChanged: (v) => setState(() => _autoRenews = v),
                        ),
                        if (_autoRenews) ...[
                          const SizedBox(height: 8),
                          TextField(
                            controller: _postPriceCtrl,
                            keyboardType: const TextInputType.numberWithOptions(
                                decimal: true),
                            style: TextStyle(color: tokens.primaryInk),
                            decoration:
                                _inputDeco(tokens, 'Price after the trial'),
                          ),
                        ],
                      ] else ...[
                        const SizedBox(height: 8),
                        _DatePickerRow(
                          tokens: tokens,
                          label: 'Next payment date',
                          value: formatPlainDate(_nextDate),
                          onTap: () => _pickDate(trial: false),
                        ),
                      ],
                      const SizedBox(height: 14),
                      Text(
                        'How often',
                        style: Theme.of(context).textTheme.titleMedium,
                      ),
                      const SizedBox(height: 8),
                      Wrap(
                        spacing: 8,
                        runSpacing: 8,
                        children: [
                          for (final opt in const [
                            ('weekly', 'Every week'),
                            ('monthly', 'Every month'),
                            ('quarterly', 'Every 3 months'),
                            ('yearly', 'Every year'),
                            ('custom_interval', 'Custom'),
                          ])
                            ChoiceChip(
                              label: Text(opt.$2),
                              selected: _cycleKind == opt.$1,
                              selectedColor: tokens.accentFill,
                              labelStyle: TextStyle(
                                color: _cycleKind == opt.$1
                                    ? tokens.accentText
                                    : tokens.primaryInk,
                              ),
                              side: BorderSide(
                                color: _cycleKind == opt.$1
                                    ? tokens.accentBorder
                                    : tokens.hairline,
                              ),
                              onSelected: (_) =>
                                  setState(() => _cycleKind = opt.$1),
                            ),
                        ],
                      ),
                      if (_cycleKind == 'custom_interval' && !_isTrial) ...[
                        const SizedBox(height: 10),
                        Row(
                          children: [
                            Expanded(
                              child: TextField(
                                controller: _customEveryCtrl,
                                keyboardType: TextInputType.number,
                                style: TextStyle(color: tokens.primaryInk),
                                decoration: _inputDeco(tokens, 'Every'),
                              ),
                            ),
                            const SizedBox(width: 10),
                            Expanded(
                              flex: 2,
                              child: DropdownButtonFormField<String>(
                                initialValue: _customUnit,
                                dropdownColor: tokens.cardBg,
                                style: TextStyle(color: tokens.primaryInk),
                                decoration: _inputDeco(tokens, 'Unit'),
                                items: const [
                                  DropdownMenuItem(
                                      value: 'days', child: Text('days')),
                                  DropdownMenuItem(
                                      value: 'weeks', child: Text('weeks')),
                                  DropdownMenuItem(
                                      value: 'months', child: Text('months')),
                                ],
                                onChanged: (v) {
                                  if (v != null) {
                                    setState(() => _customUnit = v);
                                  }
                                },
                              ),
                            ),
                          ],
                        ),
                      ],
                      if (customIcons.isNotEmpty) ...[
                        const SizedBox(height: 16),
                        Text(
                          'Icon',
                          style: Theme.of(context).textTheme.titleMedium,
                        ),
                        const SizedBox(height: 8),
                        SizedBox(
                          height: 64,
                          child: ListView.separated(
                            scrollDirection: Axis.horizontal,
                            itemCount: customIcons.length,
                            separatorBuilder: (_, _) =>
                                const SizedBox(width: 8),
                            itemBuilder: (ctx, i) {
                              final icon = customIcons[i];
                              final selected = _iconSlug == icon.slug;
                              return MatteCard(
                                tokens: tokens,
                                padding: const EdgeInsets.all(10),
                                borderColor: selected
                                    ? tokens.accentBorder
                                    : tokens.hairline,
                                backgroundColor: selected
                                    ? tokens.accentFill
                                    : tokens.cardBg,
                                onTap: () => setState(() {
                                  _iconSlug = icon.slug;
                                  if (icon.category != null) {
                                    _category = icon.category!;
                                  }
                                }),
                                child: BrandIcon(
                                  slug: icon.slug,
                                  tokens: tokens,
                                  size: 28,
                                  color: selected
                                      ? tokens.accentText
                                      : tokens.primaryInk,
                                ),
                              );
                            },
                          ),
                        ),
                      ],
                      const SizedBox(height: 14),
                      TextField(
                        controller: _cancelUrlCtrl,
                        keyboardType: TextInputType.url,
                        style: TextStyle(color: tokens.primaryInk),
                        decoration:
                            _inputDeco(tokens, 'Cancel page link (optional)'),
                      ),
                      const SizedBox(height: 10),
                      TextField(
                        controller: _notesCtrl,
                        maxLines: 2,
                        maxLength: 500,
                        style: TextStyle(color: tokens.primaryInk),
                        decoration: _inputDeco(tokens, 'Notes (optional)'),
                      ),
                      if (_error != null) ...[
                        const SizedBox(height: 8),
                        Text(
                          _error!,
                          style: Theme.of(context)
                              .textTheme
                              .bodySmall
                              ?.copyWith(color: RpPalette.crimson600),
                        ),
                      ],
                      const SizedBox(height: 12),
                      SizedBox(
                        height: 50,
                        child: ElevatedButton(
                          style: ElevatedButton.styleFrom(
                            backgroundColor: tokens.primaryCtaBg,
                            foregroundColor: tokens.primaryCtaInk,
                            shape: RoundedRectangleBorder(
                              borderRadius: BorderRadius.circular(14),
                            ),
                          ),
                          onPressed: _saving ? null : _save,
                          child: const Text('Save'),
                        ),
                      ),
                    ],
                  ),
                ),
              ),
            ],
          ),
        ),
      ),
    );
  }

  InputDecoration _inputDeco(RpTokens tokens, String label) {
    return InputDecoration(
      labelText: label,
      labelStyle: TextStyle(color: tokens.mutedInk),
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
    );
  }
}

class _DatePickerRow extends StatelessWidget {
  const _DatePickerRow({
    required this.tokens,
    required this.label,
    required this.value,
    required this.onTap,
  });

  final RpTokens tokens;
  final String label;
  final String value;
  final VoidCallback onTap;

  @override
  Widget build(BuildContext context) {
    return MatteCard(
      tokens: tokens,
      padding: const EdgeInsets.symmetric(horizontal: 14, vertical: 14),
      onTap: onTap,
      child: Row(
        children: [
          UiIcon('calendar', size: 20, color: tokens.mutedInk),
          const SizedBox(width: 12),
          Expanded(
            child: Text(label, style: Theme.of(context).textTheme.bodyLarge),
          ),
          Text(
            value,
            style: Theme.of(context)
                .textTheme
                .titleMedium
                ?.copyWith(fontWeight: FontWeight.w600),
          ),
        ],
      ),
    );
  }
}
