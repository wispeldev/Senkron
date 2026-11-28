package com.senkron.app.ui

import android.content.Context
import androidx.compose.runtime.Composable
import androidx.compose.runtime.staticCompositionLocalOf
import kotlinx.coroutines.flow.MutableStateFlow
import kotlinx.coroutines.flow.StateFlow
import kotlinx.coroutines.flow.asStateFlow
import java.util.Locale

enum class AppLang(val code: String, val shortLabel: String) {
    TR("tr", "TR"),
    EN("en", "EN"),
    ;

    fun toggled(): AppLang = if (this == TR) EN else TR

    companion object {
        fun fromCode(raw: String?): AppLang? = when (raw?.trim()?.lowercase(Locale.ROOT)) {
            "tr", "tr-tr", "turkish" -> TR
            "en", "en-us", "en-gb", "english" -> EN
            else -> null
        }

        fun systemDefault(): AppLang =
            if (Locale.getDefault().language.equals("tr", ignoreCase = true)) TR else EN
    }
}

object AppI18n {
    private const val PREFS_NAME = "senkron_i18n_prefs"
    private const val KEY_LANG = "app_lang"

    private val _lang = MutableStateFlow(AppLang.systemDefault())
    val lang: StateFlow<AppLang> = _lang.asStateFlow()

    val current: AppLang
        get() = _lang.value

    fun init(context: Context, overrideCode: String? = null) {
        val prefs = context.applicationContext.getSharedPreferences(PREFS_NAME, Context.MODE_PRIVATE)
        val override = AppLang.fromCode(overrideCode)
        if (override != null) {
            _lang.value = override
            prefs.edit().putString(KEY_LANG, override.code).apply()
            return
        }
        val saved = AppLang.fromCode(prefs.getString(KEY_LANG, null))
        _lang.value = saved ?: AppLang.systemDefault()
    }

    fun setLanguage(context: Context, newLang: AppLang) {
        _lang.value = newLang
        val prefs = context.applicationContext.getSharedPreferences(PREFS_NAME, Context.MODE_PRIVATE)
        prefs.edit().putString(KEY_LANG, newLang.code).apply()
    }

    fun toggle(context: Context) {
        setLanguage(context, _lang.value.toggled())
    }
}

val LocalAppLang = staticCompositionLocalOf { AppLang.TR }

@Composable
fun s(tr: String, en: String): String =
    if (LocalAppLang.current == AppLang.EN) en else tr

fun s(lang: AppLang, tr: String, en: String): String =
    if (lang == AppLang.EN) en else tr

fun sNow(tr: String, en: String): String =
    if (AppI18n.current == AppLang.EN) en else tr
