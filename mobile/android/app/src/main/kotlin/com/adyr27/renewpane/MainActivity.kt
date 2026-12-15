package com.adyr27.renewpane

import android.Manifest
import android.app.Activity
import android.content.Intent
import android.content.pm.PackageManager
import android.net.Uri
import android.os.Build
import android.os.Bundle
import android.provider.OpenableColumns
import android.provider.Settings
import androidx.core.app.NotificationManagerCompat
import androidx.core.content.ContextCompat
import io.flutter.embedding.android.FlutterActivity
import io.flutter.embedding.engine.FlutterEngine
import io.flutter.plugin.common.MethodChannel
import java.io.ByteArrayOutputStream

class MainActivity : FlutterActivity() {
    companion object {
        private const val CHANNEL = "com.adyr27.renewpane/native"
        private const val REQ_NOTIF = 1001
        private const val REQ_SAVE_DOC = 1002
        private const val REQ_OPEN_DOC = 1003
        private const val MAX_BACKUP_BYTES = 10 * 1024 * 1024
        private val UUID_REGEX = Regex("^[0-9a-fA-F]{8}-[0-9a-fA-F]{4}-[0-9a-fA-F]{4}-[0-9a-fA-F]{4}-[0-9a-fA-F]{12}$")
    }

    private var pendingNotifResult: MethodChannel.Result? = null
    private var pendingDocResult: MethodChannel.Result? = null
    private var pendingSaveContent: String? = null
    private var pendingLaunchAction: Map<String, String>? = null

    override fun onCreate(savedInstanceState: Bundle?) {
        super.onCreate(savedInstanceState)
        captureLaunchAction(intent)
    }

    override fun onNewIntent(intent: Intent) {
        super.onNewIntent(intent)
        setIntent(intent)
        captureLaunchAction(intent)
    }

    private fun captureLaunchAction(intent: Intent?) {
        if (intent == null) return
        val action = intent.getStringExtra("action") ?: return
        if (action != "open" && action != "cancel") return
        val subId = intent.getStringExtra("subscriptionId")
        val map = mutableMapOf("action" to action)
        if (subId != null && UUID_REGEX.matches(subId)) {
            map["subscriptionId"] = subId
        }
        pendingLaunchAction = map
    }

    override fun configureFlutterEngine(flutterEngine: FlutterEngine) {
        super.configureFlutterEngine(flutterEngine)
        MethodChannel(flutterEngine.dartExecutor.binaryMessenger, CHANNEL).setMethodCallHandler { call, result ->
            when (call.method) {
                "scheduleAlarms" -> {
                    val planJson = call.argument<String>("planJson") ?: "{}"
                    result.success(AlarmScheduler.schedulePlan(this, planJson))
                }
                "cancelAllAlarms" -> {
                    AlarmScheduler.cancelAll(this)
                    result.success(null)
                }
                "canScheduleExact" -> {
                    result.success(AlarmScheduler.canScheduleExact(this))
                }
                "openExactAlarmSettings" -> {
                    if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.S) {
                        val intent = Intent(Settings.ACTION_REQUEST_SCHEDULE_EXACT_ALARM).apply {
                            data = Uri.parse("package:$packageName")
                        }
                        startActivity(intent)
                    }
                    result.success(null)
                }
                "notificationsEnabled" -> {
                    val enabled = if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.TIRAMISU) {
                        ContextCompat.checkSelfPermission(this, Manifest.permission.POST_NOTIFICATIONS) ==
                            PackageManager.PERMISSION_GRANTED
                    } else {
                        NotificationManagerCompat.from(this).areNotificationsEnabled()
                    }
                    result.success(enabled)
                }
                "requestNotificationPermission" -> {
                    if (Build.VERSION.SDK_INT < Build.VERSION_CODES.TIRAMISU) {
                        result.success(NotificationManagerCompat.from(this).areNotificationsEnabled())
                    } else if (ContextCompat.checkSelfPermission(this, Manifest.permission.POST_NOTIFICATIONS) ==
                        PackageManager.PERMISSION_GRANTED
                    ) {
                        result.success(true)
                    } else {
                        pendingNotifResult = result
                        requestPermissions(arrayOf(Manifest.permission.POST_NOTIFICATIONS), REQ_NOTIF)
                    }
                }
                "drainPendingActions" -> {
                    result.success(ActionReceiver.drainAll(this))
                }
                "consumeLaunchAction" -> {
                    val action = pendingLaunchAction
                    pendingLaunchAction = null
                    result.success(action)
                }
                "openUrl" -> {
                    val raw = call.argument<String>("url") ?: ""
                    val uri = try {
                        Uri.parse(raw)
                    } catch (_: Exception) {
                        null
                    }
                    val scheme = uri?.scheme?.lowercase()
                    if (uri == null || (scheme != "http" && scheme != "https") || uri.host.isNullOrEmpty()) {
                        result.success(false)
                    } else {
                        try {
                            startActivity(Intent(Intent.ACTION_VIEW, uri))
                            result.success(true)
                        } catch (_: Exception) {
                            result.success(false)
                        }
                    }
                }
                "saveDocument" -> {
                    if (pendingDocResult != null) {
                        result.error("BUSY", "Another file picker is already open", null)
                        return@setMethodCallHandler
                    }
                    val fileName = call.argument<String>("fileName") ?: "renewpane-backup.json"
                    val content = call.argument<String>("content") ?: ""
                    pendingSaveContent = content
                    pendingDocResult = result
                    val intent = Intent(Intent.ACTION_CREATE_DOCUMENT).apply {
                        addCategory(Intent.CATEGORY_OPENABLE)
                        type = "application/json"
                        putExtra(Intent.EXTRA_TITLE, fileName)
                    }
                    startActivityForResult(intent, REQ_SAVE_DOC)
                }
                "openJsonDocument" -> {
                    if (pendingDocResult != null) {
                        result.error("BUSY", "Another file picker is already open", null)
                        return@setMethodCallHandler
                    }
                    pendingDocResult = result
                    val intent = Intent(Intent.ACTION_OPEN_DOCUMENT).apply {
                        addCategory(Intent.CATEGORY_OPENABLE)
                        type = "application/json"
                        putExtra(Intent.EXTRA_MIME_TYPES, arrayOf("application/json", "text/plain"))
                    }
                    startActivityForResult(intent, REQ_OPEN_DOC)
                }
                else -> result.notImplemented()
            }
        }
    }

    override fun onRequestPermissionsResult(
        requestCode: Int,
        permissions: Array<out String>,
        grantResults: IntArray
    ) {
        super.onRequestPermissionsResult(requestCode, permissions, grantResults)
        if (requestCode == REQ_NOTIF) {
            val granted = grantResults.isNotEmpty() && grantResults[0] == PackageManager.PERMISSION_GRANTED
            pendingNotifResult?.success(granted)
            pendingNotifResult = null
        }
    }

    override fun onActivityResult(requestCode: Int, resultCode: Int, data: Intent?) {
        super.onActivityResult(requestCode, resultCode, data)
        if (requestCode == REQ_SAVE_DOC) {
            val res = pendingDocResult
            val content = pendingSaveContent
            pendingDocResult = null
            pendingSaveContent = null
            val uri = data?.data
            if (resultCode != Activity.RESULT_OK || uri == null || content == null) {
                res?.success(false)
                return
            }
            try {
                contentResolver.openOutputStream(uri)?.use { out ->
                    out.write(content.toByteArray(Charsets.UTF_8))
                }
                res?.success(true)
            } catch (_: Exception) {
                res?.success(false)
            }
        } else if (requestCode == REQ_OPEN_DOC) {
            val res = pendingDocResult
            pendingDocResult = null
            val uri = data?.data
            if (resultCode != Activity.RESULT_OK || uri == null) {
                res?.success(null)
                return
            }
            try {
                contentResolver.query(uri, arrayOf(OpenableColumns.SIZE), null, null, null)?.use { cursor ->
                    if (cursor.moveToFirst()) {
                        val sizeIdx = cursor.getColumnIndex(OpenableColumns.SIZE)
                        if (sizeIdx >= 0 && !cursor.isNull(sizeIdx)) {
                            val size = cursor.getLong(sizeIdx)
                            if (size > MAX_BACKUP_BYTES) {
                                res?.error("too_large", "This backup file is too big. The limit is 10 MB.", null)
                                return
                            }
                        }
                    }
                }
                val stream = contentResolver.openInputStream(uri)
                if (stream == null) {
                    res?.success(null)
                    return
                }
                stream.use { input ->
                    val buffer = ByteArrayOutputStream()
                    val chunk = ByteArray(8192)
                    var total = 0
                    while (true) {
                        val read = input.read(chunk)
                        if (read <= 0) break
                        total += read
                        if (total > MAX_BACKUP_BYTES) {
                            res?.error("too_large", "This backup file is too big. The limit is 10 MB.", null)
                            return
                        }
                        buffer.write(chunk, 0, read)
                    }
                    res?.success(buffer.toString(Charsets.UTF_8.name()))
                }
            } catch (_: Exception) {
                res?.success(null)
            }
        }
    }
}
