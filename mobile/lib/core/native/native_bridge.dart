import 'dart:convert';
import 'package:flutter/services.dart';

const bool kScreenshotSuite =
    bool.fromEnvironment('RENEWPANE_SCREENSHOT_SUITE');

class PendingAlarmAction {
  const PendingAlarmAction({
    required this.action,
    required this.subscriptionId,
    required this.alertType,
    required this.targetDate,
  });

  factory PendingAlarmAction.fromJson(Map<String, dynamic> j) =>
      PendingAlarmAction(
        action: j['action'] as String? ?? 'shown',
        subscriptionId: j['subscriptionId'] as String? ?? '',
        alertType: j['alertType'] as String? ?? 'renewal_3d',
        targetDate: j['targetDate'] as String? ?? '',
      );

  final String action;
  final String subscriptionId;
  final String alertType;
  final String targetDate;
}

class LaunchAction {
  const LaunchAction({required this.action, this.subscriptionId});
  final String action;
  final String? subscriptionId;
}

abstract class NativeBridgeApi {
  Future<Map<String, dynamic>> scheduleAlarms(String planJson);
  Future<void> cancelAllAlarms();
  Future<bool> canScheduleExact();
  Future<void> openExactAlarmSettings();
  Future<bool> notificationsEnabled();
  Future<bool> requestNotificationPermission();
  Future<List<PendingAlarmAction>> drainPendingActions();
  Future<LaunchAction?> consumeLaunchAction();
  Future<bool> openUrl(String url);
  Future<bool> saveDocument(String fileName, String content);
  Future<String?> openJsonDocument();
}

class MethodChannelNativeBridge implements NativeBridgeApi {
  static const MethodChannel _channel =
      MethodChannel('com.adyr27.renewpane/native');

  @override
  Future<Map<String, dynamic>> scheduleAlarms(String planJson) async {
    if (kScreenshotSuite) return {'scheduled': 0, 'exact': true};
    try {
      final res = await _channel.invokeMapMethod<String, dynamic>(
        'scheduleAlarms',
        {'planJson': planJson},
      );
      return res ?? {'scheduled': 0, 'exact': true};
    } on MissingPluginException {
      return {'scheduled': 0, 'exact': true};
    }
  }

  @override
  Future<void> cancelAllAlarms() async {
    if (kScreenshotSuite) return;
    try {
      await _channel.invokeMethod<void>('cancelAllAlarms');
    } on MissingPluginException {
      return;
    }
  }

  @override
  Future<bool> canScheduleExact() async {
    if (kScreenshotSuite) return true;
    try {
      return await _channel.invokeMethod<bool>('canScheduleExact') ?? true;
    } on MissingPluginException {
      return true;
    }
  }

  @override
  Future<void> openExactAlarmSettings() async {
    if (kScreenshotSuite) return;
    try {
      await _channel.invokeMethod<void>('openExactAlarmSettings');
    } on MissingPluginException {
      return;
    }
  }

  @override
  Future<bool> notificationsEnabled() async {
    if (kScreenshotSuite) return true;
    try {
      return await _channel.invokeMethod<bool>('notificationsEnabled') ?? false;
    } on MissingPluginException {
      return false;
    }
  }

  @override
  Future<bool> requestNotificationPermission() async {
    if (kScreenshotSuite) return true;
    try {
      return await _channel
              .invokeMethod<bool>('requestNotificationPermission') ??
          false;
    } on MissingPluginException {
      return false;
    }
  }

  @override
  Future<List<PendingAlarmAction>> drainPendingActions() async {
    if (kScreenshotSuite) return const [];
    try {
      final raw = await _channel.invokeMethod<String>('drainPendingActions');
      if (raw == null || raw.isEmpty) return const [];
      final list = jsonDecode(raw) as List;
      return list
          .map((e) => PendingAlarmAction.fromJson(
              (e as Map).cast<String, dynamic>()))
          .toList();
    } on MissingPluginException {
      return const [];
    }
  }

  @override
  Future<LaunchAction?> consumeLaunchAction() async {
    if (kScreenshotSuite) return null;
    try {
      final map = await _channel
          .invokeMapMethod<String, dynamic>('consumeLaunchAction');
      if (map == null) return null;
      final action = map['action'] as String?;
      if (action == null) return null;
      return LaunchAction(
        action: action,
        subscriptionId: map['subscriptionId'] as String?,
      );
    } on MissingPluginException {
      return null;
    }
  }

  @override
  Future<bool> openUrl(String url) async {
    if (kScreenshotSuite) return false;
    try {
      return await _channel.invokeMethod<bool>('openUrl', {'url': url}) ??
          false;
    } on MissingPluginException {
      return false;
    }
  }

  @override
  Future<bool> saveDocument(String fileName, String content) async {
    if (kScreenshotSuite) return false;
    try {
      return await _channel.invokeMethod<bool>('saveDocument', {
            'fileName': fileName,
            'content': content,
          }) ??
          false;
    } on MissingPluginException {
      return false;
    }
  }

  @override
  Future<String?> openJsonDocument() async {
    if (kScreenshotSuite) return null;
    try {
      return await _channel.invokeMethod<String>('openJsonDocument');
    } on MissingPluginException {
      return null;
    }
  }
}

class NoopNativeBridge implements NativeBridgeApi {
  const NoopNativeBridge();

  @override
  Future<bool> canScheduleExact() async => true;
  @override
  Future<void> cancelAllAlarms() async {}
  @override
  Future<LaunchAction?> consumeLaunchAction() async => null;
  @override
  Future<List<PendingAlarmAction>> drainPendingActions() async => const [];
  @override
  Future<bool> notificationsEnabled() async => true;
  @override
  Future<void> openExactAlarmSettings() async {}
  @override
  Future<String?> openJsonDocument() async => null;
  @override
  Future<bool> openUrl(String url) async => false;
  @override
  Future<bool> requestNotificationPermission() async => true;
  @override
  Future<bool> saveDocument(String fileName, String content) async => false;
  @override
  Future<Map<String, dynamic>> scheduleAlarms(String planJson) async =>
      const {'scheduled': 0, 'exact': true};
}
