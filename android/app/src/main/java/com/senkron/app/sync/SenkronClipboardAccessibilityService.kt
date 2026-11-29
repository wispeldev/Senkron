package com.senkron.app.sync

import android.accessibilityservice.AccessibilityService
import android.accessibilityservice.GestureDescription
import android.annotation.SuppressLint
import android.content.ClipData
import android.content.ClipboardManager
import android.content.Context
import android.content.Intent
import android.graphics.Path
import android.media.AudioManager
import android.os.Build
import android.os.Bundle
import android.os.Handler
import android.os.Looper
import android.os.PowerManager
import android.os.SystemClock
import android.util.DisplayMetrics
import android.view.WindowManager
import android.view.accessibility.AccessibilityEvent
import android.view.accessibility.AccessibilityNodeInfo
import com.senkron.app.SenkronApplication
import java.lang.ref.WeakReference
import java.util.Locale

class SenkronClipboardAccessibilityService : AccessibilityService() {

    private val mainHandler = Handler(Looper.getMainLooper())
    private var lastTriggerElapsedMs = 0L
    private var hadNonEmptySelection = false
    private var pendingCueRunnable: Runnable? = null

    override fun onServiceConnected() {
        super.onServiceConnected()
        instanceRef = WeakReference(this)
    }

    override fun onUnbind(intent: Intent?): Boolean {
        if (instanceRef?.get() === this) {
            instanceRef = null
        }
        ScreenDimController.clear()
        pendingCueRunnable?.let { mainHandler.removeCallbacks(it) }
        pendingCueRunnable = null
        return super.onUnbind(intent)
    }

    override fun onDestroy() {
        if (instanceRef?.get() === this) {
            instanceRef = null
        }
        ScreenDimController.clear()
        pendingCueRunnable?.let { mainHandler.removeCallbacks(it) }
        pendingCueRunnable = null
        super.onDestroy()
    }

    override fun onAccessibilityEvent(event: AccessibilityEvent?) {
        if (event == null) return
        val pkg = event.packageName?.toString()
        if (pkg == packageName) return
        val lowerPkg = pkg?.lowercase(Locale.ROOT).orEmpty()
        if (lowerPkg.contains("inputmethod") ||
            lowerPkg.contains("keyboard") ||
            lowerPkg.contains("gboard") ||
            lowerPkg.contains("swiftkey") ||
            lowerPkg.contains("latin")
        ) {
            return
        }

        val engine = (application as? SenkronApplication)?.syncEngine ?: return
        if (!engine.autoClipboardSync.value || !engine.sessionTrusted.value) return

        val eventType = event.eventType
        var shouldProbe = false

        @SuppressLint("SwitchIntDef")
        when (eventType) {
            AccessibilityEvent.TYPE_VIEW_TEXT_SELECTION_CHANGED -> {
                val from = event.fromIndex
                val to = event.toIndex
                if (from >= 0 && to > from) {
                    hadNonEmptySelection = true
                } else if (hadNonEmptySelection && from >= 0 && from == to) {
                    hadNonEmptySelection = false
                    shouldProbe = true
                }
            }

            AccessibilityEvent.TYPE_VIEW_CLICKED -> {
                val src = try {
                    event.source
                } catch (_: Exception) {
                    null
                }
                val parent = try {
                    src?.parent
                } catch (_: Exception) {
                    null
                }
                val eventCue = buildString {
                    event.contentDescription?.let { append(it).append(' ') }
                    for (t in event.text) {
                        append(t).append(' ')
                    }
                    src?.contentDescription?.let { append(it).append(' ') }
                    src?.text?.let { append(it).append(' ') }
                    parent?.contentDescription?.let { append(it).append(' ') }
                    parent?.text?.let { append(it).append(' ') }
                }.lowercase(Locale.ROOT)
                val resId = try {
                    src?.viewIdResourceName?.lowercase(Locale.ROOT).orEmpty()
                } catch (_: Exception) {
                    ""
                }
                if (hasCopyCue(eventCue) || resId.contains("copy") || resId.contains("cut")) {
                    hadNonEmptySelection = false
                    shouldProbe = true
                }
            }

            AccessibilityEvent.TYPE_NOTIFICATION_STATE_CHANGED,
            AccessibilityEvent.TYPE_WINDOW_STATE_CHANGED -> {
                val eventCue = buildString {
                    event.contentDescription?.let { append(it).append(' ') }
                    for (t in event.text) {
                        append(t).append(' ')
                    }
                }.lowercase(Locale.ROOT)
                if (hasCopyCue(eventCue)) {
                    shouldProbe = true
                }
            }

            AccessibilityEvent.TYPE_WINDOW_CONTENT_CHANGED -> {
                // Android 13+ SystemUI clipboard confirmation overlay ("Copied" / "Kopyalandı")
                if (lowerPkg == "com.android.systemui" || lowerPkg.contains("clipboard")) {
                    val src = try {
                        event.source
                    } catch (_: Exception) {
                        null
                    }
                    val eventCue = buildString {
                        event.contentDescription?.let { append(it).append(' ') }
                        for (t in event.text) {
                            append(t).append(' ')
                        }
                        src?.contentDescription?.let { append(it).append(' ') }
                        src?.text?.let { append(it).append(' ') }
                    }.lowercase(Locale.ROOT)
                    if (hasCopyCue(eventCue)) {
                        shouldProbe = true
                    }
                }
            }
        }

        if (!shouldProbe) return

        val now = SystemClock.elapsedRealtime()
        if (now - lastTriggerElapsedMs < 500L) return
        lastTriggerElapsedMs = now

        pendingCueRunnable?.let { mainHandler.removeCallbacks(it) }
        val runnable = Runnable {
            engine.handleBackgroundClipboardCue(allowSilentOverlayFallback = true)
        }
        pendingCueRunnable = runnable
        mainHandler.postDelayed(runnable, 150L)
    }

    override fun onInterrupt() = Unit

    fun executeRemoteInput(
        action: String,
        x: Float,
        y: Float,
        x2: Float,
        y2: Float,
        durationMs: Long,
        text: String,
    ) {
        mainHandler.post {
            when (action) {
                "tap" -> dispatchTap(x, y, 60L)
                "long_press" -> dispatchTap(x, y, durationMs.coerceIn(600L, 1200L))
                "swipe" -> dispatchSwipe(x, y, x2, y2, durationMs.coerceIn(80L, 1000L))
                "nav_back" -> performGlobalAction(GLOBAL_ACTION_BACK)
                "nav_home" -> performGlobalAction(GLOBAL_ACTION_HOME)
                "nav_recents" -> performGlobalAction(GLOBAL_ACTION_RECENTS)
                "vol_up" -> adjustMediaVolume(AudioManager.ADJUST_RAISE)
                "vol_down" -> adjustMediaVolume(AudioManager.ADJUST_LOWER)
                "screen_lock" -> {
                    if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.P) {
                        performGlobalAction(GLOBAL_ACTION_LOCK_SCREEN)
                    }
                }
                "screen_wake" -> wakeScreenBriefly()
                "power_menu" -> performGlobalAction(GLOBAL_ACTION_POWER_DIALOG)
                "screen_dim_toggle" -> ScreenDimController.toggle(applicationContext)
                "key_text" -> injectText(text)
            }
        }
    }

    private fun adjustMediaVolume(direction: Int) {
        try {
            val audioManager = getSystemService(Context.AUDIO_SERVICE) as? AudioManager ?: return
            audioManager.adjustStreamVolume(
                AudioManager.STREAM_MUSIC,
                direction,
                AudioManager.FLAG_SHOW_UI,
            )
        } catch (_: Exception) {
        }
    }

    @Suppress("DEPRECATION")
    private fun wakeScreenBriefly() {
        try {
            val powerManager = getSystemService(Context.POWER_SERVICE) as? PowerManager ?: return
            val wakeLock = powerManager.newWakeLock(
                PowerManager.SCREEN_BRIGHT_WAKE_LOCK or
                    PowerManager.ACQUIRE_CAUSES_WAKEUP or
                    PowerManager.ON_AFTER_RELEASE,
                "senkron:wake",
            )
            wakeLock.acquire(1500L)
        } catch (_: Exception) {
        }
    }

    private fun dispatchTap(xNorm: Float, yNorm: Float, pressMs: Long) {
        val (w, h) = screenDimensions()
        val px = (xNorm.coerceIn(0f, 1f) * w).coerceIn(1f, w - 1f)
        val py = (yNorm.coerceIn(0f, 1f) * h).coerceIn(1f, h - 1f)
        val path = Path().apply { moveTo(px, py) }
        val stroke = GestureDescription.StrokeDescription(path, 0L, pressMs)
        val gesture = GestureDescription.Builder().addStroke(stroke).build()
        dispatchGesture(gesture, null, null)
    }

    private fun dispatchSwipe(
        x1Norm: Float,
        y1Norm: Float,
        x2Norm: Float,
        y2Norm: Float,
        durationMs: Long,
    ) {
        val (w, h) = screenDimensions()
        val x1 = (x1Norm.coerceIn(0f, 1f) * w).coerceIn(1f, w - 1f)
        val y1 = (y1Norm.coerceIn(0f, 1f) * h).coerceIn(1f, h - 1f)
        val x2 = (x2Norm.coerceIn(0f, 1f) * w).coerceIn(1f, w - 1f)
        val y2 = (y2Norm.coerceIn(0f, 1f) * h).coerceIn(1f, h - 1f)
        val path = Path().apply {
            moveTo(x1, y1)
            lineTo(x2, y2)
        }
        val stroke = GestureDescription.StrokeDescription(path, 0L, durationMs)
        val gesture = GestureDescription.Builder().addStroke(stroke).build()
        dispatchGesture(gesture, null, null)
    }

    private fun injectText(text: String) {
        if (text.isEmpty()) return
        val focused = try {
            rootInActiveWindow?.findFocus(AccessibilityNodeInfo.FOCUS_INPUT)
        } catch (_: Exception) {
            null
        }
        if (focused != null) {
            val current = if (focused.isShowingHintText) {
                ""
            } else {
                focused.text?.toString().orEmpty()
            }
            val nextText = if (text == "\b") {
                if (current.isNotEmpty()) current.dropLast(1) else ""
            } else {
                current + text
            }
            val args = Bundle().apply {
                putCharSequence(AccessibilityNodeInfo.ACTION_ARGUMENT_SET_TEXT_CHARSEQUENCE, nextText)
            }
            if (focused.performAction(AccessibilityNodeInfo.ACTION_SET_TEXT, args)) {
                return
            }
            if (text != "\b") {
                val cm = getSystemService(Context.CLIPBOARD_SERVICE) as? ClipboardManager
                val engine = (application as? SenkronApplication)?.syncEngine
                engine?.markRemoteClipboardGuardForText(text)
                cm?.setPrimaryClip(ClipData.newPlainText("Senkron", text))
                focused.performAction(AccessibilityNodeInfo.ACTION_PASTE)
            }
        }
    }

    @Suppress("DEPRECATION")
    private fun screenDimensions(): Pair<Float, Float> {
        val wm = getSystemService(Context.WINDOW_SERVICE) as WindowManager
        return if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.R) {
            val b = wm.currentWindowMetrics.bounds
            b.width().toFloat().coerceAtLeast(1f) to b.height().toFloat().coerceAtLeast(1f)
        } else {
            val dm = DisplayMetrics()
            wm.defaultDisplay.getRealMetrics(dm)
            dm.widthPixels.toFloat().coerceAtLeast(1f) to dm.heightPixels.toFloat().coerceAtLeast(1f)
        }
    }

    private fun hasCopyCue(lowerText: String): Boolean {
        return lowerText.contains("kopya") ||
            lowerText.contains("copy") ||
            lowerText.contains("kes") ||
            lowerText.contains("cut") ||
            lowerText.contains("pano") ||
            lowerText.contains("clip")
    }

    companion object {
        @Volatile
        private var instanceRef: WeakReference<SenkronClipboardAccessibilityService>? = null

        fun activeInstance(): SenkronClipboardAccessibilityService? = instanceRef?.get()
    }
}
