package com.adyr27.renewpane

import android.app.PendingIntent
import android.appwidget.AppWidgetManager
import android.content.Context
import android.content.Intent
import android.content.SharedPreferences
import android.view.View
import android.widget.RemoteViews
import es.antonborri.home_widget.HomeWidgetProvider

class RenewpaneWidgetProvider : HomeWidgetProvider() {
    override fun onUpdate(
        context: Context,
        appWidgetManager: AppWidgetManager,
        appWidgetIds: IntArray,
        widgetData: SharedPreferences
    ) {
        val total = widgetData.getString("rp_total", "$0.00") ?: "$0.00"
        val nextName = widgetData.getString("rp_next_name", "No upcoming bills") ?: "No upcoming bills"
        val nextDate = widgetData.getString("rp_next_date", "") ?: ""
        val nextAmount = widgetData.getString("rp_next_amount", "") ?: ""
        val trialsText = widgetData.getString("rp_trials_text", "") ?: ""
        val isLight = widgetData.getBoolean("rp_is_light", false)

        val primaryColor = if (isLight) 0xFF1F1E1C.toInt() else 0xFFF3F1EC.toInt()
        val mutedColor = if (isLight) 0xFF3B3A38.toInt() else 0xFFDDDAD4.toInt()
        val bgRes = if (isLight) R.drawable.rp_widget_bg_light else R.drawable.rp_widget_bg_dark

        val launchIntent = Intent(context, MainActivity::class.java).apply {
            flags = Intent.FLAG_ACTIVITY_NEW_TASK or Intent.FLAG_ACTIVITY_CLEAR_TOP
        }
        val pi = PendingIntent.getActivity(
            context,
            9001,
            launchIntent,
            PendingIntent.FLAG_IMMUTABLE or PendingIntent.FLAG_UPDATE_CURRENT
        )

        for (widgetId in appWidgetIds) {
            val views = RemoteViews(context.packageName, R.layout.renewpane_widget_4x2).apply {
                setInt(R.id.widget_root, "setBackgroundResource", bgRes)
                setTextColor(R.id.widget_month_label, mutedColor)
                setTextColor(R.id.widget_total, primaryColor)
                setTextColor(R.id.widget_next_label, mutedColor)
                setTextColor(R.id.widget_next_name, primaryColor)
                setTextColor(R.id.widget_next_date, mutedColor)
                setTextColor(R.id.widget_next_amount, primaryColor)

                setTextViewText(R.id.widget_total, total)
                setTextViewText(R.id.widget_next_name, nextName)
                setTextViewText(R.id.widget_next_date, nextDate)
                setTextViewText(R.id.widget_next_amount, nextAmount)

                if (trialsText.isEmpty()) {
                    setViewVisibility(R.id.widget_trials, View.GONE)
                } else {
                    setViewVisibility(R.id.widget_trials, View.VISIBLE)
                    setTextViewText(R.id.widget_trials, trialsText)
                }

                setOnClickPendingIntent(R.id.widget_root, pi)
            }
            appWidgetManager.updateAppWidget(widgetId, views)
        }
    }
}
