package com.adyr27.renewpane

import android.app.Activity
import android.content.Intent
import android.graphics.Color
import android.os.Bundle
import android.view.Gravity
import android.view.ViewGroup
import android.widget.Button
import android.widget.FrameLayout
import android.widget.TextView
import androidx.activity.ComponentActivity
import androidx.camera.core.CameraSelector
import androidx.camera.core.ImageAnalysis
import androidx.camera.core.ImageProxy
import androidx.camera.core.Preview
import androidx.camera.lifecycle.ProcessCameraProvider
import androidx.camera.view.PreviewView
import androidx.core.content.ContextCompat
import com.google.zxing.BarcodeFormat
import com.google.zxing.BinaryBitmap
import com.google.zxing.DecodeHintType
import com.google.zxing.PlanarYUVLuminanceSource
import com.google.zxing.common.HybridBinarizer
import com.google.zxing.qrcode.QRCodeReader
import java.util.concurrent.Executors
import java.util.concurrent.atomic.AtomicBoolean

/**
 * 100% FOSS QR scanner using Apache-2.0 AndroidX CameraX + pure-Java ZXing Core.
 * Zero Google Play Services, zero MLKit, zero Firebase.
 */
class QrScannerActivity : ComponentActivity() {
    companion object {
        const val EXTRA_QR_RESULT = "qr_result"
    }

    private lateinit var previewView: PreviewView
    private val cameraExecutor = Executors.newSingleThreadExecutor()
    private val decoded = AtomicBoolean(false)
    private val reader = QRCodeReader()
    private val hints = mapOf(
        DecodeHintType.POSSIBLE_FORMATS to listOf(BarcodeFormat.QR_CODE),
    )

    override fun onCreate(savedInstanceState: Bundle?) {
        super.onCreate(savedInstanceState)

        val root = FrameLayout(this).apply {
            setBackgroundColor(Color.parseColor("#141312"))
        }

        previewView = PreviewView(this).apply {
            layoutParams = FrameLayout.LayoutParams(
                ViewGroup.LayoutParams.MATCH_PARENT,
                ViewGroup.LayoutParams.MATCH_PARENT,
            )
        }
        root.addView(previewView)

        val hint = TextView(this).apply {
            text = "Point at the Renewpane Wi-Fi sync QR code"
            setTextColor(Color.parseColor("#F3F1EC"))
            textSize = 15f
            gravity = Gravity.CENTER
            setBackgroundColor(Color.parseColor("#AA141312"))
            setPadding(36, 24, 36, 24)
            layoutParams = FrameLayout.LayoutParams(
                ViewGroup.LayoutParams.MATCH_PARENT,
                ViewGroup.LayoutParams.WRAP_CONTENT,
                Gravity.TOP,
            ).apply {
                topMargin = 96
            }
        }
        root.addView(hint)

        val cancelBtn = Button(this).apply {
            text = "Cancel"
            setTextColor(Color.parseColor("#F3F1EC"))
            setBackgroundColor(Color.parseColor("#CC2E2C29"))
            setPadding(48, 24, 48, 24)
            layoutParams = FrameLayout.LayoutParams(
                ViewGroup.LayoutParams.WRAP_CONTENT,
                ViewGroup.LayoutParams.WRAP_CONTENT,
                Gravity.BOTTOM or Gravity.CENTER_HORIZONTAL,
            ).apply {
                bottomMargin = 96
            }
            setOnClickListener {
                setResult(Activity.RESULT_CANCELED)
                finish()
            }
        }
        root.addView(cancelBtn)

        setContentView(root)
        startCamera()
    }

    private fun startCamera() {
        val future = ProcessCameraProvider.getInstance(this)
        future.addListener({
            try {
                val provider = future.get()
                val preview = Preview.Builder().build().also {
                    it.setSurfaceProvider(previewView.surfaceProvider)
                }
                val analysis = ImageAnalysis.Builder()
                    .setBackpressureStrategy(ImageAnalysis.STRATEGY_KEEP_ONLY_LATEST)
                    .build()
                analysis.setAnalyzer(cameraExecutor) { image -> analyzeFrame(image) }

                provider.unbindAll()
                provider.bindToLifecycle(
                    this,
                    CameraSelector.DEFAULT_BACK_CAMERA,
                    preview,
                    analysis,
                )
            } catch (_: Exception) {
                setResult(Activity.RESULT_CANCELED)
                finish()
            }
        }, ContextCompat.getMainExecutor(this))
    }

    private fun analyzeFrame(image: ImageProxy) {
        try {
            if (decoded.get()) return
            val yPlane = image.planes.firstOrNull() ?: return
            val buf = yPlane.buffer
            val data = ByteArray(buf.remaining())
            buf.get(data)

            val width = image.width
            val height = image.height
            val rowStride = yPlane.rowStride

            val luminance = if (rowStride == width) {
                data
            } else {
                val packed = ByteArray(width * height)
                for (row in 0 until height) {
                    val srcPos = row * rowStride
                    val dstPos = row * width
                    if (srcPos + width <= data.size) {
                        System.arraycopy(data, srcPos, packed, dstPos, width)
                    }
                }
                packed
            }

            val source = PlanarYUVLuminanceSource(
                luminance,
                width,
                height,
                0,
                0,
                width,
                height,
                false,
            )
            val bitmap = BinaryBitmap(HybridBinarizer(source))
            val result = reader.decode(bitmap, hints)
            val text = result.text?.trim()
            if (!text.isNullOrEmpty() && decoded.compareAndSet(false, true)) {
                runOnUiThread {
                    val out = Intent().apply {
                        putExtra(EXTRA_QR_RESULT, text)
                    }
                    setResult(Activity.RESULT_OK, out)
                    finish()
                }
            }
        } catch (_: Exception) {
            // No QR code in this frame — keep scanning silently.
        } finally {
            reader.reset()
            image.close()
        }
    }

    override fun onDestroy() {
        cameraExecutor.shutdown()
        super.onDestroy()
    }
}
