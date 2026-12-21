import 'package:flutter/material.dart';
import '../core/ffi/dto.dart';
import '../sheets/add_bill_sheet.dart';
import '../sheets/currency_picker_sheet.dart';
import '../state/app_scope.dart';
import '../theme/glass.dart';
import '../theme/rp_tokens.dart';

class OnboardingFlow extends StatelessWidget {
  const OnboardingFlow({super.key});

  @override
  Widget build(BuildContext context) {
    final ctrl = AppScope.of(context);
    final tokens = ctrl.tokens;
    final step = ctrl.settings.onboardingStep;
    final stepNum = switch (step) {
      OnboardingStep.pickCurrency => 1,
      OnboardingStep.pickTheme => 2,
      OnboardingStep.firstBill => 3,
      _ => 1,
    };

    return Positioned.fill(
      child: ColoredBox(
        color: tokens.scaffold.withValues(alpha: 0.55),
        child: SafeArea(
          child: Center(
            child: SingleChildScrollView(
              padding: const EdgeInsets.all(20),
              child: ConstrainedBox(
                constraints: const BoxConstraints(maxWidth: 460),
                child: FrostedSurface(
                  tokens: tokens,
                  borderRadius: RpTokens.sheetRadius,
                  padding: const EdgeInsets.all(20),
                  child: Column(
                    mainAxisSize: MainAxisSize.min,
                    crossAxisAlignment: CrossAxisAlignment.stretch,
                    children: [
                      Row(
                        children: [
                          for (int i = 1; i <= 3; i++) ...[
                            Container(
                              width: i == stepNum ? 18 : 8,
                              height: 8,
                              decoration: BoxDecoration(
                                color: i == stepNum
                                    ? tokens.primaryCtaBg
                                    : tokens.mutedInk.withValues(alpha: 0.35),
                                borderRadius: BorderRadius.circular(4),
                              ),
                            ),
                            if (i < 3) const SizedBox(width: 6),
                          ],
                          const SizedBox(width: 10),
                          Expanded(
                            child: Text(
                              'Step $stepNum of 3',
                              style: Theme.of(context).textTheme.bodySmall,
                            ),
                          ),
                          SizedBox(
                            height: 48,
                            child: TextButton(
                              onPressed: () => ctrl.setOnboardingStep(
                                  OnboardingStep.skipped),
                              child: Text(
                                'Skip',
                                style: TextStyle(color: tokens.mutedInk),
                              ),
                            ),
                          ),
                        ],
                      ),
                      const SizedBox(height: 16),
                      if (step == OnboardingStep.pickCurrency)
                        _StepCurrency(tokens: tokens)
                      else if (step == OnboardingStep.pickTheme)
                        _StepTheme(tokens: tokens)
                      else
                        _StepFirstBill(tokens: tokens),
                    ],
                  ),
                ),
              ),
            ),
          ),
        ),
      ),
    );
  }
}

class _StepCurrency extends StatelessWidget {
  const _StepCurrency({required this.tokens});
  final RpTokens tokens;

  @override
  Widget build(BuildContext context) {
    final ctrl = AppScope.of(context);
    final popular = ctrl.currencies
        .where((c) => c.popularRank != null && c.popularRank! <= 8)
        .toList()
      ..sort((a, b) => a.popularRank!.compareTo(b.popularRank!));

    return Column(
      crossAxisAlignment: CrossAxisAlignment.stretch,
      children: [
        Text(
          'Which money do you use?',
          style: Theme.of(context).textTheme.titleLarge,
        ),
        const SizedBox(height: 8),
        Text(
          'We show all your totals in this currency. You can change it later.',
          style: Theme.of(context).textTheme.bodyMedium,
        ),
        const SizedBox(height: 16),
        Wrap(
          spacing: 8,
          runSpacing: 8,
          children: [
            for (final c in popular)
              ChoiceChip(
                label: Text('${c.symbol} ${c.code}'),
                selected: ctrl.settings.homeCurrency == c.code,
                selectedColor: tokens.accentFill,
                labelStyle: TextStyle(
                  color: ctrl.settings.homeCurrency == c.code
                      ? tokens.accentText
                      : tokens.primaryInk,
                  fontWeight: FontWeight.w600,
                ),
                side: BorderSide(
                  color: ctrl.settings.homeCurrency == c.code
                      ? tokens.accentBorder
                      : tokens.hairline,
                ),
                onSelected: (_) =>
                    ctrl.updateSettings({'homeCurrency': c.code}),
              ),
          ],
        ),
        const SizedBox(height: 12),
        SizedBox(
          height: 48,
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
                selectedCode: ctrl.settings.homeCurrency,
              );
              if (picked != null) {
                await ctrl.updateSettings({'homeCurrency': picked});
              }
            },
            child: const Text('See all 160 currencies'),
          ),
        ),
        const SizedBox(height: 20),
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
            onPressed: () =>
                ctrl.setOnboardingStep(OnboardingStep.pickTheme),
            child: const Text('Next'),
          ),
        ),
      ],
    );
  }
}

class _StepTheme extends StatelessWidget {
  const _StepTheme({required this.tokens});
  final RpTokens tokens;

  @override
  Widget build(BuildContext context) {
    final ctrl = AppScope.of(context);
    final s = ctrl.settings;

    return Column(
      crossAxisAlignment: CrossAxisAlignment.stretch,
      children: [
        Text(
          'Pick a look',
          style: Theme.of(context).textTheme.titleLarge,
        ),
        const SizedBox(height: 12),
        Row(
          children: [
            for (final mode in RpThemeMode.values) ...[
              Expanded(
                child: Padding(
                  padding: EdgeInsets.only(
                      right: mode == RpThemeMode.system ? 0 : 6),
                  child: GlassCard(
                    tokens: tokens,
                    showShadow: false,
                    backgroundColor:
                        s.themeMode == mode ? tokens.accentFill : null,
                    borderColor:
                        s.themeMode == mode ? tokens.accentBorder : null,
                    padding: const EdgeInsets.symmetric(vertical: 10),
                    onTap: () => ctrl.updateSettings({'themeMode': mode.wire}),
                    child: Center(
                      child: Text(
                        mode.label,
                        style: TextStyle(
                          fontSize: 13,
                          fontWeight: s.themeMode == mode
                              ? FontWeight.w700
                              : FontWeight.w500,
                          color: s.themeMode == mode
                              ? tokens.accentText
                              : tokens.primaryInk,
                        ),
                      ),
                    ),
                  ),
                ),
              ),
            ],
          ],
        ),
        const SizedBox(height: 8),
        Row(
          children: [
            for (final surface in SurfaceStyle.values) ...[
              Expanded(
                child: Padding(
                  padding: EdgeInsets.only(
                      right: surface == SurfaceStyle.cleanMatte ? 0 : 6),
                  child: GlassCard(
                    tokens: tokens,
                    showShadow: false,
                    backgroundColor:
                        s.surfaceStyle == surface ? tokens.accentFill : null,
                    borderColor:
                        s.surfaceStyle == surface ? tokens.accentBorder : null,
                    padding: const EdgeInsets.symmetric(vertical: 10),
                    onTap: () =>
                        ctrl.updateSettings({'surfaceStyle': surface.wire}),
                    child: Center(
                      child: Text(
                        surface.label,
                        style: TextStyle(
                          fontSize: 13,
                          fontWeight: s.surfaceStyle == surface
                              ? FontWeight.w700
                              : FontWeight.w500,
                          color: s.surfaceStyle == surface
                              ? tokens.accentText
                              : tokens.primaryInk,
                        ),
                      ),
                    ),
                  ),
                ),
              ),
            ],
          ],
        ),
        const SizedBox(height: 14),
        Row(
          children: [
            for (final accent in GlassAccentId.values)
              Expanded(
                child: GestureDetector(
                  onTap: () =>
                      ctrl.updateSettings({'glassAccent': accent.wire}),
                  child: Column(
                    children: [
                      Container(
                        width: 42,
                        height: 42,
                        padding: const EdgeInsets.all(3),
                        decoration: BoxDecoration(
                          shape: BoxShape.circle,
                          border: Border.all(
                            color: s.glassAccent == accent
                                ? tokens.accentBorder
                                : Colors.transparent,
                            width: 2,
                          ),
                        ),
                        child: DecoratedBox(
                          decoration: BoxDecoration(
                            shape: BoxShape.circle,
                            gradient: LinearGradient(
                              begin: Alignment.topLeft,
                              end: Alignment.bottomRight,
                              colors: accent.color != null
                                  ? [
                                      accent.color!.withValues(alpha: 0.72),
                                      accent.color!.withValues(alpha: 0.28),
                                    ]
                                  : [
                                      (tokens.isLight
                                              ? Colors.white
                                              : const Color(0xFFF3F1EC))
                                          .withValues(alpha: 0.65),
                                      (tokens.isLight
                                              ? const Color(0xFFEAE5DC)
                                              : const Color(0xFF2E2C29))
                                          .withValues(alpha: 0.45),
                                    ],
                            ),
                            border: Border.all(
                              color: accent.color?.withValues(alpha: 0.8) ??
                                  tokens.specularRimTopLeft,
                            ),
                          ),
                        ),
                      ),
                      const SizedBox(height: 4),
                      Text(
                        accent.shortLabel,
                        maxLines: 1,
                        overflow: TextOverflow.ellipsis,
                        textAlign: TextAlign.center,
                        style: Theme.of(context)
                            .textTheme
                            .bodySmall
                            ?.copyWith(fontSize: 12),
                      ),
                    ],
                  ),
                ),
              ),
          ],
        ),
        const SizedBox(height: 20),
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
                      borderRadius: BorderRadius.circular(14),
                    ),
                  ),
                  onPressed: () =>
                      ctrl.setOnboardingStep(OnboardingStep.pickCurrency),
                  child: const Text('Back'),
                ),
              ),
            ),
            const SizedBox(width: 10),
            Expanded(
              child: SizedBox(
                height: 48,
                child: ElevatedButton(
                  style: ElevatedButton.styleFrom(
                    backgroundColor: tokens.primaryCtaBg,
                    foregroundColor: tokens.primaryCtaInk,
                    shape: RoundedRectangleBorder(
                      borderRadius: BorderRadius.circular(14),
                    ),
                  ),
                  onPressed: () =>
                      ctrl.setOnboardingStep(OnboardingStep.firstBill),
                  child: const Text('Next'),
                ),
              ),
            ),
          ],
        ),
      ],
    );
  }
}

class _StepFirstBill extends StatelessWidget {
  const _StepFirstBill({required this.tokens});
  final RpTokens tokens;

  @override
  Widget build(BuildContext context) {
    final ctrl = AppScope.of(context);
    return Column(
      crossAxisAlignment: CrossAxisAlignment.stretch,
      children: [
        Text(
          'Add your first bill',
          style: Theme.of(context).textTheme.titleLarge,
        ),
        const SizedBox(height: 8),
        Text(
          'Add a real bill now, or try 3 sample bills first. You can clear the samples with one tap.',
          style: Theme.of(context).textTheme.bodyMedium,
        ),
        const SizedBox(height: 18),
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
            onPressed: () => showAddBillSheet(context),
            child: const Text('Add my first bill'),
          ),
        ),
        const SizedBox(height: 10),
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
            onPressed: ctrl.loadSamples,
            child: const Text('Load 3 sample bills'),
          ),
        ),
        const SizedBox(height: 8),
        Row(
          mainAxisAlignment: MainAxisAlignment.spaceBetween,
          children: [
            SizedBox(
              height: 48,
              child: TextButton(
                onPressed: () =>
                    ctrl.setOnboardingStep(OnboardingStep.pickTheme),
                child: Text('Back', style: TextStyle(color: tokens.mutedInk)),
              ),
            ),
            SizedBox(
              height: 48,
              child: TextButton(
                onPressed: () async {
                  final raw = await ctrl.nativeBridge.openJsonDocument();
                  if (raw == null) return;
                  await ctrl.engine.importBackup(raw);
                  await ctrl.setOnboardingStep(OnboardingStep.completed);
                  await ctrl.refreshAll();
                },
                child: Text(
                  'Load a backup file',
                  style: TextStyle(color: tokens.primaryInk),
                ),
              ),
            ),
          ],
        ),
      ],
    );
  }
}

class NotifPrePromptSheet extends StatelessWidget {
  const NotifPrePromptSheet({super.key, required this.tokens});
  final RpTokens tokens;

  @override
  Widget build(BuildContext context) {
    final ctrl = AppScope.of(context);
    return Positioned.fill(
      child: ColoredBox(
        color: tokens.scaffold.withValues(alpha: 0.55),
        child: Center(
          child: Padding(
            padding: const EdgeInsets.all(24),
            child: FrostedSurface(
              tokens: tokens,
              borderRadius: RpTokens.sheetRadius,
              padding: const EdgeInsets.all(20),
              child: Column(
                mainAxisSize: MainAxisSize.min,
                crossAxisAlignment: CrossAxisAlignment.stretch,
                children: [
                  Text(
                    'Get a reminder before bills charge?',
                    style: Theme.of(context).textTheme.titleLarge,
                  ),
                  const SizedBox(height: 8),
                  Text(
                    'Renewpane can remind you 3 days before a payment or trial ends.',
                    style: Theme.of(context).textTheme.bodyMedium,
                  ),
                  const SizedBox(height: 18),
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
                      onPressed: () => ctrl.dismissNotifPrePrompt(turnOn: true),
                      child: const Text('Turn on reminders'),
                    ),
                  ),
                  const SizedBox(height: 8),
                  SizedBox(
                    height: 48,
                    child: TextButton(
                      onPressed: () =>
                          ctrl.dismissNotifPrePrompt(turnOn: false),
                      child: Text(
                        'Not now',
                        style: TextStyle(color: tokens.mutedInk),
                      ),
                    ),
                  ),
                ],
              ),
            ),
          ),
        ),
      ),
    );
  }
}
