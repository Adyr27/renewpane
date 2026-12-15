package com.adyr27.renewpane

import android.content.BroadcastReceiver
import android.content.Context
import android.content.Intent
import androidx.core.app.NotificationManagerCompat
import org.json.JSONArray
import org.json.JSONObject

class ActionReceiver : BroadcastReceiver() {
    override fun onReceive(context: Context, intent: Intent) {
        val alarmId = intent.getIntExtra("alarmId", -1)
        val subId = intent.getStringExtra("subscriptionId") ?: return
        val alertType = intent.getStringExtra("alertType") ?: "renewal_3d"
        val targetDate = intent.getStringExtra("targetDate") ?: return

        appendPendingAction(
            context,
            JSONObject().apply {
                put("action", "keep")
                put("subscriptionId", subId)
                put("alertType", alertType)
                put("targetDate", targetDate)
                put("atEpochMs", System.currentTimeMillis())
            }
        )

        if (alarmId >= 0) {
            NotificationManagerCompat.from(context).cancel(alarmId)
        }
    }

    companion object {
        private const val PREFS = "renewpane_pending"
        private const val KEY_QUEUE = "queue_json"
        private const val MAX_ITEMS = 200

        @Synchronized
        fun appendPendingAction(context: Context, entry: JSONObject) {
            val prefs = context.getSharedPreferences(PREFS, Context.MODE_PRIVATE)
            val arr = try {
                JSONArray(prefs.getString(KEY_QUEUE, "[]"))
            } catch (_: Exception) {
                JSONArray()
            }
            arr.put(entry)
            val trimmed = JSONArray()
            val start = (arr.length() - MAX_ITEMS).coerceAtLeast(0)
            for (i in start until arr.length()) {
                trimmed.put(arr.get(i))
            }
            prefs.edit().putString(KEY_QUEUE, trimmed.toString()).apply()
        }

        @Synchronized
        fun drainAll(context: Context): String {
            val prefs = context.getSharedPreferences(PREFS, Context.MODE_PRIVATE)
            val raw = prefs.getString(KEY_QUEUE, "[]") ?: "[]"
            prefs.edit().putString(KEY_QUEUE, "[]").apply()
            return raw
        }
    }
}
