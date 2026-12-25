import 'package:flutter/material.dart';
import 'package:flutter/rendering.dart';
import '../../core/config/distribution.dart';
import '../../core/ffi/dto.dart';
import '../../core/format/plain_time.dart';
import '../../icons/ui_icons.dart';
import '../../sheets/currency_picker_sheet.dart';
import '../../sheets/sync_sheet.dart';
import '../../state/app_scope.dart';
import '../../theme/glass.dart';
import '../../theme/rp_tokens.dart';

class SettingsScreen extends StatefulWidget {
  const SettingsScreen({super.key});

  @override
  State<SettingsScreen> createState() => _SettingsScreenState();
}

class _SettingsScreenState extends State<SettingsScreen> {
  bool _busyBackup = false;
  bool _busyRefresh = false;

  Future<void> _pickQuietTime({required bool isStart}) async {
    final ctrl = AppScope.of(context);
    final current = parseTimeOfDay24h(
      isStart ? ctrl.settings.quietHoursStart : ctrl.settings.quietHoursEnd,
    );
    final picked = await showTimePicker(
      context: context,
      initialTime: current ?? TimeOfDay(hour: isStart ? 22 : 7, minute: 0),
    );
    if (picked != null) {
      await ctrl.updateSettings({
        isStart ? 'quietHoursStart' : 'quietHoursEnd':
            formatTimeOfDay24h(picked),
      });
    }
  }

  Future<void> _exportBackup() async {
    final ctrl = AppScope.of(context);
    final messenger = ScaffoldMessenger.of(context);
    setState(() => _busyBackup = true);
    try {
      final res = await ctrl.engine.exportBackup(
        DateTime.now().toUtc().toIso8601String(),
        ctrl.today,
      );
      final saved =
          await ctrl.nativeBridge.saveDocument(res.fileName, res.json);
      if (mounted && saved) {
        messenger.showSnackBar(
          SnackBar(content: Text('Backup saved (${res.count} bills).')),
        );
      }
    } on RenewpaneException catch (e) {
      if (mounted) {
        messenger.showSnackBar(SnackBar(content: Text(e.message)));
      }
    } finally {
      if (mounted) setState(() => _busyBackup = false);
    }
  }

  Future<void> _importBackup() async {
    final ctrl = AppScope.of(context);
    final messenger = ScaffoldMessenger.of(context);
    setState(() => _busyBackup = true);
    try {
      final raw = await ctrl.nativeBridge.openJsonDocument();
      if (raw == null) return;
      final res = await ctrl.engine.importBackup(raw);
      await ctrl.refreshAll();
      await ctrl.alarmSync.resync(alertsEnabled: ctrl.settings.alertsEnabled);
      if (mounted) {
        messenger.showSnackBar(
          SnackBar(
            content: Text(
              'Loaded backup: ${res.added} added, ${res.updated} updated.',
            ),
          ),
        );
      }
    } on RenewpaneException catch (e) {
      if (mounted) {
        messenger.showSnackBar(SnackBar(content: Text(e.message)));
      }
    } finally {
      if (mounted) setState(() => _busyBackup = false);
    }
  }

  Future<void> _refreshRatesAndCatalog() async {
    final ctrl = AppScope.of(context);
    final messenger = ScaffoldMessenger.of(context);
    setState(() => _busyRefresh = true);
    try {
      await ctrl.refreshCatalogAndFx();
      if (mounted) {
        messenger.showSnackBar(
          const SnackBar(content: Text('Plans and exchange rates updated.')),
        );
      }
    } on RenewpaneException catch (e) {
      if (mounted) {
        messenger.showSnackBar(SnackBar(content: Text(e.message)));
      }
    } finally {
      if (mounted) setState(() => _busyRefresh = false);
    }
  }

  @override
  Widget build(BuildContext context) {
    final ctrl = AppScope.of(context);
    final tokens = ctrl.tokens;
    final s = ctrl.settings;
    final samplesPresent = ctrl.home?.samplesPresent ?? false;
    final coreVersion = ctrl.initResult?.coreVersion ?? '2.0.2';

    return ListView(
      key: const PageStorageKey('settings_list'),
      scrollCacheExtent: const ScrollCacheExtent.pixels(600.0),
      padding: const EdgeInsets.fromLTRB(16, 8, 16, 136),
      children: [
        _SectionTitle(tokens: tokens, title: 'Look'),
        const SizedBox(height: 8),
        GlassCard(
          tokens: tokens,
          showShadow: false,
          padding: const EdgeInsets.all(14),
          child: Column(
            crossAxisAlignment: CrossAxisAlignment.stretch,
            children: [
              Text('Mode', style: Theme.of(context).textTheme.titleMedium),
              const SizedBox(height: 8),
              Row(
                children: [
                  for (final mode in RpThemeMode.values)
                    Expanded(
                      child: Padding(
                        padding: EdgeInsets.only(
                            right: mode == RpThemeMode.system ? 0 : 6),
                        child: _GlassOptionPill(
                          tokens: tokens,
                          label: mode.label,
                          selected: s.themeMode == mode,
                          onTap: () =>
                              ctrl.updateSettings({'themeMode': mode.wire}),
                        ),
                      ),
                    ),
                ],
              ),
              const SizedBox(height: 14),
              Text('Surface', style: Theme.of(context).textTheme.titleMedium),
              const SizedBox(height: 8),
              Row(
                children: [
                  for (final surface in SurfaceStyle.values)
                    Expanded(
                      child: Padding(
                        padding: EdgeInsets.only(
                            right: surface == SurfaceStyle.cleanMatte ? 0 : 6),
                        child: _GlassOptionPill(
                          tokens: tokens,
                          label: surface.label,
                          selected: s.surfaceStyle == surface,
                          onTap: () => ctrl.updateSettings(
                              {'surfaceStyle': surface.wire}),
                        ),
                      ),
                    ),
                ],
              ),
              const SizedBox(height: 14),
              Text('Glass Accent',
                  style: Theme.of(context).textTheme.titleMedium),
              const SizedBox(height: 10),
              Row(
                children: [
                  for (final accent in GlassAccentId.values)
                    Expanded(
                      child: _AccentGlassOrb(
                        accent: accent,
                        tokens: tokens,
                        selected: s.glassAccent == accent,
                        onTap: () =>
                            ctrl.updateSettings({'glassAccent': accent.wire}),
                      ),
                    ),
                ],
              ),
              const SizedBox(height: 14),
              // Stacked label + full-width glass pill prevents 360dp overflow!
              Text('Text size', style: Theme.of(context).textTheme.titleMedium),
              const SizedBox(height: 8),
              Row(
                children: [
                  Expanded(
                    child: Padding(
                      padding: const EdgeInsets.only(right: 6),
                      child: _GlassOptionPill(
                        tokens: tokens,
                        label: 'Normal',
                        selected: !s.largeText,
                        onTap: () =>
                            ctrl.updateSettings({'textScale': 'normal'}),
                      ),
                    ),
                  ),
                  Expanded(
                    child: _GlassOptionPill(
                      tokens: tokens,
                      label: 'Large',
                      selected: s.largeText,
                      onTap: () => ctrl.updateSettings({'textScale': 'large'}),
                    ),
                  ),
                ],
              ),
            ],
          ),
        ),
        const SizedBox(height: 18),
        _SectionTitle(tokens: tokens, title: 'Money'),
        const SizedBox(height: 8),
        GlassCard(
          tokens: tokens,
          showShadow: false,
          padding: const EdgeInsets.symmetric(horizontal: 14, vertical: 14),
          onTap: () async {
            final picked = await showCurrencyPickerSheet(
              context,
              tokens: tokens,
              currencies: ctrl.currencies,
              selectedCode: s.homeCurrency,
            );
            if (picked != null) {
              await ctrl.updateSettings({'homeCurrency': picked});
            }
          },
          child: Row(
            children: [
              Expanded(
                child: Text(
                  'Home currency',
                  style: Theme.of(context).textTheme.titleMedium,
                ),
              ),
              Text(
                s.homeCurrency,
                style: Theme.of(context).textTheme.titleMedium?.copyWith(
                      fontWeight: FontWeight.w600,
                    ),
              ),
              const SizedBox(width: 6),
              UiIcon('chevron_right', size: 18, color: tokens.mutedInk),
            ],
          ),
        ),
        const SizedBox(height: 18),
        _SectionTitle(tokens: tokens, title: 'Sync & Lock'),
        const SizedBox(height: 8),
        GlassCard(
          tokens: tokens,
          showShadow: false,
          padding: const EdgeInsets.symmetric(horizontal: 14, vertical: 14),
          onTap: () => showSyncSheet(context),
          child: Row(
            children: [
              GlassIconWell(
                tokens: tokens,
                size: 38,
                child: UiIcon('lock', size: 18, color: tokens.primaryInk),
              ),
              const SizedBox(width: 12),
              Expanded(
                child: Column(
                  crossAxisAlignment: CrossAxisAlignment.start,
                  children: [
                    Text(
                      'Encrypted sync & recovery key',
                      style: Theme.of(context).textTheme.titleMedium,
                    ),
                    Text(
                      s.e2eKeyVerified
                          ? '24-word key saved. Wi-Fi, folder, and WebDAV ready.'
                          : 'Free private sync with no account needed.',
                      style: Theme.of(context).textTheme.bodySmall,
                    ),
                  ],
                ),
              ),
              UiIcon('chevron_right', size: 18, color: tokens.mutedInk),
            ],
          ),
        ),
        const SizedBox(height: 18),
        _SectionTitle(tokens: tokens, title: 'Reminders'),
        const SizedBox(height: 8),
        GlassCard(
          tokens: tokens,
          showShadow: false,
          padding: const EdgeInsets.symmetric(horizontal: 14, vertical: 8),
          child: Column(
            children: [
              SwitchListTile(
                contentPadding: EdgeInsets.zero,
                title: Text(
                  'Bill reminders',
                  style: Theme.of(context).textTheme.titleMedium,
                ),
                value: s.alertsEnabled,
                onChanged: (v) async {
                  if (v && !ctrl.notificationsAllowed) {
                    await ctrl.nativeBridge.requestNotificationPermission();
                    await ctrl.refreshPermissions();
                  }
                  await ctrl.updateSettings({'alertsEnabled': v});
                },
              ),
              Divider(color: tokens.hairline, height: 1),
              SwitchListTile(
                contentPadding: EdgeInsets.zero,
                title: Text(
                  "Ask 'Still using this?'",
                  style: Theme.of(context).textTheme.titleMedium,
                ),
                value: s.stillUsingPrompts,
                onChanged: (v) =>
                    ctrl.updateSettings({'stillUsingPrompts': v}),
              ),
              Divider(color: tokens.hairline, height: 1),
              ListTile(
                contentPadding: EdgeInsets.zero,
                title: Text(
                  'Quiet hours start',
                  style: Theme.of(context).textTheme.bodyLarge,
                ),
                trailing: Text(
                  formatPlain12hFrom24(s.quietHoursStart),
                  style: Theme.of(context).textTheme.titleMedium,
                ),
                onTap: () => _pickQuietTime(isStart: true),
              ),
              Divider(color: tokens.hairline, height: 1),
              ListTile(
                contentPadding: EdgeInsets.zero,
                title: Text(
                  'Quiet hours end',
                  style: Theme.of(context).textTheme.bodyLarge,
                ),
                trailing: Text(
                  formatPlain12hFrom24(s.quietHoursEnd),
                  style: Theme.of(context).textTheme.titleMedium,
                ),
                onTap: () => _pickQuietTime(isStart: false),
              ),
              if (s.quietHoursStart != null || s.quietHoursEnd != null)
                Align(
                  alignment: Alignment.centerRight,
                  child: TextButton(
                    onPressed: () => ctrl.updateSettings({
                      'quietHoursStart': null,
                      'quietHoursEnd': null,
                    }),
                    child: Text(
                      'Turn off quiet hours',
                      style: TextStyle(color: tokens.mutedInk),
                    ),
                  ),
                ),
              Divider(color: tokens.hairline, height: 1),
              ListTile(
                contentPadding: EdgeInsets.zero,
                title: Text(
                  'Reliable reminders',
                  style: Theme.of(context).textTheme.bodyLarge,
                ),
                trailing: Text(
                  ctrl.exactAlarmsAllowed ? 'On' : 'Off. Tap to fix',
                  style: Theme.of(context).textTheme.bodyMedium?.copyWith(
                        color: ctrl.exactAlarmsAllowed
                            ? tokens.primaryInk
                            : tokens.warning,
                        fontWeight: FontWeight.w600,
                      ),
                ),
                onTap: ctrl.exactAlarmsAllowed
                    ? null
                    : () => ctrl.nativeBridge.openExactAlarmSettings(),
              ),
            ],
          ),
        ),
        const SizedBox(height: 18),
        _SectionTitle(tokens: tokens, title: 'Backup'),
        const SizedBox(height: 8),
        GlassCard(
          tokens: tokens,
          showShadow: false,
          padding: const EdgeInsets.all(14),
          child: Column(
            crossAxisAlignment: CrossAxisAlignment.stretch,
            children: [
              SizedBox(
                height: 48,
                child: OutlinedButton.icon(
                  style: OutlinedButton.styleFrom(
                    foregroundColor: tokens.primaryInk,
                    side: BorderSide(color: tokens.hairline),
                    shape: RoundedRectangleBorder(
                      borderRadius: BorderRadius.circular(12),
                    ),
                  ),
                  onPressed: _busyBackup ? null : _exportBackup,
                  icon: UiIcon('upload', size: 18, color: tokens.primaryInk),
                  label: const Text('Save a backup file'),
                ),
              ),
              const SizedBox(height: 10),
              SizedBox(
                height: 48,
                child: OutlinedButton.icon(
                  style: OutlinedButton.styleFrom(
                    foregroundColor: tokens.primaryInk,
                    side: BorderSide(color: tokens.hairline),
                    shape: RoundedRectangleBorder(
                      borderRadius: BorderRadius.circular(12),
                    ),
                  ),
                  onPressed: _busyBackup ? null : _importBackup,
                  icon: UiIcon('download', size: 18, color: tokens.primaryInk),
                  label: const Text('Load a backup file'),
                ),
              ),
            ],
          ),
        ),
        const SizedBox(height: 18),
        _SectionTitle(tokens: tokens, title: 'Setup guide'),
        const SizedBox(height: 8),
        GlassCard(
          tokens: tokens,
          showShadow: false,
          padding: const EdgeInsets.symmetric(horizontal: 14, vertical: 14),
          onTap: () => ctrl.setOnboardingStep(OnboardingStep.pickCurrency),
          child: Row(
            children: [
              Expanded(
                child: Text(
                  'Replay setup guide',
                  style: Theme.of(context).textTheme.titleMedium,
                ),
              ),
              UiIcon('chevron_right', size: 18, color: tokens.mutedInk),
            ],
          ),
        ),
        if (samplesPresent) ...[
          const SizedBox(height: 18),
          _SectionTitle(tokens: tokens, title: 'Sample bills'),
          const SizedBox(height: 8),
          GlassCard(
            tokens: tokens,
            showShadow: false,
            padding: const EdgeInsets.symmetric(horizontal: 14, vertical: 14),
            onTap: ctrl.clearSamples,
            child: Row(
              children: [
                UiIcon('trash', size: 18, color: tokens.primaryInk),
                const SizedBox(width: 10),
                Expanded(
                  child: Text(
                    'Clear sample bills',
                    style: Theme.of(context).textTheme.titleMedium,
                  ),
                ),
              ],
            ),
          ),
        ],
        const SizedBox(height: 18),
        GlassCard(
          tokens: tokens,
          showShadow: false,
          padding: const EdgeInsets.symmetric(horizontal: 8),
          child: ExpansionTile(
            key: const PageStorageKey<String>('settings_advanced_tile'),
            title: Text(
              'Advanced',
              style: Theme.of(context).textTheme.titleMedium,
            ),
            collapsedIconColor: tokens.mutedInk,
            iconColor: tokens.primaryInk,
            children: [
              SwitchListTile(
                title: Text(
                  'Strict Offline Mode',
                  style: Theme.of(context).textTheme.bodyLarge,
                ),
                subtitle: Text(
                  'Never connect to the internet.',
                  style: Theme.of(context).textTheme.bodySmall,
                ),
                value: s.strictOffline,
                onChanged: (v) => ctrl.updateSettings({'strictOffline': v}),
              ),
              if (kSelfUpdateEnabled)
                SwitchListTile(
                  title: Text(
                    'Check for updates automatically',
                    style: Theme.of(context).textTheme.bodyLarge,
                  ),
                  value: s.autoCheckUpdates,
                  onChanged: (v) =>
                      ctrl.updateSettings({'autoCheckUpdates': v}),
                ),
              ListTile(
                title: Text(
                  'Refresh plans and exchange rates',
                  style: Theme.of(context).textTheme.bodyLarge,
                ),
                trailing: _busyRefresh
                    ? const SizedBox(
                        width: 20,
                        height: 20,
                        child: CircularProgressIndicator(strokeWidth: 2),
                      )
                    : UiIcon('download', size: 18, color: tokens.primaryInk),
                onTap: _busyRefresh ? null : _refreshRatesAndCatalog,
              ),
              ListTile(
                title: Text(
                  'Renewpane v$coreVersion (AGPLv3)',
                  style: Theme.of(context).textTheme.bodySmall,
                ),
              ),
            ],
          ),
        ),
        const SizedBox(height: 12),
        // Quiet optional Support Renewpane row (Blueprint §1.3)
        GlassCard(
          tokens: tokens,
          showShadow: false,
          padding: const EdgeInsets.symmetric(horizontal: 14, vertical: 14),
          onTap: () {
            final url = s.supportUrl;
            if (url != null && url.isNotEmpty) {
              if (s.strictOffline) {
                ScaffoldMessenger.of(context).showSnackBar(
                  const SnackBar(
                    content: Text(
                        'Turn off Strict Offline Mode to open the support link.'),
                  ),
                );
                return;
              }
              ctrl.nativeBridge.openUrl(url);
            }
          },
          child: Row(
            children: [
              GlassIconWell(
                tokens: tokens,
                size: 38,
                child: UiIcon('heart', size: 18, color: tokens.primaryInk),
              ),
              const SizedBox(width: 12),
              Expanded(
                child: Column(
                  crossAxisAlignment: CrossAxisAlignment.start,
                  children: [
                    Text(
                      'Support Renewpane',
                      style: Theme.of(context).textTheme.titleMedium,
                    ),
                    Text(
                      (s.supportUrl != null && s.supportUrl!.isNotEmpty)
                          ? 'Free, open-source software. Voluntary tips help keep it going.'
                          : 'Free, open-source software. Tip link coming soon.',
                      style: Theme.of(context).textTheme.bodySmall,
                    ),
                  ],
                ),
              ),
              if (s.supportUrl != null && s.supportUrl!.isNotEmpty)
                UiIcon('chevron_right', size: 18, color: tokens.mutedInk),
            ],
          ),
        ),
        const SizedBox(height: 12),
        GlassCard(
          tokens: tokens,
          showShadow: false,
          padding: const EdgeInsets.symmetric(horizontal: 8),
          child: ExpansionTile(
            key: const PageStorageKey<String>('settings_tech_folks_tile'),
            title: Text(
              'For Tech Folks',
              style: Theme.of(context).textTheme.titleMedium,
            ),
            collapsedIconColor: tokens.mutedInk,
            iconColor: tokens.primaryInk,
            children: [
              _TechRow(
                label: 'Core version',
                value: coreVersion,
              ),
              _TechRow(
                label: 'Distribution',
                value: kDistributionLabel,
              ),
              _TechRow(
                label: 'FFI ABI',
                value: '${ctrl.initResult?.abi ?? 1}',
              ),
              _TechRow(
                label: 'Schema version',
                value: '${ctrl.initResult?.schemaVersion ?? 5}',
              ),
              _TechRow(
                label: 'Exchange rates',
                value: ctrl.fxStatus == null
                    ? 'Bundled'
                    : '${ctrl.fxStatus!.source} (${ctrl.fxStatus!.asOfDate})',
              ),
              SwitchListTile(
                title: Text(
                  'Show live FPS overlay',
                  style: Theme.of(context).textTheme.bodyLarge,
                ),
                subtitle: Text(
                  'Display frame rate and frame time at top of screen.',
                  style: Theme.of(context).textTheme.bodySmall,
                ),
                value: ctrl.showFpsOverlay,
                onChanged: ctrl.setShowFpsOverlay,
              ),
            ],
          ),
        ),
      ],
    );
  }
}

class _SectionTitle extends StatelessWidget {
  const _SectionTitle({required this.tokens, required this.title});
  final RpTokens tokens;
  final String title;

  @override
  Widget build(BuildContext context) {
    return Text(
      title,
      style: Theme.of(context).textTheme.titleLarge,
    );
  }
}

class _GlassOptionPill extends StatelessWidget {
  const _GlassOptionPill({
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
    final isClearDarkSelected = selected &&
        !tokens.isLight &&
        tokens.isLiquidGlass &&
        tokens.accent == GlassAccentId.clearGlass;
    return RpPressButton(
      borderRadius: 12,
      onTap: onTap,
      child: AnimatedContainer(
        duration: const Duration(milliseconds: 140),
        curve: Curves.easeOut,
        height: 44,
        alignment: Alignment.center,
        padding: const EdgeInsets.symmetric(horizontal: 8),
        decoration: BoxDecoration(
          color: isClearDarkSelected
              ? const Color(0xFFFFFFFF).withValues(alpha: 0.18)
              : (selected ? tokens.accentFill : tokens.iconWellBg),
          gradient: isClearDarkSelected
              ? LinearGradient(
                  begin: Alignment.topLeft,
                  end: Alignment.bottomRight,
                  colors: [
                    const Color(0xFFFFFFFF).withValues(alpha: 0.24),
                    const Color(0xFFFFFFFF).withValues(alpha: 0.12),
                  ],
                )
              : null,
          borderRadius: BorderRadius.circular(12),
          border: Border.all(
            color: isClearDarkSelected
                ? const Color(0xFFFFFFFF).withValues(alpha: 0.38)
                : (selected ? tokens.accentBorder : tokens.iconWellRim),
            width: selected ? 1.35 : 1.0,
          ),
        ),
        child: Text(
          label,
          maxLines: 1,
          overflow: TextOverflow.ellipsis,
          style: TextStyle(
            fontSize: 13.5,
            fontWeight: selected ? FontWeight.w700 : FontWeight.w500,
            color: selected ? tokens.accentText : tokens.primaryInk,
          ),
        ),
      ),
    );
  }
}

/// Miniature translucent glass orb swatch for all 5 Glass Accents.
class _AccentGlassOrb extends StatelessWidget {
  const _AccentGlassOrb({
    required this.accent,
    required this.tokens,
    required this.selected,
    required this.onTap,
  });

  final GlassAccentId accent;
  final RpTokens tokens;
  final bool selected;
  final VoidCallback onTap;

  @override
  Widget build(BuildContext context) {
    final c = accent.color;
    return GestureDetector(
      onTap: onTap,
      child: Column(
        children: [
          Container(
            width: 44,
            height: 44,
            padding: const EdgeInsets.all(3),
            decoration: BoxDecoration(
              shape: BoxShape.circle,
              border: Border.all(
                color: selected ? tokens.accentBorder : Colors.transparent,
                width: 2,
              ),
            ),
            child: DecoratedBox(
              decoration: BoxDecoration(
                shape: BoxShape.circle,
                gradient: LinearGradient(
                  begin: Alignment.topLeft,
                  end: Alignment.bottomRight,
                  colors: c != null
                      ? [
                          c.withValues(alpha: tokens.isLight ? 0.65 : 0.78),
                          c.withValues(alpha: tokens.isLight ? 0.22 : 0.28),
                        ]
                      : [
                          (tokens.isLight
                                  ? Colors.white
                                  : const Color(0xFFF3F1EC))
                              .withValues(alpha: 0.72),
                          (tokens.isLight
                                  ? const Color(0xFFE5DFD4)
                                  : const Color(0xFF2E2C29))
                              .withValues(alpha: 0.36),
                        ],
                ),
                border: Border.all(
                  color: c?.withValues(alpha: 0.85) ??
                      tokens.specularRimTopLeft,
                  width: 1.25,
                ),
                boxShadow: [
                  BoxShadow(
                    color: (c ?? Colors.black).withValues(
                      alpha: tokens.isLight ? 0.14 : 0.26,
                    ),
                    blurRadius: 8,
                    offset: const Offset(0, 3),
                  ),
                ],
              ),
            ),
          ),
          const SizedBox(height: 4),
          Text(
            accent.shortLabel,
            maxLines: 1,
            overflow: TextOverflow.ellipsis,
            textAlign: TextAlign.center,
            style: Theme.of(context).textTheme.bodySmall?.copyWith(
                  fontSize: 12,
                  color: selected ? tokens.primaryInk : tokens.mutedInk,
                  fontWeight: selected ? FontWeight.w600 : FontWeight.w400,
                ),
          ),
        ],
      ),
    );
  }
}

class _TechRow extends StatelessWidget {
  const _TechRow({required this.label, required this.value});
  final String label;
  final String value;

  @override
  Widget build(BuildContext context) {
    return ListTile(
      dense: true,
      title: Text(label, style: Theme.of(context).textTheme.bodySmall),
      trailing: ConstrainedBox(
        constraints: const BoxConstraints(maxWidth: 180),
        child: Text(
          value,
          style: Theme.of(context).textTheme.bodyMedium,
          maxLines: 1,
          overflow: TextOverflow.ellipsis,
          textAlign: TextAlign.end,
        ),
      ),
    );
  }
}
