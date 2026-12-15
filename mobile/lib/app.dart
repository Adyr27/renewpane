import 'package:flutter/material.dart';
import 'screens/shell.dart';
import 'state/app_controller.dart';
import 'state/app_scope.dart';

class RenewpaneApp extends StatelessWidget {
  const RenewpaneApp({super.key, required this.controller});

  final AppController controller;

  @override
  Widget build(BuildContext context) {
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
