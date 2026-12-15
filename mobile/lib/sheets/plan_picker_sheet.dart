import 'package:flutter/material.dart';
import '../core/ffi/dto.dart';
import '../icons/brand_icon.dart';
import '../icons/ui_icons.dart';
import '../state/app_scope.dart';
import '../theme/glass.dart';
import '../theme/rp_tokens.dart';
import 'bill_form_sheet.dart';

Future<bool?> showPlanPickerSheet(
  BuildContext context, {
  required String slug,
}) {
  return showModalBottomSheet<bool>(
    context: context,
    isScrollControlled: true,
    backgroundColor: Colors.transparent,
    builder: (ctx) => _PlanPickerBody(slug: slug),
  );
}

class _PlanPickerBody extends StatefulWidget {
  const _PlanPickerBody({required this.slug});
  final String slug;

  @override
  State<_PlanPickerBody> createState() => _PlanPickerBodyState();
}

class _PlanPickerBodyState extends State<_PlanPickerBody> {
  CatalogServiceDetail? _detail;
  bool _loading = true;

  @override
  void initState() {
    super.initState();
    WidgetsBinding.instance.addPostFrameCallback((_) async {
      final ctrl = AppScope.of(context);
      final d = await ctrl.engine.getCatalogService(widget.slug);
      if (mounted) {
        setState(() {
          _detail = d;
          _loading = false;
        });
      }
    });
  }

  String _cycleLabel(String cycle) {
    switch (cycle) {
      case 'weekly':
        return 'every week';
      case 'quarterly':
        return 'every 3 months';
      case 'yearly':
        return 'every year';
      default:
        return 'every month';
    }
  }

  @override
  Widget build(BuildContext context) {
    final ctrl = AppScope.of(context);
    final tokens = ctrl.tokens;
    final detail = _detail;

    return FrostedSurface(
      tokens: tokens,
      borderRadius: RpTokens.sheetRadius,
      padding: const EdgeInsets.fromLTRB(20, 12, 20, 24),
      child: SafeArea(
        top: false,
        child: _loading || detail == null
            ? const SizedBox(
                height: 200,
                child: Center(child: CircularProgressIndicator()),
              )
            : Column(
                mainAxisSize: MainAxisSize.min,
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
                  const SizedBox(height: 14),
                  Row(
                    children: [
                      BrandIcon(slug: detail.slug, tokens: tokens, size: 36),
                      const SizedBox(width: 12),
                      Expanded(
                        child: Text(
                          'Pick a ${detail.name} plan',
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
                  const SizedBox(height: 12),
                  for (final plan in detail.plans) ...[
                    MatteCard(
                      tokens: tokens,
                      padding: const EdgeInsets.all(14),
                      borderColor:
                          plan.popular ? tokens.accentBorder : tokens.hairline,
                      onTap: () async {
                        final saved = await showBillFormSheet(
                          context,
                          prefill: BillFormPrefill(
                            name: detail.name,
                            serviceSlug: detail.slug,
                            category: detail.category,
                            amountMinor: plan.price.minor,
                            currencyCode: plan.price.currency,
                            cycleKind: plan.cycle,
                            trialDays: plan.trialDays,
                            trialAutoRenews: plan.trialAutoRenews,
                            brandColor: detail.brandColor,
                            cancelUrl: detail.cancelUrl,
                            cancelStepsHint: detail.cancelStepsHint,
                          ),
                        );
                        if (saved == true && context.mounted) {
                          Navigator.of(context).pop(true);
                        }
                      },
                      child: Row(
                        children: [
                          Expanded(
                            child: Column(
                              crossAxisAlignment: CrossAxisAlignment.start,
                              children: [
                                Text(
                                  plan.label,
                                  style:
                                      Theme.of(context).textTheme.titleMedium,
                                ),
                                const SizedBox(height: 2),
                                Text(
                                  plan.trialDays != null
                                      ? '${plan.trialDays}-day free trial, then ${plan.price.text} ${_cycleLabel(plan.cycle)}'
                                      : '${plan.price.text} ${_cycleLabel(plan.cycle)}',
                                  style: Theme.of(context).textTheme.bodySmall,
                                ),
                              ],
                            ),
                          ),
                          UiIcon('chevron_right',
                              size: 20, color: tokens.mutedInk),
                        ],
                      ),
                    ),
                    const SizedBox(height: 8),
                  ],
                  const SizedBox(height: 4),
                  SizedBox(
                    height: 48,
                    child: OutlinedButton(
                      style: OutlinedButton.styleFrom(
                        foregroundColor: tokens.primaryInk,
                        side: BorderSide(color: tokens.hairline),
                        shape: RoundedRectangleBorder(
                          borderRadius: BorderRadius.circular(14),
                        ),
                      ),
                      onPressed: () async {
                        final saved = await showBillFormSheet(
                          context,
                          prefill: BillFormPrefill(
                            name: detail.name,
                            serviceSlug: detail.slug,
                            category: detail.category,
                            amountMinor: 0,
                            currencyCode: ctrl.settings.homeCurrency,
                            cycleKind: 'monthly',
                            brandColor: detail.brandColor,
                            cancelUrl: detail.cancelUrl,
                            cancelStepsHint: detail.cancelStepsHint,
                          ),
                        );
                        if (saved == true && context.mounted) {
                          Navigator.of(context).pop(true);
                        }
                      },
                      child: const Text('Enter custom price'),
                    ),
                  ),
                ],
              ),
      ),
    );
  }
}
