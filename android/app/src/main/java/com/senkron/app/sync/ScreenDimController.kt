package com.senkron.app.sync

import android.annotation.SuppressLint
import android.content.Context
import android.graphics.Color
import android.graphics.PixelFormat
import android.os.Handler
import android.os.Looper
import android.provider.Settings
import android.view.Gravity
import android.view.View
import android.view.WindowManager
import kotlinx.coroutines.flow.MutableStateFlow
import kotlinx.coroutines.flow.StateFlow
import kotlinx.coroutines.flow.asStateFlow

@SuppressLint("StaticFieldLeak")
object ScreenDimController {

    private const val DIM_WINDOW_BRIGHTNESS = 0.02f
    private const val DIM_OVERLAY_ALPHA = 238
    private const val TARGET_DIM_PERCENT = 5

    private val mainHandler: Handler by lazy { Handler(Looper.getMainLooper()) }
    private val _isDimmed = MutableStateFlow(false)
    val isDimmed: StateFlow<Boolean> = _isDimmed.asStateFlow()

    private var activeWindowManager: WindowManager? = null
    private var dimView: View? = null

    @Volatile
    private var savedAppContext: Context? = null

    @Volatile
    private var hasSavedSystemBrightness = false

    @Volatile
    private var savedBrightnessMode = Settings.System.SCREEN_BRIGHTNESS_MODE_AUTOMATIC

    @Volatile
    private var savedBrightnessValue = 128

    fun computePercentToSystemBrightness(percent: Int = TARGET_DIM_PERCENT): Int {
        return ((percent.coerceIn(1, 100) * 255) / 100).coerceIn(1, 255)
    }

    fun toggle(context: Context): Boolean {
        val next = !_isDimmed.value
        return setDimmed(context, next)
    }

    fun setDimmed(context: Context, enabled: Boolean): Boolean {
        val appContext = context.applicationContext
        savedAppContext = appContext
        if (!enabled) {
            restoreSystemBrightness(appContext)
            mainHandler.post { removeDimOverlay() }
            _isDimmed.value = false
            return true
        }

        val canWriteSettings = canWriteSystemSettings(appContext)
        val accessibility = SenkronClipboardAccessibilityService.activeInstance()
        val canOverlay = Settings.canDrawOverlays(appContext)
        if (!canWriteSettings && accessibility == null && !canOverlay) {
            _isDimmed.value = false
            return false
        }

        if (canWriteSettings) {
            applySystemBrightnessDim(appContext)
        }

        _isDimmed.value = true
        if (accessibility != null || canOverlay) {
            mainHandler.post {
                applyDimOverlay(appContext)
            }
        }
        return true
    }

    fun clear() {
        _isDimmed.value = false
        savedAppContext?.let { restoreSystemBrightness(it) }
        mainHandler.post {
            removeDimOverlay()
        }
    }

    fun canWriteSystemSettings(context: Context): Boolean {
        return try {
            Settings.System.canWrite(context.applicationContext)
        } catch (_: Exception) {
            false
        }
    }

    private fun applySystemBrightnessDim(appContext: Context) {
        try {
            val resolver = appContext.contentResolver
            if (!hasSavedSystemBrightness) {
                savedBrightnessMode = Settings.System.getInt(
                    resolver,
                    Settings.System.SCREEN_BRIGHTNESS_MODE,
                    Settings.System.SCREEN_BRIGHTNESS_MODE_AUTOMATIC,
                )
                savedBrightnessValue = Settings.System.getInt(
                    resolver,
                    Settings.System.SCREEN_BRIGHTNESS,
                    128,
                )
                hasSavedSystemBrightness = true
            }
            Settings.System.putInt(
                resolver,
                Settings.System.SCREEN_BRIGHTNESS_MODE,
                Settings.System.SCREEN_BRIGHTNESS_MODE_MANUAL,
            )
            Settings.System.putInt(
                resolver,
                Settings.System.SCREEN_BRIGHTNESS,
                computePercentToSystemBrightness(TARGET_DIM_PERCENT),
            )
        } catch (_: Exception) {
        }
    }

    private fun restoreSystemBrightness(appContext: Context) {
        if (!hasSavedSystemBrightness) return
        hasSavedSystemBrightness = false
        try {
            if (!Settings.System.canWrite(appContext)) return
            val resolver = appContext.contentResolver
            Settings.System.putInt(
                resolver,
                Settings.System.SCREEN_BRIGHTNESS,
                savedBrightnessValue.coerceIn(1, 255),
            )
            Settings.System.putInt(
                resolver,
                Settings.System.SCREEN_BRIGHTNESS_MODE,
                savedBrightnessMode,
            )
        } catch (_: Exception) {
        }
    }

    private fun applyDimOverlay(appContext: Context) {
        if (dimView != null) return

        val accessibility = SenkronClipboardAccessibilityService.activeInstance()
        val overlayContext: Context
        val overlayType: Int
        if (accessibility != null) {
            overlayContext = accessibility
            overlayType = WindowManager.LayoutParams.TYPE_ACCESSIBILITY_OVERLAY
        } else if (Settings.canDrawOverlays(appContext)) {
            overlayContext = appContext
            overlayType = WindowManager.LayoutParams.TYPE_APPLICATION_OVERLAY
        } else {
            return
        }

        val wm = overlayContext.getSystemService(Context.WINDOW_SERVICE) as? WindowManager ?: return

        val view = View(overlayContext).apply {
            setBackgroundColor(Color.argb(DIM_OVERLAY_ALPHA, 0, 0, 0))
        }
        val params = WindowManager.LayoutParams(
            WindowManager.LayoutParams.MATCH_PARENT,
            WindowManager.LayoutParams.MATCH_PARENT,
            overlayType,
            WindowManager.LayoutParams.FLAG_NOT_FOCUSABLE or
                WindowManager.LayoutParams.FLAG_NOT_TOUCHABLE or
                WindowManager.LayoutParams.FLAG_NOT_TOUCH_MODAL or
                WindowManager.LayoutParams.FLAG_LAYOUT_IN_SCREEN or
                WindowManager.LayoutParams.FLAG_LAYOUT_NO_LIMITS,
            PixelFormat.TRANSLUCENT,
        ).apply {
            gravity = Gravity.TOP or Gravity.START
            x = 0
            y = 0
            screenBrightness = DIM_WINDOW_BRIGHTNESS
            dimAmount = 0f
        }

        try {
            wm.addView(view, params)
            activeWindowManager = wm
            dimView = view
        } catch (_: Exception) {
            activeWindowManager = null
            dimView = null
        }
    }

    private fun removeDimOverlay() {
        val view = dimView
        val wm = activeWindowManager
        dimView = null
        activeWindowManager = null
        if (view != null && wm != null) {
            try {
                wm.removeViewImmediate(view)
            } catch (_: Exception) {
                try {
                    wm.removeView(view)
                } catch (_: Exception) {
                }
            }
        }
    }
}
