import '../config/distribution.dart';
import '../ffi/dto.dart';
import '../ffi/engine.dart';
import '../net/net_gate.dart';

class UpdateChecker {
  UpdateChecker({required this.engine, required this.netGate});

  final EngineApi engine;
  final NetGate netGate;

  static final Uri latestReleaseUri =
      Uri.parse('https://github.com/Adyr27/renewpane/releases/latest');

  Future<UpdateCheckResult?> check({required bool strictOffline}) async {
    if (!kSelfUpdateEnabled) return null;
    final res = await netGate.head(latestReleaseUri, strictOffline: strictOffline);
    if (!res.ok) return null;
    final location = res.locationHeader;
    if (location == null || location.isEmpty) return null;
    try {
      final parsed = await engine.parseUpdateLocation(location);
      return parsed.isUpdateAvailable ? parsed : null;
    } catch (_) {
      return null;
    }
  }
}
