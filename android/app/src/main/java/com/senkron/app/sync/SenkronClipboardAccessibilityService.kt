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
import android.util.Log
import android.view.WindowManager
import android.view.accessibility.AccessibilityEvent
import android.view.accessibility.AccessibilityNodeInfo
import android.view.accessibility.AccessibilityWindowInfo
import com.senkron.app.SenkronApplication
import java.lang.ref.WeakReference
import java.util.Locale

class SenkronClipboardAccessibilityService : AccessibilityService() {

    private val mainHandler = Handler(Looper.getMainLooper())
    private var lastSelectionTriggerElapsedMs = 0L
    private var lastStrongTriggerElapsedMs = 0L
    private var lastSpeculativeTriggerElapsedMs = 0L
    private var lastImeProbeElapsedMs = 0L
    private var lastLongClickElapsedMs = 0L
    private var lastWindowCloseTriggerElapsedMs = 0L
    private var lastForegroundPkg: String? = null
    private var prevAppWindowIds: Set<Int> = emptySet()
    private var prevImeVisible = false
    private var pendingProbeOnImeClose = false
    private var hadNonEmptySelection = false
    private var pendingCueRunnable: Runnable? = null
    private var pendingFollowupRunnable: Runnable? = null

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
        pendingFollowupRunnable?.let { mainHandler.removeCallbacks(it) }
        pendingFollowupRunnable = null
        return super.onUnbind(intent)
    }

    override fun onDestroy() {
        if (instanceRef?.get() === this) {
            instanceRef = null
        }
        ScreenDimController.clear()
        pendingCueRunnable?.let { mainHandler.removeCallbacks(it) }
        pendingCueRunnable = null
        pendingFollowupRunnable?.let { mainHandler.removeCallbacks(it) }
        pendingFollowupRunnable = null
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

        // Global Display-0 window-stack watcher: catches Share BottomSheets, context menus,
        // and copy popups closing even inside Xiaomi Dual Apps (user 999) whose in-window
        // click events are never forwarded to user 0 accessibility services.
        if (eventType == AccessibilityEvent.TYPE_WINDOWS_CHANGED) {
            handleWindowsChanged(engine)
            return
        }

        val now = SystemClock.elapsedRealtime()
        var shouldProbe = false
        var strongCue = false
        var probeReason = ""

        @SuppressLint("SwitchIntDef")
        when (eventType) {
            AccessibilityEvent.TYPE_VIEW_LONG_CLICKED -> {
                // Arm a 12-second window: after long-pressing a message/link in SMS, WhatsApp,
                // Chrome, etc., the very next tap (even on an icon-only toolbar button with no
                // text or contentDescription) will trigger a zero-toast timestamp check.
                lastLongClickElapsedMs = now
                return
            }

            AccessibilityEvent.TYPE_VIEW_TEXT_SELECTION_CHANGED -> {
                val from = event.fromIndex
                val to = event.toIndex
                if (from >= 0 && to > from) {
                    hadNonEmptySelection = true
                } else if (hadNonEmptySelection && from >= 0 && from == to) {
                    hadNonEmptySelection = false
                    shouldProbe = true
                    probeReason = "selection_collapsed"
                }
            }

            AccessibilityEvent.TYPE_VIEW_CLICKED -> {
                val src = safeEventSource(event)
                val cueBuilder = StringBuilder()
                appendEventText(event, cueBuilder)
                if (src != null) {
                    collectSubtreeCues(src, cueBuilder, maxDepth = 4, budget = intArrayOf(24))
                    val parent = try {
                        src.parent
                    } catch (_: Exception) {
                        null
                    }
                    if (parent != null) {
                        parent.contentDescription?.let { cueBuilder.append(it).append(' ') }
                        parent.text?.let { cueBuilder.append(it).append(' ') }
                        try {
                            parent.viewIdResourceName?.let { cueBuilder.append(it).append(' ') }
                        } catch (_: Exception) {
                        }
                    }
                }
                val lowerCue = cueBuilder.toString().lowercase(Locale.ROOT)
                if (lowerCue.contains("senkron")) return
                if (hasCopyCue(lowerCue)) {
                    hadNonEmptySelection = false
                    lastLongClickElapsedMs = 0L
                    shouldProbe = true
                    strongCue = true
                    probeReason = "click_copy_cue"
                } else if (hadNonEmptySelection) {
                    // User had active text selection and tapped a button (e.g. FloatingToolbar Copy).
                    // Consume once so subsequent taps don't re-probe.
                    hadNonEmptySelection = false
                    shouldProbe = true
                    probeReason = "click_after_selection"
                } else if (now - lastLongClickElapsedMs < 10_000L && !isImeVisible()) {
                    // User recently long-pressed (e.g. SMS message bubble -> icon-only copy button).
                    // Consume once so subsequent taps don't re-probe.
                    lastLongClickElapsedMs = 0L
                    shouldProbe = true
                    probeReason = "click_after_long_press"
                } else if (!isImeVisible() && isActionOrMenuNode(event, src)) {
                    // Tapped a toolbar/menu/chip/link-action button while keyboard is closed.
                    shouldProbe = true
                    probeReason = "click_action_node"
                }
            }

            AccessibilityEvent.TYPE_NOTIFICATION_STATE_CHANGED,
            AccessibilityEvent.TYPE_ANNOUNCEMENT,
            AccessibilityEvent.TYPE_WINDOW_STATE_CHANGED -> {
                val cueBuilder = StringBuilder()
                appendEventText(event, cueBuilder)
                val src = safeEventSource(event)
                if (src != null) {
                    collectSubtreeCues(src, cueBuilder, maxDepth = 3, budget = intArrayOf(16))
                }
                val lowerCue = cueBuilder.toString().lowercase(Locale.ROOT)
                // Never react to Android's own "Senkron, panonuzdakini yapıştırdı" toast
                if (lowerCue.contains("senkron")) return
                if (hasCopyConfirmationCue(lowerCue) || (eventType != AccessibilityEvent.TYPE_WINDOW_STATE_CHANGED && hasCopyCue(lowerCue))) {
                    shouldProbe = true
                    strongCue = true
                    probeReason = "confirmation_cue"
                } else if (eventType != AccessibilityEvent.TYPE_WINDOW_STATE_CHANGED &&
                    cueBuilder.isNotEmpty() &&
                    !isImeVisible()
                ) {
                    // Toast or accessibility announcement while keyboard is closed.
                    shouldProbe = true
                    probeReason = "toast_or_announcement"
                } else if (eventType == AccessibilityEvent.TYPE_WINDOW_STATE_CHANGED && !pkg.isNullOrBlank()) {
                    val prevPkg = lastForegroundPkg
                    lastForegroundPkg = pkg
                    if (prevPkg != null && prevPkg != pkg && !isImeVisible()) {
                        shouldProbe = true
                        probeReason = "app_switch:$prevPkg->$pkg"
                    }
                }
            }

            AccessibilityEvent.TYPE_WINDOW_CONTENT_CHANGED -> {
                // Fast check for Android 13+ SystemUI clipboard chip AND in-app copy snackbars
                // (e.g. X/Twitter "Bağlantı panoya kopyalandı", Chrome/WhatsApp "Copied to clipboard").
                val cueBuilder = StringBuilder()
                appendEventText(event, cueBuilder)
                val isSystemClip = lowerPkg == "com.android.systemui" || lowerPkg.contains("clipboard")
                if (cueBuilder.isEmpty() || isSystemClip) {
                    val src = safeEventSource(event)
                    if (src != null) {
                        collectSubtreeCues(
                            src,
                            cueBuilder,
                            maxDepth = if (isSystemClip) 3 else 2,
                            budget = intArrayOf(if (isSystemClip) 16 else 8),
                        )
                    }
                }
                if (cueBuilder.isNotEmpty()) {
                    val lowerCue = cueBuilder.toString().lowercase(Locale.ROOT)
                    if (lowerCue.contains("senkron")) return
                    if (hasCopyConfirmationCue(lowerCue) || (isSystemClip && hasCopyCue(lowerCue))) {
                        shouldProbe = true
                        strongCue = true
                        probeReason = "content_copy_cue"
                    }
                }
            }
        }

        if (!shouldProbe) return

        if (strongCue) {
            if (now - lastStrongTriggerElapsedMs < 350L) return
            lastStrongTriggerElapsedMs = now
        } else if (probeReason == "selection_collapsed") {
            if (now - lastSelectionTriggerElapsedMs < 500L) return
            lastSelectionTriggerElapsedMs = now
        } else {
            if (now - lastSpeculativeTriggerElapsedMs < 650L) return
            lastSpeculativeTriggerElapsedMs = now
        }

        Log.d(TAG, "trigger probe reason=$probeReason strong=$strongCue pkg=$pkg")
        scheduleProbe(engine, strongCue = strongCue)
    }

    private fun scheduleProbe(engine: LanSyncEngine, strongCue: Boolean) {
        val imeOpen = isImeVisible()
        if (imeOpen) {
            // On Android 12–15 / Xiaomi HyperOS, focusing a 1x1 overlay while the soft keyboard
            // is open causes InputMethodManagerService to hide and re-show the keyboard.
            // Never steal focus for speculative cues while typing: defer until the IME closes.
            if (!strongCue) {
                pendingProbeOnImeClose = true
                return
            }
            val now = SystemClock.elapsedRealtime()
            if (now - lastImeProbeElapsedMs < 3000L) {
                pendingProbeOnImeClose = true
                return
            }
            lastImeProbeElapsedMs = now
        }

        pendingCueRunnable?.let { mainHandler.removeCallbacks(it) }
        pendingFollowupRunnable?.let { mainHandler.removeCallbacks(it) }

        val firstDelay = if (strongCue) 140L else 180L
        val runnable = Runnable {
            engine.handleBackgroundClipboardCue(
                allowSilentOverlayFallback = true,
                retryIfUnchanged = strongCue && !imeOpen,
            )
        }
        pendingCueRunnable = runnable
        mainHandler.postDelayed(runnable, firstDelay)

        // Only schedule a follow-up probe for strong copy cues when the keyboard is closed,
        // so typing sessions can never experience repeated focus/IME bounces.
        if (strongCue && !imeOpen) {
            val followup = Runnable {
                engine.handleBackgroundClipboardCue(
                    allowSilentOverlayFallback = true,
                    retryIfUnchanged = false,
                )
            }
            pendingFollowupRunnable = followup
            mainHandler.postDelayed(followup, 650L)
        }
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

    private fun handleWindowsChanged(engine: LanSyncEngine) {
        val now = SystemClock.elapsedRealtime()
        val currentWindows = try {
            windows
        } catch (_: Exception) {
            return
        }

        var ownAppVisible = false
        var imeNowVisible = false
        val currentAppIds = HashSet<Int>(currentWindows.size)
        for (w in currentWindows) {
            if (w.type == AccessibilityWindowInfo.TYPE_INPUT_METHOD) {
                imeNowVisible = true
                continue
            }
            if (w.type != AccessibilityWindowInfo.TYPE_APPLICATION) continue
            val rootPkg = try {
                w.root?.packageName?.toString()
            } catch (_: Exception) {
                null
            }
            if (rootPkg == packageName) {
                ownAppVisible = true
                continue
            }
            currentAppIds.add(w.id)
        }

        val wasImeVisible = prevImeVisible
        prevImeVisible = imeNowVisible

        val previousAppIds = prevAppWindowIds
        prevAppWindowIds = currentAppIds

        // Never react to our own 1x1 ClipboardOverlayReader window opening/closing
        if (ClipboardOverlayReader.isCurrentlyProbing() ||
            now - ClipboardOverlayReader.lastProbeFinishedElapsedMs < 2500L
        ) {
            return
        }

        if (ownAppVisible || currentAppIds.isEmpty()) {
            return
        }

        // Flush any clipboard probe that was deferred while the user's keyboard was open.
        if (wasImeVisible && !imeNowVisible && pendingProbeOnImeClose) {
            pendingProbeOnImeClose = false
            Log.d(TAG, "trigger probe reason=deferred_on_ime_close")
            scheduleProbe(engine, strongCue = false)
            return
        }

        if (previousAppIds.size < 2) {
            return
        }

        // Trigger ONLY when an overlay/dialog/sheet/floating-toolbar TYPE_APPLICATION window closed
        // while at least one underlying app window stayed open (e.g. X Dual App Share BottomSheet,
        // SMS popup menu, EditText FloatingToolbar).
        val closedOverlay = previousAppIds.any { it !in currentAppIds } &&
            currentAppIds.any { it in previousAppIds } &&
            currentAppIds.size < previousAppIds.size

        if (closedOverlay) {
            if (imeNowVisible) {
                // Defer while keyboard is open so closing a suggestion/popup never bounces IME.
                pendingProbeOnImeClose = true
                return
            }
            if (now - lastWindowCloseTriggerElapsedMs < 1200L) return
            lastWindowCloseTriggerElapsedMs = now
            Log.d(TAG, "trigger probe reason=windows_changed closedOverlay=true")
            scheduleProbe(engine, strongCue = true)
        }
    }

    private fun isImeVisible(): Boolean {
        return try {
            windows.any { it.type == AccessibilityWindowInfo.TYPE_INPUT_METHOD }
        } catch (_: Exception) {
            false
        }
    }

    private fun isActionOrMenuNode(event: AccessibilityEvent, src: AccessibilityNodeInfo?): Boolean {
        val sb = StringBuilder()
        event.className?.let { sb.append(it).append(' ') }
        if (src != null) {
            src.className?.let { sb.append(it).append(' ') }
            try {
                src.viewIdResourceName?.let { sb.append(it).append(' ') }
            } catch (_: Exception) {
            }
            val parent = try {
                src.parent
            } catch (_: Exception) {
                null
            }
            if (parent != null) {
                parent.className?.let { sb.append(it).append(' ') }
                try {
                    parent.viewIdResourceName?.let { sb.append(it).append(' ') }
                } catch (_: Exception) {
                }
            }
        }
        val meta = sb.toString().lowercase(Locale.ROOT)
        return meta.contains("actionmenu") ||
            meta.contains("menuitem") ||
            meta.contains("toolbar") ||
            meta.contains("action_bar") ||
            meta.contains("actionbar") ||
            meta.contains("chip") ||
            meta.contains("copy") ||
            meta.contains("clip") ||
            meta.contains("share") ||
            meta.contains("dialog") ||
            meta.contains("sheet") ||
            meta.contains("popup") ||
            meta.contains("imagebutton") ||
            meta.contains("link") ||
            meta.contains("url")
    }

    private fun safeEventSource(event: AccessibilityEvent): AccessibilityNodeInfo? {
        return try {
            event.source
        } catch (_: Exception) {
            null
        }
    }

    private fun appendEventText(event: AccessibilityEvent, out: StringBuilder) {
        event.contentDescription?.let { out.append(it).append(' ') }
        for (t in event.text) {
            out.append(t).append(' ')
        }
    }

    private fun collectSubtreeCues(
        node: AccessibilityNodeInfo,
        out: StringBuilder,
        maxDepth: Int,
        budget: IntArray,
    ) {
        if (budget[0] <= 0) return
        budget[0]--
        node.contentDescription?.let { out.append(it).append(' ') }
        node.text?.let { out.append(it).append(' ') }
        try {
            node.viewIdResourceName?.let { out.append(it).append(' ') }
        } catch (_: Exception) {
        }
        if (maxDepth <= 0 || budget[0] <= 0) return
        val count = try {
            node.childCount
        } catch (_: Exception) {
            0
        }
        for (i in 0 until count) {
            if (budget[0] <= 0) break
            val child = try {
                node.getChild(i)
            } catch (_: Exception) {
                null
            } ?: continue
            collectSubtreeCues(child, out, maxDepth - 1, budget)
        }
    }

    private fun hasCopyCue(lowerText: String): Boolean {
        return lowerText.contains("kopya") ||
            lowerText.contains("copy") ||
            lowerText.contains("copied") ||
            lowerText.contains("kes") ||
            lowerText.contains("cut") ||
            lowerText.contains("pano") ||
            lowerText.contains("clip")
    }

    private fun hasCopyConfirmationCue(lowerText: String): Boolean {
        return lowerText.contains("kopyaland") ||
            lowerText.contains("panoya") ||
            lowerText.contains("copied") ||
            lowerText.contains("to clipboard")
    }

    companion object {
        private const val TAG = "SenkronClip"

        @Volatile
        private var instanceRef: WeakReference<SenkronClipboardAccessibilityService>? = null

        fun activeInstance(): SenkronClipboardAccessibilityService? = instanceRef?.get()
    }
}
