package com.adyr27.renewpane

import android.app.AlarmManager
import android.app.PendingIntent
import android.content.Context
import android.content.Intent
import android.os.Build
import org.json.JSONArray
import org.json.JSONObject
import java.time.LocalDateTime
import java.time.ZoneId

object AlarmScheduler {
    private const val PREFS = "renewpane_alarms"
    private const val KEY_PLAN_JSON = "plan_json"
    private const val KEY_ALARM_IDS = "alarm_ids"

    fun canScheduleExact(context: Context): Boolean {
        if (Build.VERSION.SDK_INT < Build.VERSION_CODES.S) return true
        val am = context.getSystemService(Context.ALARM_SERVICE) as AlarmManager
        return am.canScheduleExactAlarms()
    }

    fun getStoredPlan(context: Context): JSONObject? {
        val raw = context.getSharedPreferences(PREFS, Context.MODE_PRIVATE)
            .getString(KEY_PLAN_JSON, null) ?: return null
        return try {
            JSONObject(raw)
        } catch (_: Exception) {
            null
        }
    }

    fun schedulePlan(context: Context, planJson: String): Map<String, Any> {
        val prefs = context.getSharedPreferences(PREFS, Context.MODE_PRIVATE)
        cancelStoredAlarms(context)
        prefs.edit().putString(KEY_PLAN_JSON, planJson).apply()
        return rescheduleFromStore(context)
    }

    fun cancelAll(context: Context) {
        cancelStoredAlarms(context)
        context.getSharedPreferences(PREFS, Context.MODE_PRIVATE)
            .edit()
            .remove(KEY_PLAN_JSON)
            .remove(KEY_ALARM_IDS)
            .apply()
    }

    private fun cancelStoredAlarms(context: Context) {
        val prefs = context.getSharedPreferences(PREFS, Context.MODE_PRIVATE)
        val am = context.getSystemService(Context.ALARM_SERVICE) as AlarmManager
        val oldIds = prefs.getStringSet(KEY_ALARM_IDS, emptySet()) ?: emptySet()
        for (idStr in oldIds) {
            val id = idStr.toIntOrNull() ?: continue
            val intent = Intent(context, AlarmReceiver::class.java)
            val pi = PendingIntent.getBroadcast(
                context,
                id,
                intent,
                PendingIntent.FLAG_IMMUTABLE or PendingIntent.FLAG_NO_CREATE
            )
            if (pi != null) {
                am.cancel(pi)
                pi.cancel()
            }
        }
    }

    fun rescheduleFromStore(context: Context): Map<String, Any> {
        val prefs = context.getSharedPreferences(PREFS, Context.MODE_PRIVATE)
        val raw = prefs.getString(KEY_PLAN_JSON, null)
            ?: return mapOf("scheduled" to 0, "exact" to canScheduleExact(context))

        val plan = try {
            JSONObject(raw)
        } catch (_: Exception) {
            return mapOf("scheduled" to 0, "exact" to canScheduleExact(context))
        }

        val alarms = plan.optJSONArray("alarms") ?: JSONArray()
        val am = context.getSystemService(Context.ALARM_SERVICE) as AlarmManager
        val exact = canScheduleExact(context)
        val zone = ZoneId.systemDefault()
        val nowMs = System.currentTimeMillis()

        val activeIds = mutableSetOf<String>()
        var scheduledCount = 0

        for (i in 0 until alarms.length()) {
            val item = alarms.optJSONObject(i) ?: continue
            val alarmId = item.optInt("alarmId", -1)
            val fireAtLocal = item.optString("fireAtLocal", "")
            if (alarmId < 0 || fireAtLocal.isEmpty()) continue

            val triggerMs = try {
                LocalDateTime.parse(fireAtLocal).atZone(zone).toInstant().toEpochMilli()
            } catch (_: Exception) {
                continue
            }
            if (triggerMs <= nowMs) continue

            val intent = Intent(context, AlarmReceiver::class.java).apply {
                putExtra("alarmId", alarmId)
            }
            val pi = PendingIntent.getBroadcast(
                context,
                alarmId,
                intent,
                PendingIntent.FLAG_IMMUTABLE or PendingIntent.FLAG_UPDATE_CURRENT
            )

            try {
                if (exact) {
                    am.setExactAndAllowWhileIdle(AlarmManager.RTC_WAKEUP, triggerMs, pi)
                } else {
                    am.setAndAllowWhileIdle(AlarmManager.RTC_WAKEUP, triggerMs, pi)
                }
                activeIds.add(alarmId.toString())
                scheduledCount++
            } catch (_: SecurityException) {
                am.setAndAllowWhileIdle(AlarmManager.RTC_WAKEUP, triggerMs, pi)
                activeIds.add(alarmId.toString())
                scheduledCount++
            }
        }

        prefs.edit().putStringSet(KEY_ALARM_IDS, activeIds).apply()
        return mapOf("scheduled" to scheduledCount, "exact" to exact)
    }
}
