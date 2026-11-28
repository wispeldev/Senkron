package com.senkron.app.sync

import android.content.Context
import android.os.Build
import java.util.UUID

class DeviceIdentity(context: Context) {
    private val prefs = context.getSharedPreferences(PREFS_NAME, Context.MODE_PRIVATE)

    val deviceId: String by lazy {
        val existing = prefs.getString(KEY_DEVICE_ID, null)
        if (!existing.isNullOrBlank()) {
            existing
        } else {
            val created = UUID.randomUUID().toString()
            prefs.edit().putString(KEY_DEVICE_ID, created).apply()
            created
        }
    }

    val deviceName: String by lazy {
        val model = Build.MODEL?.trim().orEmpty()
        val manufacturer = Build.MANUFACTURER?.trim().orEmpty()
        when {
            model.isNotEmpty() && manufacturer.isNotEmpty() &&
                !model.startsWith(manufacturer, ignoreCase = true) -> "$manufacturer $model"
            model.isNotEmpty() -> model
            else -> "Android Cihaz"
        }
    }

    fun getSavedManualIp(): String? {
        return prefs.getString(KEY_MANUAL_IP, null)?.trim()?.takeIf { it.isNotEmpty() }
    }

    fun saveManualIp(ip: String?) {
        val clean = ip?.trim().orEmpty()
        prefs.edit().apply {
            if (clean.isEmpty()) remove(KEY_MANUAL_IP) else putString(KEY_MANUAL_IP, clean)
        }.apply()
    }

    companion object {
        private const val PREFS_NAME = "senkron_prefs"
        private const val KEY_DEVICE_ID = "device_id"
        private const val KEY_MANUAL_IP = "manual_ip"
    }
}
