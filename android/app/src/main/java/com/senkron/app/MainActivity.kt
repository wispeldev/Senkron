package com.senkron.app

import android.content.Intent
import android.os.Bundle
import androidx.activity.ComponentActivity
import androidx.activity.compose.setContent
import androidx.activity.enableEdgeToEdge
import androidx.activity.viewModels
import androidx.compose.runtime.CompositionLocalProvider
import androidx.compose.runtime.collectAsState
import androidx.compose.runtime.getValue
import com.senkron.app.sync.SenkronForegroundService
import com.senkron.app.ui.AppI18n
import com.senkron.app.ui.LocalAppLang
import com.senkron.app.ui.SenkronAppScreen
import com.senkron.app.ui.SenkronViewModel
import com.senkron.app.ui.theme.SenkronTheme

class MainActivity : ComponentActivity() {

    private val viewModel: SenkronViewModel by viewModels()

    override fun onCreate(savedInstanceState: Bundle?) {
        super.onCreate(savedInstanceState)
        AppI18n.init(this, intent?.getStringExtra("lang"))
        enableEdgeToEdge()
        SenkronForegroundService.startService(this)
        setContent {
            val appLang by AppI18n.lang.collectAsState()
            CompositionLocalProvider(LocalAppLang provides appLang) {
                SenkronTheme {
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
