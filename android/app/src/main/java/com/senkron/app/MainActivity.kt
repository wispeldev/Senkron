package com.senkron.app

import android.content.Intent
import android.graphics.Color as AndroidColor
import android.os.Bundle
import androidx.activity.ComponentActivity
import androidx.activity.SystemBarStyle
import androidx.activity.compose.setContent
import androidx.activity.enableEdgeToEdge
import androidx.activity.viewModels
import androidx.compose.runtime.CompositionLocalProvider
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.collectAsState
import androidx.compose.runtime.getValue
import com.senkron.app.sync.SenkronForegroundService
import com.senkron.app.ui.AppI18n
import com.senkron.app.ui.LocalAppLang
import com.senkron.app.ui.SenkronAppScreen
import com.senkron.app.ui.SenkronViewModel
import com.senkron.app.ui.theme.AppTheme
import com.senkron.app.ui.theme.AppThemeMode
import com.senkron.app.ui.theme.SenkronTheme

class MainActivity : ComponentActivity() {

    private val viewModel: SenkronViewModel by viewModels()

    override fun onCreate(savedInstanceState: Bundle?) {
        super.onCreate(savedInstanceState)
        AppI18n.init(this, intent?.getStringExtra("lang"))
        AppTheme.init(this, intent?.getStringExtra("theme"))
        enableEdgeToEdge(
            statusBarStyle = SystemBarStyle.dark(AndroidColor.TRANSPARENT),
            navigationBarStyle = SystemBarStyle.dark(AndroidColor.TRANSPARENT),
        )
        SenkronForegroundService.startService(this)
        setContent {
            val appLang by AppI18n.lang.collectAsState()
            val themeMode by AppTheme.mode.collectAsState()
            val isDark = themeMode == AppThemeMode.DARK

            LaunchedEffect(isDark) {
                val barStyle = if (isDark) {
                    SystemBarStyle.dark(AndroidColor.TRANSPARENT)
                } else {
                    SystemBarStyle.light(AndroidColor.TRANSPARENT, AndroidColor.TRANSPARENT)
                }
                enableEdgeToEdge(
                    statusBarStyle = barStyle,
                    navigationBarStyle = barStyle,
                )
            }

            CompositionLocalProvider(LocalAppLang provides appLang) {
                SenkronTheme(darkTheme = isDark) {
                    SenkronAppScreen(viewModel = viewModel)
                }
            }
        }
    }

    override fun onNewIntent(intent: Intent) {
        super.onNewIntent(intent)
        setIntent(intent)
        intent.getStringExtra("lang")?.let { code ->
            AppI18n.init(this, code)
        }
        intent.getStringExtra("theme")?.let { code ->
            AppTheme.init(this, code)
        }
    }

    override fun onStart() {
        super.onStart()
        SenkronForegroundService.setAppForeground(true)
        SenkronForegroundService.startService(this)
        viewModel.onAppStart()
    }

    override fun onWindowFocusChanged(hasFocus: Boolean) {
        super.onWindowFocusChanged(hasFocus)
        if (hasFocus) {
            viewModel.onWindowFocusGained()
        }
    }

    override fun onStop() {
        super.onStop()
        SenkronForegroundService.setAppForeground(false)
        viewModel.onAppStop()
    }
}
