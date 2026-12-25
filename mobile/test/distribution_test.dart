import 'package:flutter_test/flutter_test.dart';
import 'package:renewpane/core/config/distribution.dart';
import 'package:renewpane/core/ffi/fake_engine.dart';
import 'package:renewpane/core/net/net_gate.dart';
import 'package:renewpane/core/update/update_checker.dart';

void main() {
  test('distribution flags match compile-time define', () {
    expect(kIsFossBuild, equals(kDistribution == 'foss' || kDistribution == 'fdroid'));
    expect(kSelfUpdateEnabled, equals(!kIsFossBuild));
    expect(kDistributionLabel, equals(kIsFossBuild ? 'FOSS' : 'GitHub'));
  });

  test('UpdateChecker respects strictOffline and distribution flag', () async {
    final engine = FakeEngine();
    final checker = UpdateChecker(engine: engine, netGate: NetGate(engine));
    final res = await checker.check(strictOffline: true);
    expect(res, isNull);
  });
}
