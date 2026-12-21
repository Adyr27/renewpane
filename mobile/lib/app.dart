import 'package:flutter/material.dart';
import 'screens/shell.dart';
import 'state/app_controller.dart';
import 'state/app_scope.dart';

class RenewpaneApp extends StatefulWidget {
  const RenewpaneApp({super.key, required this.controller});

  final AppController controller;

  @override
  State<RenewpaneApp> createState() => _RenewpaneAppState();
}

class _RenewpaneAppState extends State<RenewpaneApp>
    with WidgetsBindingObserver {
  @override
  void initState() {
    super.initState();
    WidgetsBinding.instance.addObserver(this);
    widget.controller.setSystemBrightness(
      WidgetsBinding.instance.platformDispatcher.platformBrightness,
    );
  }

  @override
  void dispose() {
    WidgetsBinding.instance.removeObserver(this);
    super.dispose();
  }

  @override
  void didChangePlatformBrightness() {
    widget.controller.setSystemBrightness(
      WidgetsBinding.instance.platformDispatcher.platformBrightness,
    );
  }

  @override
  Widget build(BuildContext context) {
    final controller = widget.controller;
    return AppScope(
      controller: controller,
      child: AnimatedBuilder(
        animation: controller,
        builder: (context, _) {
          return MaterialApp(
            title: 'Renewpane',
            debugShowCheckedModeBanner: false,
            theme: controller.tokens.toThemeData(
              largeText: controller.settings.largeText,
            ),
            builder: (context, child) {
              final media = MediaQuery.of(context);
              final clampedScaler = media.textScaler.clamp(
                minScaleFactor: 0.85,
                maxScaleFactor: 1.3,
              );
              return MediaQuery(
                data: media.copyWith(textScaler: clampedScaler),
                child: child ?? const SizedBox.shrink(),
              );
            },
            home: const AppShell(),
          );
        },
      ),
    );
  }
}
