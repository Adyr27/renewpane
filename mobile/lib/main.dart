import 'package:flutter/material.dart';
import 'app.dart';
import 'core/ffi/engine.dart';
import 'core/native/native_bridge.dart';
import 'state/app_controller.dart';

Future<void> main() async {
  WidgetsFlutterBinding.ensureInitialized();
  final engine = FfiEngine();
  final nativeBridge = kScreenshotSuite
      ? const NoopNativeBridge()
      : MethodChannelNativeBridge();
  final controller = AppController(
    engine: engine,
    nativeBridge: nativeBridge,
  );
  await controller.boot();
  runApp(RenewpaneApp(controller: controller));
}
