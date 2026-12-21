import 'dart:async';
import 'package:flutter/material.dart';
import 'package:flutter/services.dart';
import 'package:flutter_svg/flutter_svg.dart';
import '../core/ffi/dto.dart';
import '../icons/ui_icons.dart';
import '../state/app_scope.dart';
import '../theme/glass.dart';
import '../theme/rp_palette.dart';
import '../theme/rp_tokens.dart';

const String kSecretMnemonic = 'e2e_recovery_mnemonic';
const String kSecretWebdavPassword = 'webdav_password';
const String kSecretVaultSafUri = 'vault_saf_uri';

Future<void> showSyncSheet(BuildContext context) {
  return showModalBottomSheet<void>(
    context: context,
    isScrollControlled: true,
    backgroundColor: Colors.transparent,
    builder: (ctx) => const _SyncSheetBody(),
  );
}

class _SyncSheetBody extends StatefulWidget {
  const _SyncSheetBody();

  @override
  State<_SyncSheetBody> createState() => _SyncSheetBodyState();
}

class _SyncSheetBodyState extends State<_SyncSheetBody> {
  String? _savedMnemonic;
  String? _savedSafUri;
  bool _loadingSecrets = true;
  bool _busy = false;
  String? _statusMsg;
  bool _statusIsError = false;

  // Recovery key setup state
  List<String>? _pendingWords;
  List<int>? _verifyIndices;
  final List<TextEditingController> _verifyCtrls = [
    TextEditingController(),
    TextEditingController(),
    TextEditingController(),
  ];
  final _restoreKeyCtrl = TextEditingController();
  bool _showRestoreInput = false;
  bool _revealSavedWords = false;

  // Wi-Fi QR host state
  WifiHostInfo? _wifiHost;
  WifiHostStatus? _wifiStatus;
  Timer? _pollTimer;
  final _pasteUriCtrl = TextEditingController();

  // WebDAV state
  final _webdavUrlCtrl = TextEditingController();
  final _webdavUserCtrl = TextEditingController();
  final _webdavPassCtrl = TextEditingController();
  bool _showWebdavForm = false;

  @override
  void initState() {
    super.initState();
    WidgetsBinding.instance.addPostFrameCallback((_) => _loadSecrets());
  }

  @override
  void dispose() {
    _pollTimer?.cancel();
    final hostId = _wifiHost?.sessionId;
    if (hostId != null && mounted) {
      unawaited(AppScope.of(context).engine.wifiStopHost(hostId));
    }
    for (final c in _verifyCtrls) {
      c.dispose();
    }
    _restoreKeyCtrl.dispose();
    _pasteUriCtrl.dispose();
    _webdavUrlCtrl.dispose();
    _webdavUserCtrl.dispose();
    _webdavPassCtrl.dispose();
    super.dispose();
  }

  Future<void> _loadSecrets() async {
    final ctrl = AppScope.of(context);
    final m = await ctrl.nativeBridge.readSecret(kSecretMnemonic);
    final saf = await ctrl.nativeBridge.readSecret(kSecretVaultSafUri);
    final pass = await ctrl.nativeBridge.readSecret(kSecretWebdavPassword);
    if (!mounted) return;
    setState(() {
      _savedMnemonic = (m != null && m.isNotEmpty) ? m : null;
      _savedSafUri = (saf != null && saf.isNotEmpty) ? saf : null;
      _webdavUrlCtrl.text = ctrl.settings.webdavUrl ?? '';
      _webdavUserCtrl.text = ctrl.settings.webdavUsername ?? '';
      _webdavPassCtrl.text = pass ?? '';
      _loadingSecrets = false;
    });
  }

  void _setStatus(String msg, {bool isError = false}) {
    if (!mounted) return;
    setState(() {
      _statusMsg = msg;
      _statusIsError = isError;
    });
  }

  Future<void> _startNewKey() async {
    final ctrl = AppScope.of(context);
    setState(() {
      _busy = true;
      _showRestoreInput = false;
      _statusMsg = null;
    });
    try {
      final gen = await ctrl.engine.generateRecoveryKey();
      if (!mounted) return;
      for (final c in _verifyCtrls) {
        c.clear();
      }
      setState(() {
        _pendingWords = gen.words;
        _verifyIndices = gen.verifyIndices;
      });
    } on RenewpaneException catch (e) {
      _setStatus(e.message, isError: true);
    } finally {
      if (mounted) setState(() => _busy = false);
    }
  }

  Future<void> _confirmNewKey() async {
    final words = _pendingWords;
    final indices = _verifyIndices;
    if (words == null || indices == null || indices.length != 3) return;
    final ctrl = AppScope.of(context);
    final mnemonic = words.join(' ');
    final checks = [
      for (int i = 0; i < 3; i++)
        {'index': indices[i], 'word': _verifyCtrls[i].text.trim()},
    ];
    setState(() {
      _busy = true;
      _statusMsg = null;
    });
    try {
      final ok = await ctrl.engine.verifyRecoveryWords(mnemonic, checks);
      if (!ok) {
        _setStatus('One or more words did not match. Please try again.',
            isError: true);
        return;
      }
      await ctrl.nativeBridge.storeSecret(kSecretMnemonic, mnemonic);
      await ctrl.refreshAll();
      if (!mounted) return;
      setState(() {
        _savedMnemonic = mnemonic;
        _pendingWords = null;
        _verifyIndices = null;
      });
      _setStatus('Recovery key checked and saved safely on this phone.');
    } on RenewpaneException catch (e) {
      _setStatus(e.message, isError: true);
    } finally {
      if (mounted) setState(() => _busy = false);
    }
  }

  Future<void> _saveRestoredKey() async {
    final ctrl = AppScope.of(context);
    final raw = _restoreKeyCtrl.text.trim();
    setState(() {
      _busy = true;
      _statusMsg = null;
    });
    try {
      final res = await ctrl.engine.validateRecoveryKey(raw);
      if (!res.valid || res.normalized == null) {
        _setStatus('Please check your 24 words. Some words are invalid.',
            isError: true);
        return;
      }
      await ctrl.nativeBridge.storeSecret(kSecretMnemonic, res.normalized!);
      if (!mounted) return;
      setState(() {
        _savedMnemonic = res.normalized;
        _showRestoreInput = false;
        _restoreKeyCtrl.clear();
      });
      _setStatus('Your 24-word key is saved and ready.');
    } on RenewpaneException catch (e) {
      _setStatus(e.message, isError: true);
    } finally {
      if (mounted) setState(() => _busy = false);
    }
  }

  Future<void> _exportEncrypted() async {
    final m = _savedMnemonic;
    if (m == null) {
      _setStatus('Set up your 24-word key first.', isError: true);
      return;
    }
    final ctrl = AppScope.of(context);
    setState(() {
      _busy = true;
      _statusMsg = null;
    });
    try {
      final res = await ctrl.engine.exportEncryptedVault(
        mnemonic: m,
        exportedAt: DateTime.now().toUtc().toIso8601String(),
        today: ctrl.today,
      );
      final saved = await ctrl.nativeBridge
          .saveBinaryDocument(res.fileName, res.bytesBase64);
      if (saved) {
        _setStatus('Locked backup saved (${res.count} bills).');
      }
    } on RenewpaneException catch (e) {
      _setStatus(e.message, isError: true);
    } finally {
      if (mounted) setState(() => _busy = false);
    }
  }

  Future<void> _importAnyBackup() async {
    final ctrl = AppScope.of(context);
    setState(() {
      _busy = true;
      _statusMsg = null;
    });
    try {
      final b64 = await ctrl.nativeBridge.openVaultDocumentBase64();
      if (b64 == null) return;
      final res = await ctrl.engine.importAutoVault(
        bytesBase64: b64,
        mnemonic: _savedMnemonic,
      );
      await ctrl.refreshAll();
      await ctrl.alarmSync.resync(alertsEnabled: ctrl.settings.alertsEnabled);
      _setStatus(
        'Loaded backup: ${res.added} added, ${res.updated} updated, ${res.deleted} removed.',
      );
    } on RenewpaneException catch (e) {
      _setStatus(e.message, isError: true);
    } finally {
      if (mounted) setState(() => _busy = false);
    }
  }

  Future<void> _startWifiHost() async {
    final ctrl = AppScope.of(context);
    setState(() {
      _busy = true;
      _statusMsg = null;
    });
    try {
      final info = await ctrl.engine.wifiStartHost(timeoutSecs: 120);
      if (!mounted) return;
      setState(() {
        _wifiHost = info;
        _wifiStatus = const WifiHostStatus(
          state: 'waiting',
          added: 0,
          updated: 0,
          deleted: 0,
        );
      });
      _pollTimer?.cancel();
      _pollTimer = Timer.periodic(const Duration(seconds: 1), (_) async {
        final sid = _wifiHost?.sessionId;
        if (sid == null || !mounted) return;
        final st = await ctrl.engine.wifiPollHost(sid);
        if (!mounted) return;
        setState(() => _wifiStatus = st);
        if (st.state == 'completed') {
          _pollTimer?.cancel();
          await ctrl.refreshAll();
          _setStatus(
              'Wi-Fi sync done: ${st.added} added, ${st.updated} updated.');
          setState(() => _wifiHost = null);
        } else if (st.state == 'expired' || st.state == 'failed') {
          _pollTimer?.cancel();
          _setStatus(
            st.error ?? 'Wi-Fi sync timed out. Try again when ready.',
            isError: st.state == 'failed',
          );
          setState(() => _wifiHost = null);
        }
      });
    } on RenewpaneException catch (e) {
      _setStatus(e.message, isError: true);
    } finally {
      if (mounted) setState(() => _busy = false);
    }
  }

  Future<void> _stopWifiHost() async {
    _pollTimer?.cancel();
    final sid = _wifiHost?.sessionId;
    if (sid != null) {
      await AppScope.of(context).engine.wifiStopHost(sid);
    }
    if (mounted) {
      setState(() {
        _wifiHost = null;
        _wifiStatus = null;
      });
    }
  }

  Future<void> _joinWifi(String uri) async {
    final trimmed = uri.trim();
    if (trimmed.isEmpty) {
      _setStatus('Paste a sync code or scan the QR first.', isError: true);
      return;
    }
    final ctrl = AppScope.of(context);
    setState(() {
      _busy = true;
      _statusMsg = null;
    });
    try {
      final res = await ctrl.engine.wifiJoin(trimmed);
      await ctrl.refreshAll();
      await ctrl.alarmSync.resync(alertsEnabled: ctrl.settings.alertsEnabled);
      _pasteUriCtrl.clear();
      _setStatus(
          'Synced! ${res.added} added, ${res.updated} updated (${res.total} total).');
    } on RenewpaneException catch (e) {
      _setStatus(e.message, isError: true);
    } finally {
      if (mounted) setState(() => _busy = false);
    }
  }

  Future<void> _scanQrAndJoin() async {
    final ctrl = AppScope.of(context);
    final scanned = await ctrl.nativeBridge.scanSyncQr();
    if (scanned != null && scanned.isNotEmpty) {
      await _joinWifi(scanned);
    }
  }

  Future<void> _pickAndSyncFolder({bool createNew = false}) async {
    final m = _savedMnemonic;
    if (m == null) {
      _setStatus('Set up your 24-word key first.', isError: true);
      return;
    }
    final ctrl = AppScope.of(context);
    setState(() {
      _busy = true;
      _statusMsg = null;
    });
    try {
      final uri = await ctrl.nativeBridge.pickVaultSafFile(createNew: createNew);
      if (uri == null || uri.isEmpty) return;
      await ctrl.nativeBridge.storeSecret(kSecretVaultSafUri, uri);
      setState(() => _savedSafUri = uri);
      await _syncSavedFolder(uri, m);
    } finally {
      if (mounted) setState(() => _busy = false);
    }
  }

  Future<void> _syncSavedFolder(String uri, String mnemonic) async {
    final ctrl = AppScope.of(context);
    try {
      final remote = await ctrl.nativeBridge.readVaultSafBase64(uri);
      final merged = await ctrl.engine.folderMergeBytes(
        remoteBytesBase64: (remote != null && remote.isNotEmpty) ? remote : null,
        mnemonic: mnemonic,
      );
      if (merged.changed) {
        await ctrl.nativeBridge
            .writeVaultSafBase64(uri, merged.mergedBytesBase64);
      }
      await ctrl.refreshAll();
      _setStatus(
        'Folder sync done: ${merged.added} added, ${merged.updated} updated.',
      );
    } on RenewpaneException catch (e) {
      _setStatus(e.message, isError: true);
    }
  }

  Future<void> _syncWebdav() async {
    final m = _savedMnemonic;
    if (m == null) {
      _setStatus('Set up your 24-word key first.', isError: true);
      return;
    }
    final ctrl = AppScope.of(context);
    final url = _webdavUrlCtrl.text.trim();
    final user = _webdavUserCtrl.text.trim();
    final pass = _webdavPassCtrl.text;
    setState(() {
      _busy = true;
      _statusMsg = null;
    });
    try {
      final chk = await ctrl.engine.webdavValidateUrl(url);
      if (!chk.allowed || chk.normalizedUrl == null) {
        _setStatus(chk.reason ?? 'That WebDAV address is not allowed.',
            isError: true);
        return;
      }
      await ctrl.updateSettings({
        'webdavUrl': chk.normalizedUrl,
        'webdavUsername': user.isEmpty ? null : user,
      });
      if (pass.isNotEmpty) {
        await ctrl.nativeBridge.storeSecret(kSecretWebdavPassword, pass);
      }
      final res = await ctrl.engine.webdavSyncNow(
        url: chk.normalizedUrl!,
        username: user,
        password: pass,
        mnemonic: m,
      );
      await ctrl.refreshAll();
      _setStatus(
        'WebDAV sync done: ${res.added} added, ${res.updated} updated.',
      );
    } on RenewpaneException catch (e) {
      _setStatus(e.message, isError: true);
    } finally {
      if (mounted) setState(() => _busy = false);
    }
  }

  @override
  Widget build(BuildContext context) {
    final ctrl = AppScope.of(context);
    final tokens = ctrl.tokens;
    final hasKey = _savedMnemonic != null;

    return Padding(
      padding: EdgeInsets.only(bottom: MediaQuery.of(context).viewInsets.bottom),
      child: SizedBox(
        height: MediaQuery.of(context).size.height * 0.88,
        child: FrostedSurface(
          tokens: tokens,
          borderRadius: RpTokens.sheetRadius,
          padding: const EdgeInsets.fromLTRB(18, 12, 18, 18),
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
              Row(
                children: [
                  UiIcon('lock', size: 22, color: tokens.primaryInk),
                  const SizedBox(width: 10),
                  Expanded(
                    child: Text(
                      'Sync & Lock',
                      style: Theme.of(context).textTheme.titleLarge,
                    ),
                  ),
                  IconButton(
                    onPressed: () {
                      _pollTimer?.cancel();
                      Navigator.of(context).pop();
                    },
                    icon: UiIcon('close', color: tokens.primaryInk),
                    tooltip: 'Close',
                  ),
                ],
              ),
              const SizedBox(height: 6),
              if (_statusMsg != null) ...[
                GlassCard(
                  tokens: tokens,
                  showShadow: false,
                  borderColor: _statusIsError
                      ? RpPalette.crimson600
                      : tokens.accentBorder,
                  backgroundColor: _statusIsError
                      ? RpPalette.crimson600.withValues(alpha: 0.14)
                      : tokens.accentFill,
                  padding: const EdgeInsets.all(12),
                  child: Text(
                    _statusMsg!,
                    style: Theme.of(context).textTheme.bodySmall?.copyWith(
                          color: _statusIsError
                              ? (tokens.isLight
                                  ? RpPalette.crimson600
                                  : RpPalette.paper50)
                              : tokens.accentText,
                          fontWeight: FontWeight.w500,
                        ),
                  ),
                ),
                const SizedBox(height: 10),
              ],
              Expanded(
                child: _loadingSecrets
                    ? const Center(child: CircularProgressIndicator())
                    : RepaintBoundary(
                        child: SingleChildScrollView(
                          child: Column(
                            crossAxisAlignment: CrossAxisAlignment.stretch,
                            children: [
                              _buildKeySection(context, tokens, hasKey),
                              const SizedBox(height: 14),
                              _buildEncryptedFileSection(context, tokens, hasKey),
                              const SizedBox(height: 14),
                              _buildWifiSection(context, tokens),
                              const SizedBox(height: 14),
                              _buildFolderSection(context, tokens, hasKey),
                              const SizedBox(height: 14),
                              _buildWebdavSection(context, tokens, hasKey),
                              const SizedBox(height: 12),
                            ],
                          ),
                        ),
                      ),
              ),
            ],
          ),
        ),
      ),
    );
  }

  Widget _buildKeySection(
    BuildContext context,
    RpTokens tokens,
    bool hasKey,
  ) {
    final pending = _pendingWords;
    final indices = _verifyIndices;

    return GlassCard(
      tokens: tokens,
      showShadow: false,
      padding: const EdgeInsets.all(14),
      child: Column(
        crossAxisAlignment: CrossAxisAlignment.stretch,
        children: [
          Row(
            children: [
              UiIcon('key', size: 20, color: tokens.primaryInk),
              const SizedBox(width: 8),
              Expanded(
                child: Text(
                  '24-word recovery key',
                  style: Theme.of(context).textTheme.titleMedium,
                ),
              ),
              if (hasKey)
                Container(
                  padding:
                      const EdgeInsets.symmetric(horizontal: 8, vertical: 3),
                  decoration: BoxDecoration(
                    color: tokens.accentFill,
                    borderRadius: BorderRadius.circular(8),
                    border: Border.all(color: tokens.accentBorder),
                  ),
                  child: Text(
                    'Saved',
                    style: TextStyle(
                      fontSize: 12,
                      fontWeight: FontWeight.w600,
                      color: tokens.accentText,
                    ),
                  ),
                ),
            ],
          ),
          const SizedBox(height: 6),
          Text(
            'Your bills are locked with these 24 words on your phone before they ever leave. If you lose them, nobody can unlock your backups.',
            style: Theme.of(context).textTheme.bodySmall,
          ),
          if (pending != null && indices != null) ...[
            const SizedBox(height: 12),
            Container(
              padding: const EdgeInsets.all(10),
              decoration: BoxDecoration(
                color: tokens.iconWellBg,
                borderRadius: BorderRadius.circular(12),
                border: Border.all(color: tokens.iconWellRim),
              ),
              child: Wrap(
                spacing: 8,
                runSpacing: 6,
                children: [
                  for (int i = 0; i < pending.length; i++)
                    SizedBox(
                      width: 132,
                      child: Text(
                        '${i + 1}. ${pending[i]}',
                        style: Theme.of(context).textTheme.bodySmall?.copyWith(
                              color: tokens.primaryInk,
                              fontWeight: FontWeight.w600,
                            ),
                      ),
                    ),
                ],
              ),
            ),
            const SizedBox(height: 8),
            Align(
              alignment: Alignment.centerRight,
              child: TextButton.icon(
                onPressed: () {
                  Clipboard.setData(ClipboardData(text: pending.join(' ')));
                  _setStatus('24 words copied. Save them somewhere safe.');
                },
                icon: UiIcon('copy', size: 16, color: tokens.primaryInk),
                label: Text('Copy all 24 words',
                    style: TextStyle(color: tokens.primaryInk)),
              ),
            ),
            const SizedBox(height: 8),
            Text(
              'Quick check: type words #${indices[0]}, #${indices[1]}, and #${indices[2]}',
              style: Theme.of(context).textTheme.bodySmall?.copyWith(
                    color: tokens.primaryInk,
                    fontWeight: FontWeight.w600,
                  ),
            ),
            const SizedBox(height: 8),
            Row(
              children: [
                for (int i = 0; i < 3; i++) ...[
                  if (i > 0) const SizedBox(width: 8),
                  Expanded(
                    child: TextField(
                      controller: _verifyCtrls[i],
                      style: TextStyle(color: tokens.primaryInk, fontSize: 14),
                      decoration: _deco(tokens, '#${indices[i]}'),
                    ),
                  ),
                ],
              ],
            ),
            const SizedBox(height: 12),
            GlassPrimaryButton(
              tokens: tokens,
              onPressed: _busy ? null : _confirmNewKey,
              child: const Text('Confirm and save key'),
            ),
          ] else if (_showRestoreInput) ...[
            const SizedBox(height: 10),
            TextField(
              controller: _restoreKeyCtrl,
              maxLines: 3,
              style: TextStyle(color: tokens.primaryInk, fontSize: 14),
              decoration: _deco(tokens, 'Paste your 24 words'),
            ),
            const SizedBox(height: 10),
            Row(
              children: [
                Expanded(
                  child: OutlinedButton(
                    onPressed: () => setState(() => _showRestoreInput = false),
                    style: OutlinedButton.styleFrom(
                      foregroundColor: tokens.primaryInk,
                      side: BorderSide(color: tokens.hairline),
                    ),
                    child: const Text('Cancel'),
                  ),
                ),
                const SizedBox(width: 8),
                Expanded(
                  child: GlassPrimaryButton(
                    tokens: tokens,
                    height: 44,
                    onPressed: _busy ? null : _saveRestoredKey,
                    child: const Text('Save key'),
                  ),
                ),
              ],
            ),
          ] else if (hasKey) ...[
            const SizedBox(height: 10),
            if (_revealSavedWords) ...[
              Container(
                padding: const EdgeInsets.all(10),
                decoration: BoxDecoration(
                  color: tokens.iconWellBg,
                  borderRadius: BorderRadius.circular(12),
                  border: Border.all(color: tokens.iconWellRim),
                ),
                child: Text(
                  _savedMnemonic!,
                  style: Theme.of(context).textTheme.bodySmall?.copyWith(
                        color: tokens.primaryInk,
                      ),
                ),
              ),
              const SizedBox(height: 8),
            ],
            Row(
              children: [
                Expanded(
                  child: OutlinedButton(
                    onPressed: () =>
                        setState(() => _revealSavedWords = !_revealSavedWords),
                    style: OutlinedButton.styleFrom(
                      foregroundColor: tokens.primaryInk,
                      side: BorderSide(color: tokens.hairline),
                    ),
                    child: Text(_revealSavedWords ? 'Hide words' : 'Show words'),
                  ),
                ),
                const SizedBox(width: 8),
                Expanded(
                  child: OutlinedButton(
                    onPressed: () {
                      Clipboard.setData(ClipboardData(text: _savedMnemonic!));
                      _setStatus('24 words copied.');
                    },
                    style: OutlinedButton.styleFrom(
                      foregroundColor: tokens.primaryInk,
                      side: BorderSide(color: tokens.hairline),
                    ),
                    child: const Text('Copy key'),
                  ),
                ),
              ],
            ),
          ] else ...[
            const SizedBox(height: 12),
            GlassPrimaryButton(
              tokens: tokens,
              onPressed: _busy ? null : _startNewKey,
              child: const Text('Create 24-word recovery key'),
            ),
            const SizedBox(height: 8),
            TextButton(
              onPressed: _busy
                  ? null
                  : () => setState(() => _showRestoreInput = true),
              child: Text(
                'I already have a 24-word key',
                style: TextStyle(color: tokens.primaryInk),
              ),
            ),
          ],
        ],
      ),
    );
  }

  Widget _buildEncryptedFileSection(
    BuildContext context,
    RpTokens tokens,
    bool hasKey,
  ) {
    return GlassCard(
      tokens: tokens,
      showShadow: false,
      padding: const EdgeInsets.all(14),
      child: Column(
        crossAxisAlignment: CrossAxisAlignment.stretch,
        children: [
          Text(
            'Locked backup file',
            style: Theme.of(context).textTheme.titleMedium,
          ),
          const SizedBox(height: 4),
          Text(
            'Save a locked .renewpane file or load any old or new backup.',
            style: Theme.of(context).textTheme.bodySmall,
          ),
          const SizedBox(height: 10),
          Row(
            children: [
              Expanded(
                child: Opacity(
                  opacity: (_busy || !hasKey) ? 0.38 : 1.0,
                  child: OutlinedButton.icon(
                    onPressed: (_busy || !hasKey) ? null : _exportEncrypted,
                    style: OutlinedButton.styleFrom(
                      foregroundColor: tokens.primaryInk,
                      disabledForegroundColor: tokens.primaryInk,
                      side: BorderSide(color: tokens.hairline),
                      minimumSize: const Size(0, 46),
                    ),
                    icon: UiIcon('upload', size: 16, color: tokens.primaryInk),
                    label: const Text('Export'),
                  ),
                ),
              ),
              const SizedBox(width: 8),
              Expanded(
                child: OutlinedButton.icon(
                  onPressed: _busy ? null : _importAnyBackup,
                  style: OutlinedButton.styleFrom(
                    foregroundColor: tokens.primaryInk,
                    side: BorderSide(color: tokens.hairline),
                    minimumSize: const Size(0, 46),
                  ),
                  icon: UiIcon('download', size: 16, color: tokens.primaryInk),
                  label: const Text('Import'),
                ),
              ),
            ],
          ),
        ],
      ),
    );
  }

  Widget _buildWifiSection(BuildContext context, RpTokens tokens) {
    final host = _wifiHost;
    return GlassCard(
      tokens: tokens,
      showShadow: false,
      padding: const EdgeInsets.all(14),
      child: Column(
        crossAxisAlignment: CrossAxisAlignment.stretch,
        children: [
          Row(
            children: [
              UiIcon('wifi', size: 20, color: tokens.primaryInk),
              const SizedBox(width: 8),
              Expanded(
                child: Text(
                  'Home Wi-Fi sync',
                  style: Theme.of(context).textTheme.titleMedium,
                ),
              ),
            ],
          ),
          const SizedBox(height: 4),
          Text(
            'Send bills directly between your phone and computer on the same Wi-Fi. No cloud server involved.',
            style: Theme.of(context).textTheme.bodySmall,
          ),
          const SizedBox(height: 10),
          if (host != null) ...[
            Center(
              child: Container(
                width: 196,
                height: 196,
                padding: const EdgeInsets.all(10),
                decoration: BoxDecoration(
                  color: Colors.white,
                  borderRadius: BorderRadius.circular(14),
                ),
                child: SvgPicture.string(host.qrSvg),
              ),
            ),
            const SizedBox(height: 8),
            Text(
              'Waiting on ${host.hostIp}:${host.port} (${_wifiStatus?.state ?? 'waiting'})',
              textAlign: TextAlign.center,
              style: Theme.of(context).textTheme.bodySmall,
            ),
            const SizedBox(height: 8),
            OutlinedButton.icon(
              onPressed: () {
                Clipboard.setData(ClipboardData(text: host.uri));
                _setStatus('Sync code copied.');
              },
              style: OutlinedButton.styleFrom(
                foregroundColor: tokens.primaryInk,
                side: BorderSide(color: tokens.hairline),
              ),
              icon: UiIcon('copy', size: 16, color: tokens.primaryInk),
              label: const Text('Copy sync code'),
            ),
            TextButton(
              onPressed: _stopWifiHost,
              child: Text('Stop sharing',
                  style: TextStyle(color: tokens.mutedInk)),
            ),
          ] else ...[
            Row(
              children: [
                Expanded(
                  child: OutlinedButton.icon(
                    onPressed: _busy ? null : _startWifiHost,
                    style: OutlinedButton.styleFrom(
                      foregroundColor: tokens.primaryInk,
                      side: BorderSide(color: tokens.hairline),
                      minimumSize: const Size(0, 46),
                    ),
                    icon: UiIcon('qr', size: 16, color: tokens.primaryInk),
                    label: const Text('Show QR'),
                  ),
                ),
                const SizedBox(width: 8),
                Expanded(
                  child: OutlinedButton.icon(
                    onPressed: _busy ? null : _scanQrAndJoin,
                    style: OutlinedButton.styleFrom(
                      foregroundColor: tokens.primaryInk,
                      side: BorderSide(color: tokens.hairline),
                      minimumSize: const Size(0, 46),
                    ),
                    icon: UiIcon('camera', size: 16, color: tokens.primaryInk),
                    label: const Text('Scan QR'),
                  ),
                ),
              ],
            ),
            const SizedBox(height: 8),
            Row(
              children: [
                Expanded(
                  child: TextField(
                    controller: _pasteUriCtrl,
                    style: TextStyle(color: tokens.primaryInk, fontSize: 13),
                    decoration: _deco(tokens, 'Paste sync code'),
                  ),
                ),
                const SizedBox(width: 8),
                SizedBox(
                  height: 48,
                  child: OutlinedButton(
                    onPressed:
                        _busy ? null : () => _joinWifi(_pasteUriCtrl.text),
                    style: OutlinedButton.styleFrom(
                      foregroundColor: tokens.primaryInk,
                      side: BorderSide(color: tokens.hairline),
                    ),
                    child: const Text('Sync'),
                  ),
                ),
              ],
            ),
          ],
        ],
      ),
    );
  }

  Widget _buildFolderSection(
    BuildContext context,
    RpTokens tokens,
    bool hasKey,
  ) {
    return GlassCard(
      tokens: tokens,
      showShadow: false,
      padding: const EdgeInsets.all(14),
      child: Column(
        crossAxisAlignment: CrossAxisAlignment.stretch,
        children: [
          Row(
            children: [
              UiIcon('folder', size: 20, color: tokens.primaryInk),
              const SizedBox(width: 8),
              Expanded(
                child: Text(
                  'Shared folder sync',
                  style: Theme.of(context).textTheme.titleMedium,
                ),
              ),
            ],
          ),
          const SizedBox(height: 4),
          Text(
            'Pick a locked vault file inside Google Drive, Syncthing, Nextcloud, or Dropbox.',
            style: Theme.of(context).textTheme.bodySmall,
          ),
          const SizedBox(height: 10),
          if (_savedSafUri != null) ...[
            GlassPrimaryButton(
              tokens: tokens,
              height: 46,
              onPressed: (_busy || !hasKey)
                  ? null
                  : () async {
                      setState(() => _busy = true);
                      await _syncSavedFolder(_savedSafUri!, _savedMnemonic!);
                      if (mounted) setState(() => _busy = false);
                    },
              child: const Text('Sync folder now'),
            ),
            const SizedBox(height: 6),
          ],
          Row(
            children: [
              Expanded(
                child: OutlinedButton(
                  onPressed: (_busy || !hasKey)
                      ? null
                      : () => _pickAndSyncFolder(createNew: true),
                  style: OutlinedButton.styleFrom(
                    foregroundColor: tokens.primaryInk,
                    side: BorderSide(color: tokens.hairline),
                    minimumSize: const Size(0, 44),
                  ),
                  child: const Text('New vault'),
                ),
              ),
              const SizedBox(width: 8),
              Expanded(
                child: OutlinedButton(
                  onPressed: (_busy || !hasKey)
                      ? null
                      : () => _pickAndSyncFolder(createNew: false),
                  style: OutlinedButton.styleFrom(
                    foregroundColor: tokens.primaryInk,
                    side: BorderSide(color: tokens.hairline),
                    minimumSize: const Size(0, 44),
                  ),
                  child: const Text('Pick existing'),
                ),
              ),
            ],
          ),
        ],
      ),
    );
  }

  Widget _buildWebdavSection(
    BuildContext context,
    RpTokens tokens,
    bool hasKey,
  ) {
    return GlassCard(
      tokens: tokens,
      showShadow: false,
      padding: const EdgeInsets.all(14),
      child: Column(
        crossAxisAlignment: CrossAxisAlignment.stretch,
        children: [
          InkWell(
            onTap: () => setState(() => _showWebdavForm = !_showWebdavForm),
            child: Row(
              children: [
                UiIcon('cloud', size: 20, color: tokens.primaryInk),
                const SizedBox(width: 8),
                Expanded(
                  child: Text(
                    'WebDAV sync (Nextcloud, OwnCloud)',
                    style: Theme.of(context).textTheme.titleMedium,
                  ),
                ),
                UiIcon(
                  _showWebdavForm ? 'chevron_left' : 'chevron_right',
                  size: 16,
                  color: tokens.mutedInk,
                ),
              ],
            ),
          ),
          if (_showWebdavForm) ...[
            const SizedBox(height: 10),
            TextField(
              controller: _webdavUrlCtrl,
              keyboardType: TextInputType.url,
              style: TextStyle(color: tokens.primaryInk, fontSize: 14),
              decoration: _deco(tokens, 'Server address (https://...)'),
            ),
            const SizedBox(height: 8),
            TextField(
              controller: _webdavUserCtrl,
              style: TextStyle(color: tokens.primaryInk, fontSize: 14),
              decoration: _deco(tokens, 'Username'),
            ),
            const SizedBox(height: 8),
            TextField(
              controller: _webdavPassCtrl,
              obscureText: true,
              style: TextStyle(color: tokens.primaryInk, fontSize: 14),
              decoration: _deco(tokens, 'Password (stored in Android Keystore)'),
            ),
            const SizedBox(height: 10),
            GlassPrimaryButton(
              tokens: tokens,
              height: 46,
              onPressed: (_busy || !hasKey) ? null : _syncWebdav,
              child: const Text('Sync with WebDAV'),
            ),
          ],
        ],
      ),
    );
  }

  InputDecoration _deco(RpTokens tokens, String label) {
    return InputDecoration(
      labelText: label,
      isDense: true,
      labelStyle: TextStyle(color: tokens.mutedInk, fontSize: 13),
      filled: true,
      fillColor: tokens.iconWellBg,
      border: OutlineInputBorder(
        borderRadius: BorderRadius.circular(10),
        borderSide: BorderSide(color: tokens.iconWellRim),
      ),
      enabledBorder: OutlineInputBorder(
        borderRadius: BorderRadius.circular(10),
        borderSide: BorderSide(color: tokens.iconWellRim),
      ),
    );
  }
}
