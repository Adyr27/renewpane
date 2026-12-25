package com.adyr27.renewpane

import android.Manifest
import android.app.Activity
import android.app.ActivityManager
import android.content.Context
import android.content.Intent
import android.content.pm.PackageManager
import android.graphics.Color
import android.net.Uri
import android.os.Build
import android.os.Bundle
import android.provider.OpenableColumns
import android.provider.Settings
import android.util.Base64
import androidx.core.app.NotificationManagerCompat
import androidx.core.content.ContextCompat
import androidx.core.view.WindowCompat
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
        private const val REQ_SAVE_BIN = 1004
        private const val REQ_OPEN_VAULT = 1005
        private const val REQ_PICK_SAF = 1006
        private const val REQ_CAMERA = 1007
        private const val REQ_SCAN_QR = 1008
        private const val MAX_BACKUP_BYTES = 10 * 1024 * 1024
        private val UUID_REGEX = Regex("^[0-9a-fA-F]{8}-[0-9a-fA-F]{4}-[0-9a-fA-F]{4}-[0-9a-fA-F]{4}-[0-9a-fA-F]{12}$")
    }

    private var pendingNotifResult: MethodChannel.Result? = null
    private var pendingDocResult: MethodChannel.Result? = null
    private var pendingSaveContent: String? = null
    private var pendingSaveBytes: ByteArray? = null
    private var pendingLaunchAction: Map<String, String>? = null
    private var pendingQrResult: MethodChannel.Result? = null

    @Suppress("DEPRECATION")
    override fun onCreate(savedInstanceState: Bundle?) {
        super.onCreate(savedInstanceState)
        WindowCompat.setDecorFitsSystemWindows(window, false)
        window.statusBarColor = Color.TRANSPARENT
        window.navigationBarColor = Color.TRANSPARENT
        if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.Q) {
            window.isStatusBarContrastEnforced = false
            window.isNavigationBarContrastEnforced = false
        }
        if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.R) {
            runCatching {
                val am = getSystemService(Context.ACTIVITY_SERVICE) as? ActivityManager
                if (am?.isLowRamDevice == true) {
                    val currentDisplay = display
                    val currentMode = currentDisplay?.mode
                    if (currentDisplay != null && currentMode != null) {
                        val preferred60 = currentDisplay.supportedModes?.firstOrNull { mode ->
                            mode.physicalWidth == currentMode.physicalWidth &&
                                mode.physicalHeight == currentMode.physicalHeight &&
                                mode.refreshRate in 58.0f..62.0f
                        }
                        if (preferred60 != null) {
                            window.attributes = window.attributes.apply {
                                preferredDisplayModeId = preferred60.modeId
                            }
                        }
                    }
                }
            }
        }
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
                "storeSecret" -> {
                    val key = call.argument<String>("key") ?: ""
                    val value = call.argument<String>("value") ?: ""
                    result.success(KeystoreSecretStore.store(this, key, value))
                }
                "readSecret" -> {
                    val key = call.argument<String>("key") ?: ""
                    result.success(KeystoreSecretStore.read(this, key))
                }
                "deleteSecret" -> {
                    val key = call.argument<String>("key") ?: ""
                    result.success(KeystoreSecretStore.delete(this, key))
                }
                "saveBinaryDocument" -> {
                    if (pendingDocResult != null) {
                        result.error("BUSY", "Another file picker is already open", null)
                        return@setMethodCallHandler
                    }
                    val fileName = call.argument<String>("fileName") ?: "renewpane-vault.renewpane"
                    val b64 = call.argument<String>("bytesBase64") ?: ""
                    val bytes = try {
                        Base64.decode(b64, Base64.DEFAULT)
                    } catch (_: Exception) {
                        result.success(false)
                        return@setMethodCallHandler
                    }
                    pendingSaveBytes = bytes
                    pendingDocResult = result
                    val intent = Intent(Intent.ACTION_CREATE_DOCUMENT).apply {
                        addCategory(Intent.CATEGORY_OPENABLE)
                        type = "application/octet-stream"
                        putExtra(Intent.EXTRA_TITLE, fileName)
                    }
                    startActivityForResult(intent, REQ_SAVE_BIN)
                }
                "openVaultDocumentBase64" -> {
                    if (pendingDocResult != null) {
                        result.error("BUSY", "Another file picker is already open", null)
                        return@setMethodCallHandler
                    }
                    pendingDocResult = result
                    val intent = Intent(Intent.ACTION_OPEN_DOCUMENT).apply {
                        addCategory(Intent.CATEGORY_OPENABLE)
                        type = "*/*"
                        putExtra(
                            Intent.EXTRA_MIME_TYPES,
                            arrayOf("application/octet-stream", "application/json", "text/plain"),
                        )
                    }
                    startActivityForResult(intent, REQ_OPEN_VAULT)
                }
                "pickVaultSafFile" -> {
                    if (pendingDocResult != null) {
                        result.error("BUSY", "Another file picker is already open", null)
                        return@setMethodCallHandler
                    }
                    val createNew = call.argument<Boolean>("createNew") ?: false
                    val fileName = call.argument<String>("fileName") ?: "renewpane.vault.renewpane"
                    pendingDocResult = result
                    val intent = if (createNew) {
                        Intent(Intent.ACTION_CREATE_DOCUMENT).apply {
                            addCategory(Intent.CATEGORY_OPENABLE)
                            type = "application/octet-stream"
                            putExtra(Intent.EXTRA_TITLE, fileName)
                            addFlags(
                                Intent.FLAG_GRANT_READ_URI_PERMISSION or
                                    Intent.FLAG_GRANT_WRITE_URI_PERMISSION or
                                    Intent.FLAG_GRANT_PERSISTABLE_URI_PERMISSION,
                            )
                        }
                    } else {
                        Intent(Intent.ACTION_OPEN_DOCUMENT).apply {
                            addCategory(Intent.CATEGORY_OPENABLE)
                            type = "*/*"
                            addFlags(
                                Intent.FLAG_GRANT_READ_URI_PERMISSION or
                                    Intent.FLAG_GRANT_WRITE_URI_PERMISSION or
                                    Intent.FLAG_GRANT_PERSISTABLE_URI_PERMISSION,
                            )
                        }
                    }
                    startActivityForResult(intent, REQ_PICK_SAF)
                }
                "readVaultSafBase64" -> {
                    val rawUri = call.argument<String>("uri") ?: ""
                    if (rawUri.isEmpty()) {
                        result.success(null)
                        return@setMethodCallHandler
                    }
                    try {
                        val bytes = readUriBytesCapped(Uri.parse(rawUri))
                        if (bytes == null || bytes.isEmpty()) {
                            result.success(null)
                        } else {
                            result.success(Base64.encodeToString(bytes, Base64.NO_WRAP))
                        }
                    } catch (_: Exception) {
                        result.success(null)
                    }
                }
                "writeVaultSafBase64" -> {
                    val rawUri = call.argument<String>("uri") ?: ""
                    val b64 = call.argument<String>("bytesBase64") ?: ""
                    try {
                        val bytes = Base64.decode(b64, Base64.DEFAULT)
                        val uri = Uri.parse(rawUri)
                        contentResolver.openOutputStream(uri, "wt")?.use { out ->
                            out.write(bytes)
                        }
                        result.success(true)
                    } catch (_: Exception) {
                        result.success(false)
                    }
                }
                "scanSyncQr" -> {
                    if (pendingQrResult != null) {
                        result.error("BUSY", "Scanner is already open", null)
                        return@setMethodCallHandler
                    }
                    pendingQrResult = result
                    if (ContextCompat.checkSelfPermission(this, Manifest.permission.CAMERA) ==
                        PackageManager.PERMISSION_GRANTED
                    ) {
                        startActivityForResult(Intent(this, QrScannerActivity::class.java), REQ_SCAN_QR)
                    } else {
                        requestPermissions(arrayOf(Manifest.permission.CAMERA), REQ_CAMERA)
                    }
                }
                else -> result.notImplemented()
            }
        }
    }

    private fun readUriBytesCapped(uri: Uri): ByteArray? {
        contentResolver.query(uri, arrayOf(OpenableColumns.SIZE), null, null, null)?.use { cursor ->
            if (cursor.moveToFirst()) {
                val sizeIdx = cursor.getColumnIndex(OpenableColumns.SIZE)
                if (sizeIdx >= 0 && !cursor.isNull(sizeIdx)) {
                    if (cursor.getLong(sizeIdx) > MAX_BACKUP_BYTES) {
                        throw IllegalArgumentException("too_large")
                    }
                }
            }
        }
        val stream = contentResolver.openInputStream(uri) ?: return null
        stream.use { input ->
            val buffer = ByteArrayOutputStream()
            val chunk = ByteArray(8192)
            var total = 0
            while (true) {
                val read = input.read(chunk)
                if (read <= 0) break
                total += read
                if (total > MAX_BACKUP_BYTES) {
                    throw IllegalArgumentException("too_large")
                }
                buffer.write(chunk, 0, read)
            }
            return buffer.toByteArray()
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
        } else if (requestCode == REQ_CAMERA) {
            val granted = grantResults.isNotEmpty() && grantResults[0] == PackageManager.PERMISSION_GRANTED
            if (granted) {
                startActivityForResult(Intent(this, QrScannerActivity::class.java), REQ_SCAN_QR)
            } else {
                pendingQrResult?.success(null)
                pendingQrResult = null
            }
        }
    }

    override fun onActivityResult(requestCode: Int, resultCode: Int, data: Intent?) {
        super.onActivityResult(requestCode, resultCode, data)
        when (requestCode) {
            REQ_SAVE_DOC -> {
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
            }
            REQ_OPEN_DOC -> {
                val res = pendingDocResult
                pendingDocResult = null
                val uri = data?.data
                if (resultCode != Activity.RESULT_OK || uri == null) {
                    res?.success(null)
                    return
                }
                try {
                    val bytes = readUriBytesCapped(uri)
                    res?.success(bytes?.let { String(it, Charsets.UTF_8) })
                } catch (e: IllegalArgumentException) {
                    res?.error("too_large", "This backup file is too big. The limit is 10 MB.", null)
                } catch (_: Exception) {
                    res?.success(null)
                }
            }
            REQ_SAVE_BIN -> {
                val res = pendingDocResult
                val bytes = pendingSaveBytes
                pendingDocResult = null
                pendingSaveBytes = null
                val uri = data?.data
                if (resultCode != Activity.RESULT_OK || uri == null || bytes == null) {
                    res?.success(false)
                    return
                }
                try {
                    contentResolver.openOutputStream(uri, "wt")?.use { out ->
                        out.write(bytes)
                    }
                    res?.success(true)
                } catch (_: Exception) {
                    res?.success(false)
                }
            }
            REQ_OPEN_VAULT -> {
                val res = pendingDocResult
                pendingDocResult = null
                val uri = data?.data
                if (resultCode != Activity.RESULT_OK || uri == null) {
                    res?.success(null)
                    return
                }
                try {
                    val bytes = readUriBytesCapped(uri)
                    res?.success(bytes?.let { Base64.encodeToString(it, Base64.NO_WRAP) })
                } catch (e: IllegalArgumentException) {
                    res?.error("too_large", "This backup file is too big. The limit is 10 MB.", null)
                } catch (_: Exception) {
                    res?.success(null)
                }
            }
            REQ_PICK_SAF -> {
                val res = pendingDocResult
                pendingDocResult = null
                val uri = data?.data
                if (resultCode != Activity.RESULT_OK || uri == null) {
                    res?.success(null)
                    return
                }
                try {
                    val takeFlags = (data.flags and (
                        Intent.FLAG_GRANT_READ_URI_PERMISSION or Intent.FLAG_GRANT_WRITE_URI_PERMISSION
                    ))
                    contentResolver.takePersistableUriPermission(
                        uri,
                        if (takeFlags != 0) takeFlags else (
                            Intent.FLAG_GRANT_READ_URI_PERMISSION or Intent.FLAG_GRANT_WRITE_URI_PERMISSION
                        ),
                    )
                    res?.success(uri.toString())
                } catch (_: Exception) {
                    res?.success(uri.toString())
                }
            }
            REQ_SCAN_QR -> {
                val res = pendingQrResult
                pendingQrResult = null
                if (resultCode != Activity.RESULT_OK) {
                    res?.success(null)
                } else {
                    res?.success(data?.getStringExtra(QrScannerActivity.EXTRA_QR_RESULT))
                }
            }
        }
    }
}
