import 'package:flutter/material.dart';
import '../../core/ffi/dto.dart';
import '../../core/format/plain_time.dart';
import '../../icons/ui_icons.dart';
import '../../sheets/currency_picker_sheet.dart';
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
      isStart
          ? ctrl.settings.quietHoursStart
          : ctrl.settings.quietHoursEnd,
    );
    final picked = await showTimePicker(
      context: context,
      initialTime:
          current ?? TimeOfDay(hour: isStart ? 22 : 7, minute: 0),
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

    return ListView(
      padding: const EdgeInsets.fromLTRB(16, 8, 16, 112),
      children: [
        _SectionTitle(tokens: tokens, title: 'Look'),
        const SizedBox(height: 8),
        MatteCard(
          tokens: tokens,
          padding: const EdgeInsets.all(14),
          child: Column(
            crossAxisAlignment: CrossAxisAlignment.start,
            children: [
              GridView.count(
                shrinkWrap: true,
                physics: const NeverScrollableScrollPhysics(),
                crossAxisCount: 2,
                mainAxisSpacing: 10,
                crossAxisSpacing: 10,
                childAspectRatio: 2.2,
                children: [
                  for (final preset in GlassPresetId.values)
                    _PresetTile(
                      preset: preset,
                      accent: s.glassAccent,
                      selected: s.glassPreset == preset,
                      tokens: tokens,
                      onTap: () =>
                          ctrl.updateSettings({'glassPreset': preset.wire}),
                    ),
                ],
              ),
              const SizedBox(height: 16),
              Text('Accent', style: Theme.of(context).textTheme.titleMedium),
              const SizedBox(height: 10),
              Row(
                mainAxisAlignment: MainAxisAlignment.spaceBetween,
                children: [
                  for (final accent in GlassAccentId.values)
                    _AccentCircle(
                      accent: accent,
                      tokens: tokens,
                      selected: s.glassAccent == accent,
                      onTap: () =>
                          ctrl.updateSettings({'glassAccent': accent.wire}),
                    ),
                ],
              ),
              const SizedBox(height: 16),
              Row(
                children: [
                  Expanded(
                    child: Text(
                      'Text size',
                      style: Theme.of(context).textTheme.titleMedium,
                    ),
                  ),
                  SegmentedButton<bool>(
                    segments: const [
                      ButtonSegment(value: false, label: Text('Normal')),
                      ButtonSegment(value: true, label: Text('Large')),
                    ],
                    selected: {s.largeText},
                    onSelectionChanged: (sel) => ctrl.updateSettings({
                      'textScale': sel.first ? 'large' : 'normal',
                    }),
                  ),
                ],
              ),
            ],
          ),
        ),
        const SizedBox(height: 18),
        _SectionTitle(tokens: tokens, title: 'Money'),
        const SizedBox(height: 8),
        MatteCard(
          tokens: tokens,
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
        _SectionTitle(tokens: tokens, title: 'Reminders'),
        const SizedBox(height: 8),
        MatteCard(
          tokens: tokens,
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
        MatteCard(
          tokens: tokens,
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
        MatteCard(
          tokens: tokens,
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
          MatteCard(
            tokens: tokens,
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
        MatteCard(
          tokens: tokens,
          padding: const EdgeInsets.symmetric(horizontal: 8),
          child: ExpansionTile(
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
                  'Renewpane 1.3.0',
                  style: Theme.of(context).textTheme.bodySmall,
                ),
              ),
            ],
          ),
        ),
        const SizedBox(height: 12),
        MatteCard(
          tokens: tokens,
          padding: const EdgeInsets.symmetric(horizontal: 8),
          child: ExpansionTile(
            title: Text(
              'For Tech Folks',
              style: Theme.of(context).textTheme.titleMedium,
            ),
            collapsedIconColor: tokens.mutedInk,
            iconColor: tokens.primaryInk,
            children: [
              _TechRow(
                label: 'Core version',
                value: ctrl.initResult?.coreVersion ?? '1.3.0',
              ),
              _TechRow(
                label: 'FFI ABI',
                value: '${ctrl.initResult?.abi ?? 1}',
              ),
              _TechRow(
                label: 'Schema version',
                value: '${ctrl.initResult?.schemaVersion ?? 4}',
              ),
              _TechRow(
                label: 'Exchange rates',
                value: ctrl.fxStatus == null
                    ? 'Bundled'
                    : '${ctrl.fxStatus!.source} (${ctrl.fxStatus!.asOfDate})',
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

class _PresetTile extends StatelessWidget {
  const _PresetTile({
    required this.preset,
    required this.accent,
    required this.selected,
    required this.tokens,
    required this.onTap,
  });

  final GlassPresetId preset;
  final GlassAccentId accent;
  final bool selected;
  final RpTokens tokens;
  final VoidCallback onTap;

  @override
  Widget build(BuildContext context) {
    final preview = RpTokens.resolve(preset, accent);
    return MatteCard(
      tokens: tokens,
      backgroundColor: preview.scaffold,
      borderColor: selected ? tokens.accentBorder : preview.hairline,
      padding: const EdgeInsets.symmetric(horizontal: 10, vertical: 8),
      onTap: onTap,
      child: Row(
        children: [
          Container(
            width: 24,
            height: 24,
            decoration: BoxDecoration(
              color: preview.cardBg,
              borderRadius: BorderRadius.circular(6),
              border: Border.all(color: preview.hairline),
            ),
          ),
          const SizedBox(width: 8),
          Expanded(
            child: Text(
              preset.label,
              style: Theme.of(context).textTheme.bodySmall?.copyWith(
                    color: preview.primaryInk,
                    fontWeight: FontWeight.w600,
                  ),
              maxLines: 1,
              overflow: TextOverflow.ellipsis,
            ),
          ),
        ],
      ),
    );
  }
}

class _AccentCircle extends StatelessWidget {
  const _AccentCircle({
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
    final fill = accent.color ?? tokens.primaryInk;
    return GestureDetector(
      onTap: onTap,
      child: Column(
        children: [
          Container(
            width: 48,
            height: 48,
            padding: const EdgeInsets.all(4),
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
                color: fill,
                border: Border.all(color: tokens.hairline),
              ),
            ),
          ),
          const SizedBox(height: 4),
          Text(
            accent == GlassAccentId.liquidGlass ? 'Glass' : accent.label,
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
      trailing: Text(value, style: Theme.of(context).textTheme.bodyMedium),
    );
  }
}
