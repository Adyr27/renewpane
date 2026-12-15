import 'package:flutter/material.dart';
import '../core/ffi/dto.dart';
import '../icons/brand_icon.dart';
import '../icons/ui_icons.dart';
import '../state/app_scope.dart';
import '../theme/glass.dart';
import '../theme/rp_palette.dart';
import '../theme/rp_tokens.dart';
import 'bill_form_sheet.dart';

Future<void> showBillDetailSheet(
  BuildContext context, {
  required SubscriptionItem sub,
  bool cancelFocus = false,
}) {
  return showModalBottomSheet<void>(
    context: context,
    isScrollControlled: true,
    backgroundColor: Colors.transparent,
    builder: (ctx) => _BillDetailBody(sub: sub, cancelFocus: cancelFocus),
  );
}

class _BillDetailBody extends StatefulWidget {
  const _BillDetailBody({required this.sub, required this.cancelFocus});

  final SubscriptionItem sub;
  final bool cancelFocus;

  @override
  State<_BillDetailBody> createState() => _BillDetailBodyState();
}

class _BillDetailBodyState extends State<_BillDetailBody> {
  String? _error;
  bool _busy = false;

  Future<void> _openCancelPage() async {
    final url = widget.sub.cancelUrl;
    if (url == null || url.isEmpty) return;
    final ctrl = AppScope.of(context);
    setState(() {
      _busy = true;
      _error = null;
    });
    try {
      final safe = await ctrl.engine.validateCancelUrl(url);
      await ctrl.nativeBridge.openUrl(safe);
    } on RenewpaneException catch (e) {
      setState(() => _error = e.message);
    } finally {
      if (mounted) setState(() => _busy = false);
    }
  }

  Future<void> _queueCancel() async {
    final ctrl = AppScope.of(context);
    setState(() => _busy = true);
    try {
      await ctrl.queueCancel(widget.sub.id);
      if (mounted) Navigator.of(context).pop();
    } on RenewpaneException catch (e) {
      setState(() => _error = e.message);
    } finally {
      if (mounted) setState(() => _busy = false);
    }
  }

  Future<void> _markCancelled() async {
    final ctrl = AppScope.of(context);
    final messenger = ScaffoldMessenger.of(context);
    final id = widget.sub.id;
    final name = widget.sub.name;
    setState(() => _busy = true);
    try {
      await ctrl.markCancelled(id);
      if (!mounted) return;
      Navigator.of(context).pop();
      messenger.showSnackBar(
        SnackBar(
          content: Text('$name marked as cancelled'),
          action: SnackBarAction(
            label: 'Undo',
            onPressed: () => ctrl.reactivateBill(id),
          ),
        ),
      );
    } on RenewpaneException catch (e) {
      setState(() => _error = e.message);
    } finally {
      if (mounted) setState(() => _busy = false);
    }
  }

  Future<void> _deleteBill() async {
    final ctrl = AppScope.of(context);
    setState(() => _busy = true);
    try {
      await ctrl.deleteBill(widget.sub.id);
      if (mounted) Navigator.of(context).pop();
    } on RenewpaneException catch (e) {
      setState(() => _error = e.message);
    } finally {
      if (mounted) setState(() => _busy = false);
    }
  }

  @override
  Widget build(BuildContext context) {
    final ctrl = AppScope.of(context);
    final tokens = ctrl.tokens;
    final sub = widget.sub;
    final showCancelHeadline =
        widget.cancelFocus || sub.isCancelQueued || sub.view.isTrial;

    return FrostedSurface(
      tokens: tokens,
      borderRadius: RpTokens.sheetRadius,
      padding: const EdgeInsets.fromLTRB(20, 12, 20, 24),
      child: SafeArea(
        top: false,
        child: Column(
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
            const SizedBox(height: 16),
            Row(
              children: [
                BrandIcon(slug: sub.view.iconSlug, tokens: tokens, size: 42),
                const SizedBox(width: 14),
                Expanded(
                  child: Column(
                    crossAxisAlignment: CrossAxisAlignment.start,
                    children: [
                      Text(
                        showCancelHeadline
                            ? 'Want to cancel ${sub.name}?'
                            : sub.name,
                        style: Theme.of(context).textTheme.titleLarge,
                      ),
                      const SizedBox(height: 2),
                      Text(
                        '${sub.view.amountText}, ${sub.view.cycleText}',
                        style: Theme.of(context).textTheme.bodyMedium,
                      ),
                    ],
                  ),
                ),
                IconButton(
                  onPressed: () => Navigator.of(context).pop(),
                  icon: UiIcon('close', color: tokens.primaryInk),
                  tooltip: 'Close',
                ),
              ],
            ),
            const SizedBox(height: 14),
            MatteCard(
              tokens: tokens,
              padding: const EdgeInsets.all(14),
              child: Column(
                crossAxisAlignment: CrossAxisAlignment.start,
                children: [
                  Text(
                    sub.view.isTrial
                        ? (sub.view.trialText ?? 'Free trial')
                        : 'Next payment on ${sub.view.nextDueText}',
                    style: Theme.of(context).textTheme.bodyLarge,
                  ),
                  if (sub.cancelStepsHint != null &&
                      sub.cancelStepsHint!.isNotEmpty) ...[
                    const SizedBox(height: 8),
                    Text(
                      sub.cancelStepsHint!,
                      style: Theme.of(context).textTheme.bodySmall,
                    ),
                  ],
                  if (sub.notes.isNotEmpty) ...[
                    const SizedBox(height: 8),
                    Text(
                      sub.notes,
                      style: Theme.of(context).textTheme.bodySmall,
                    ),
                  ],
                ],
              ),
            ),
            if (_error != null) ...[
              const SizedBox(height: 10),
              Text(
                _error!,
                style: Theme.of(context)
                    .textTheme
                    .bodySmall
                    ?.copyWith(color: RpPalette.crimson600),
              ),
            ],
            const SizedBox(height: 16),
            if (sub.cancelUrl != null && sub.cancelUrl!.isNotEmpty) ...[
              SizedBox(
                height: 48,
                child: ElevatedButton(
                  style: ElevatedButton.styleFrom(
                    backgroundColor: tokens.primaryCtaBg,
                    foregroundColor: tokens.primaryCtaInk,
                    shape: RoundedRectangleBorder(
                      borderRadius: BorderRadius.circular(14),
                    ),
                  ),
                  onPressed: _busy ? null : _openCancelPage,
                  child: const Text('Open cancel page'),
                ),
              ),
              const SizedBox(height: 10),
            ],
            if (!sub.isCancelQueued) ...[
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
                  onPressed: _busy ? null : _queueCancel,
                  child: const Text('Add to cancel list'),
                ),
              ),
              const SizedBox(height: 10),
            ],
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
                onPressed: _busy ? null : _markCancelled,
                child: const Text('Mark as cancelled'),
              ),
            ),
            const SizedBox(height: 10),
            Row(
              children: [
                Expanded(
                  child: SizedBox(
                    height: 48,
                    child: TextButton(
                      onPressed: _busy
                          ? null
                          : () {
                              Navigator.of(context).pop();
                              showBillFormSheet(context, existing: sub);
                            },
                      child: Text(
                        'Edit bill',
                        style: TextStyle(color: tokens.primaryInk),
                      ),
                    ),
                  ),
                ),
                Expanded(
                  child: SizedBox(
                    height: 48,
                    child: TextButton(
                      onPressed: _busy ? null : _deleteBill,
                      child: const Text(
                        'Delete',
                        style: TextStyle(color: RpPalette.crimson600),
                      ),
                    ),
                  ),
                ),
              ],
            ),
          ],
        ),
      ),
    );
  }
}
