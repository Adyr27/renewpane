package com.adyr27.renewpane

import android.Manifest
import android.app.NotificationChannel
import android.app.NotificationManager
import android.app.PendingIntent
import android.content.BroadcastReceiver
import android.content.Context
import android.content.Intent
import android.content.pm.PackageManager
import android.os.Build
import androidx.core.app.NotificationCompat
import androidx.core.app.NotificationManagerCompat
import androidx.core.content.ContextCompat
import org.json.JSONArray
import org.json.JSONObject

class AlarmReceiver : BroadcastReceiver() {
    override fun onReceive(context: Context, intent: Intent) {
        val alarmId = intent.getIntExtra("alarmId", -1)
        if (alarmId < 0) return

        val plan = AlarmScheduler.getStoredPlan(context) ?: return
        val frosted = plan.optBoolean("frosted", false)
        val alarms = plan.optJSONArray("alarms") ?: return

        var target: JSONObject? = null
        for (i in 0 until alarms.length()) {
            val candidate = alarms.optJSONObject(i) ?: continue
            if (candidate.optInt("alarmId", -1) == alarmId) {
                target = candidate
                break
            }
        }
        val alarm = target ?: return

        ensureChannels(context)

        val channelId = alarm.optString("channel", "bill_reminders")
        val isTrial = channelId == "free_trial_alerts"
        val accentColor = if (isTrial) 0xFFC23B3B.toInt() else 0xFF1F1E1C.toInt()

        val frostedTitle = alarm.optString("frostedTitle", "A bill is coming up")
        val frostedBody = alarm.optString("frostedBody", "Open Renewpane to see the details.")
        val visibleTitle = if (frosted) frostedTitle else alarm.optString("title", frostedTitle)
        val visibleBody = if (frosted) frostedBody else alarm.optString("body", frostedBody)
        val bigText = if (frosted || alarm.isNull("bigText")) null else alarm.optString("bigText", "")
        val actions = alarm.optString("actions", "none")

        val subIds = alarm.optJSONArray("subscriptionIds") ?: JSONArray()
        val firstSubId = if (subIds.length() > 0) subIds.optString(0, "") else ""
        val alertType = alarm.optString("alertType", "renewal_3d")
        val targetDate = alarm.optString("targetDate", "")

        val openIntent = Intent(context, MainActivity::class.java).apply {
            flags = Intent.FLAG_ACTIVITY_NEW_TASK or Intent.FLAG_ACTIVITY_CLEAR_TOP
            putExtra("action", "open")
        }
        val contentPi = PendingIntent.getActivity(
            context,
            alarmId,
            openIntent,
            PendingIntent.FLAG_IMMUTABLE or PendingIntent.FLAG_UPDATE_CURRENT
        )

        val publicNotif = NotificationCompat.Builder(context, channelId)
            .setSmallIcon(R.drawable.ic_eclipse_notif)
            .setColor(accentColor)
            .setContentTitle(frostedTitle)
            .setContentText(frostedBody)
            .build()

        val builder = NotificationCompat.Builder(context, channelId)
            .setSmallIcon(R.drawable.ic_eclipse_notif)
            .setColor(accentColor)
            .setContentTitle(visibleTitle)
            .setContentText(visibleBody)
            .setContentIntent(contentPi)
            .setAutoCancel(true)
            .setVisibility(NotificationCompat.VISIBILITY_PRIVATE)
            .setPublicVersion(publicNotif)
            .setPriority(if (isTrial) NotificationCompat.PRIORITY_HIGH else NotificationCompat.PRIORITY_DEFAULT)

        if (!bigText.isNullOrEmpty()) {
            builder.setStyle(NotificationCompat.BigTextStyle().bigText(bigText))
        }

        if (!frosted) {
            if (actions == "keep_cancel" && firstSubId.isNotEmpty()) {
                val keepIntent = Intent(context, ActionReceiver::class.java).apply {
                    putExtra("alarmId", alarmId)
                    putExtra("subscriptionId", firstSubId)
                    putExtra("alertType", alertType)
                    putExtra("targetDate", targetDate)
                }
                val keepPi = PendingIntent.getBroadcast(
                    context,
                    alarmId + 1,
                    keepIntent,
                    PendingIntent.FLAG_IMMUTABLE or PendingIntent.FLAG_UPDATE_CURRENT
                )
                builder.addAction(0, "Keep", keepPi)

                val cancelIntent = Intent(context, MainActivity::class.java).apply {
                    flags = Intent.FLAG_ACTIVITY_NEW_TASK or Intent.FLAG_ACTIVITY_CLEAR_TOP
                    putExtra("action", "cancel")
                    putExtra("subscriptionId", firstSubId)
                }
                val cancelPi = PendingIntent.getActivity(
                    context,
                    alarmId + 2,
                    cancelIntent,
                    PendingIntent.FLAG_IMMUTABLE or PendingIntent.FLAG_UPDATE_CURRENT
                )
                builder.addAction(0, "Cancel it", cancelPi)
            } else if (actions == "review") {
                builder.addAction(0, "Review", contentPi)
            }
        }

        if (Build.VERSION.SDK_INT < Build.VERSION_CODES.TIRAMISU ||
            ContextCompat.checkSelfPermission(context, Manifest.permission.POST_NOTIFICATIONS) ==
            PackageManager.PERMISSION_GRANTED
        ) {
            NotificationManagerCompat.from(context).notify(alarmId, builder.build())
        }

        for (i in 0 until subIds.length()) {
            val sid = subIds.optString(i, "")
            if (sid.isEmpty()) continue
            ActionReceiver.appendPendingAction(
                context,
                JSONObject().apply {
                    put("action", "shown")
                    put("subscriptionId", sid)
                    put("alertType", alertType)
                    put("targetDate", targetDate)
                    put("atEpochMs", System.currentTimeMillis())
                }
            )
        }
    }

    private fun ensureChannels(context: Context) {
        val nm = context.getSystemService(Context.NOTIFICATION_SERVICE) as NotificationManager
        val billCh = NotificationChannel(
            "bill_reminders",
            "Bill reminders",
            NotificationManager.IMPORTANCE_DEFAULT
        ).apply {
            description = "Upcoming renewal reminders"
        }
        val trialCh = NotificationChannel(
            "free_trial_alerts",
            "Free trial alerts",
            NotificationManager.IMPORTANCE_HIGH
        ).apply {
            description = "Alerts before free trials charge"
        }
        nm.createNotificationChannel(billCh)
        nm.createNotificationChannel(trialCh)
    }
}
