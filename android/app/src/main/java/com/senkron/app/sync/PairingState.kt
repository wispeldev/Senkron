package com.senkron.app.sync

import android.os.SystemClock
import java.util.Locale

data class ActivePairChallenge(
    val challengeId: String,
    val deviceId: String,
    val deviceName: String,
    val platform: String,
    val options: List<Int>,
    val ttlMs: Long,
    val startedElapsedMs: Long,
    val expiresElapsedMs: Long,
    val submitting: Boolean = false,
) {
    fun remainingSeconds(nowElapsedMs: Long = SystemClock.elapsedRealtime()): Int {
        val remMs = (expiresElapsedMs - nowElapsedMs).coerceAtLeast(0L)
        return ((remMs + 999L) / 1000L).toInt()
    }

    fun progressFraction(nowElapsedMs: Long = SystemClock.elapsedRealtime()): Float {
        if (ttlMs <= 0L) return 0f
        val remMs = (expiresElapsedMs - nowElapsedMs).coerceIn(0L, ttlMs)
        return remMs.toFloat() / ttlMs.toFloat()
    }

    companion object {
        fun formatCountdown(seconds: Int): String {
            val clamped = seconds.coerceAtLeast(0)
            val m = clamped / 60
            val s = clamped % 60
            return String.format(Locale.ROOT, "%02d:%02d", m, s)
        }
    }
}
