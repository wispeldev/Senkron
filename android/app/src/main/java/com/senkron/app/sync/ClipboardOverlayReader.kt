package com.senkron.app.sync

import android.content.Context
import android.graphics.PixelFormat
import android.os.Handler
import android.os.Looper
import android.os.SystemClock
import android.provider.Settings
import android.util.Log
import android.view.Gravity
import android.view.View
import android.view.WindowManager

class ClipboardOverlayReader(
    private val appContext: Context,
    private val mainHandler: Handler = Handler(Looper.getMainLooper()),
    private val onWindowFocused: () -> Boolean,
) {
    @Volatile
    private var busy = false

    fun probeClipboardInFocus(retryIfUnchanged: Boolean = true): Boolean {
        val accessibilityService = SenkronClipboardAccessibilityService.activeInstance()
        val overlayContext: Context
        val overlayType: Int

        // Prefer TYPE_APPLICATION_OVERLAY on Android 12+ because TYPE_ACCESSIBILITY_OVERLAY
        // cannot reliably acquire IME/window focus for ClipboardService reads.
        if (Settings.canDrawOverlays(appContext)) {
            overlayContext = appContext
            overlayType = WindowManager.LayoutParams.TYPE_APPLICATION_OVERLAY
        } else if (accessibilityService != null) {
            overlayContext = accessibilityService
            overlayType = WindowManager.LayoutParams.TYPE_ACCESSIBILITY_OVERLAY
        } else {
            Log.d(TAG, "probe skipped: no overlay permission and no accessibility service")
            return false
        }

        if (busy) return false
        busy = true
        probingNow = true

        mainHandler.post {
            val wm = overlayContext.getSystemService(Context.WINDOW_SERVICE) as? WindowManager
            if (wm == null) {
                probingNow = false
                lastProbeFinishedElapsedMs = SystemClock.elapsedRealtime()
                busy = false
                return@post
            }

            var removed = false
            var handledFocus = false
            lateinit var probeView: View

            val cleanup = {
                if (!removed) {
                    removed = true
                    try {
                        wm.removeViewImmediate(probeView)
                    } catch (_: Exception) {
                        try {
                            wm.removeView(probeView)
                        } catch (_: Exception) {
                        }
                    }
                    lastProbeFinishedElapsedMs = SystemClock.elapsedRealtime()
                    probingNow = false
                    busy = false
                }
            }

            probeView = object : View(overlayContext) {
                override fun onWindowFocusChanged(hasWindowFocus: Boolean) {
                    super.onWindowFocusChanged(hasWindowFocus)
                    if (hasWindowFocus && !handledFocus && !removed) {
                        handledFocus = true
                        var pushed = false
                        try {
                            pushed = onWindowFocused()
                        } catch (_: Exception) {
                        }
                        if (pushed || !retryIfUnchanged) {
                            mainHandler.post { cleanup() }
                        } else {
                            // Some apps (e.g. X/Chrome share sheets) commit setPrimaryClip slightly
                            // after the tap/dismiss animation; retry once while we still hold focus.
                            mainHandler.postDelayed({
                                if (!removed) {
                                    try {
                                        onWindowFocused()
                                    } catch (_: Exception) {
                                    } finally {
                                        cleanup()
                                    }
                                }
                            }, 160L)
                        }
                    }
                }
            }.apply {
                isFocusable = true
                isFocusableInTouchMode = true
            }

            // Do NOT set FLAG_NOT_FOCUSABLE or FLAG_ALT_FOCUSABLE_IM:
            // FLAG_ALT_FOCUSABLE_IM inverts focusability when no IME is open, preventing focus gain.
            val params = WindowManager.LayoutParams(
                1,
                1,
                overlayType,
                WindowManager.LayoutParams.FLAG_NOT_TOUCH_MODAL or
                    WindowManager.LayoutParams.FLAG_WATCH_OUTSIDE_TOUCH,
                PixelFormat.TRANSLUCENT,
            ).apply {
                gravity = Gravity.TOP or Gravity.START
                x = 0
                y = 0
                // Prevent WindowManagerService from hiding the soft keyboard (HIDE_UNSPECIFIED_WINDOW)
                // when this 1x1 probe window briefly takes focus while the user is typing.
                softInputMode = WindowManager.LayoutParams.SOFT_INPUT_STATE_UNCHANGED
                // Must be > 0f: Android 12+ WindowManager refuses focus for alpha == 0f windows
                alpha = 0.01f
            }

            try {
                wm.addView(probeView, params)
                probeView.requestFocus()
                mainHandler.postDelayed({ cleanup() }, if (retryIfUnchanged) 600L else 320L)
            } catch (e: Exception) {
                Log.w(TAG, "probe addView failed: ${e.message}")
                removed = true
                lastProbeFinishedElapsedMs = SystemClock.elapsedRealtime()
                probingNow = false
                busy = false
            }
        }
        return true
    }

    companion object {
        private const val TAG = "SenkronClip"

        @Volatile
        private var probingNow: Boolean = false

        @Volatile
        var lastProbeFinishedElapsedMs: Long = 0L
            private set

        fun isCurrentlyProbing(): Boolean = probingNow
    }
}
