import 'dart:io';
import 'package:home_widget/home_widget.dart';
import '../ffi/dto.dart';
import '../native/native_bridge.dart';

class HomeWidgetSync {
  static const String _androidProvider =
      'com.adyr27.renewpane.RenewpaneWidgetProvider';

  static Future<void> sync({
    required HomeDashboard dashboard,
    required AppSettings settings,
    required bool isLight,
  }) async {
    if (kScreenshotSuite || !Platform.isAndroid) return;

    final frost = settings.privacyFrost;
    final total = frost ? 'Hidden' : dashboard.monthlyTotal.text;

    String nextName = 'No upcoming bills';
    String nextDate = '';
    String nextAmount = '';
    if (dashboard.next7Days.isNotEmpty &&
        dashboard.next7Days.first.items.isNotEmpty) {
      final firstItem = dashboard.next7Days.first.items.first;
      nextName = firstItem.sub.name;
      nextDate = firstItem.sub.view.nextDueText;
      nextAmount = frost ? 'Hidden' : firstItem.amountDue.text;
    }

    final trialsCount = dashboard.trialAlerts.length;
    final trialsText = trialsCount == 0
        ? ''
        : trialsCount == 1
            ? '1 free trial ends soon'
            : '$trialsCount free trials end soon';

    try {
      await HomeWidget.saveWidgetData<String>('rp_total', total);
      await HomeWidget.saveWidgetData<String>('rp_next_name', nextName);
      await HomeWidget.saveWidgetData<String>('rp_next_date', nextDate);
      await HomeWidget.saveWidgetData<String>('rp_next_amount', nextAmount);
      await HomeWidget.saveWidgetData<String>('rp_trials_text', trialsText);
      await HomeWidget.saveWidgetData<bool>('rp_is_light', isLight);
      await HomeWidget.saveWidgetData<bool>('rp_frost', frost);
      await HomeWidget.updateWidget(qualifiedAndroidName: _androidProvider);
    } catch (_) {
      // Widget update is best-effort; never fail main UI.
    }
  }
}
