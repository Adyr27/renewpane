import '../ffi/engine.dart';
import '../format/plain_time.dart';
import '../native/native_bridge.dart';

class AlarmSync {
  AlarmSync({required this.engine, required this.nativeBridge});

  final EngineApi engine;
  final NativeBridgeApi nativeBridge;

  Future<void> resync({bool alertsEnabled = true}) async {
    if (kScreenshotSuite) return;
    final pending = await nativeBridge.drainPendingActions();
    for (final item in pending) {
      if (item.subscriptionId.isEmpty || item.targetDate.isEmpty) continue;
      try {
        await engine.ackAlert(
          action: item.action,
          subscriptionId: item.subscriptionId,
          alertType: item.alertType,
          targetDate: item.targetDate,
        );
      } catch (_) {
        // Ignore stale ack if subscription was removed.
      }
    }

    if (!alertsEnabled) {
      await nativeBridge.cancelAllAlarms();
      return;
    }

    final planJson = await engine.planAlertsRaw(
      nowLocal: formatLocalDateTimeIso(),
      horizonDays: 120,
      maxAlarms: 64,
    );
    await nativeBridge.scheduleAlarms(planJson);
  }
}
