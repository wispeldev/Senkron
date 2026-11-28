package com.senkron.app.sync

import android.app.Activity
import android.app.Notification
import android.app.NotificationChannel
import android.app.NotificationManager
import android.app.PendingIntent
import android.app.Service
import android.content.Context
import android.content.Intent
import android.content.pm.ServiceInfo
import android.os.Build
import android.os.IBinder
import androidx.core.app.NotificationCompat
import androidx.core.content.ContextCompat
import com.senkron.app.ClipboardShareActivity
import com.senkron.app.MainActivity
import com.senkron.app.R
import com.senkron.app.SenkronApplication
import com.senkron.app.model.ConnectionStatus
import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.Job
import kotlinx.coroutines.SupervisorJob
import kotlinx.coroutines.cancel
import kotlinx.coroutines.flow.combine
import kotlinx.coroutines.flow.distinctUntilChanged
import kotlinx.coroutines.launch

class SenkronForegroundService : Service() {

    private val serviceScope = CoroutineScope(SupervisorJob() + Dispatchers.Main.immediate)
    private var statusObserverJob: Job? = null

    @Volatile
    private var mediaProjectionElevated = false

    private val engine: LanSyncEngine
        get() = (application as SenkronApplication).syncEngine

    override fun onCreate() {
        super.onCreate()
        serviceRunning = true
        createNotificationChannel()
        startForegroundWithType(buildNotification("Bağlantı Aranıyor..."), includeMediaProjection = false)
        engine.start()
        observeConnectionStatus()
    }

    override fun onStartCommand(intent: Intent?, flags: Int, startId: Int): Int {
        when (intent?.action) {
            ACTION_START_PROJECTION -> {
                val resultCode = intent.getIntExtra(EXTRA_PROJECTION_RESULT_CODE, Activity.RESULT_CANCELED)
                val projectionData = if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.TIRAMISU) {
                    intent.getParcelableExtra(EXTRA_PROJECTION_DATA, Intent::class.java)
                } else {
                    @Suppress("DEPRECATION")
                    intent.getParcelableExtra(EXTRA_PROJECTION_DATA)
                }
                val fps = intent.getIntExtra(EXTRA_FPS, 60)
                val maxWidth = intent.getIntExtra(EXTRA_MAX_WIDTH, 900)
                val quality = intent.getIntExtra(EXTRA_QUALITY, 76)
                val codec = intent.getStringExtra(EXTRA_CODEC) ?: "h264"
                val bitrateKbps = intent.getIntExtra(EXTRA_BITRATE_KBPS, 7000)
                if (resultCode == Activity.RESULT_OK && projectionData != null) {
                    mediaProjectionElevated = true
                    startForegroundWithType(
                        buildNotification("Telefon ekranı paylaşılıyor..."),
                        includeMediaProjection = true,
                    )
                    engine.startPhoneScreenCaptureWithProjection(
                        resultCode = resultCode,
                        data = projectionData,
                        fps = fps,
                        maxWidth = maxWidth,
                        quality = quality,
                        codec = codec,
                        bitrateKbps = bitrateKbps,
                    )
                }
            }

            ACTION_DOWNGRADE_PROJECTION -> {
                if (mediaProjectionElevated) {
                    mediaProjectionElevated = false
                    startForegroundWithType(
                        buildNotification("Eşitleme Aktif"),
                        includeMediaProjection = false,
                    )
                }
            }

            ACTION_STOP_CAPTURE -> {
                engine.stopPhoneScreenShare()
            }
        }
        engine.start()
        return START_STICKY
    }

    override fun onTimeout(startId: Int, fgsType: Int) {
        // Android 15 (targetSdk=35) dataSync 6h FGS timeout: stop cleanly to prevent crash
        mediaProjectionElevated = false
        runCatching { engine.stopPhoneScreenShare() }
        runCatching { stopForeground(STOP_FOREGROUND_REMOVE) }
        stopSelf(startId)
    }

    override fun onDestroy() {
        serviceRunning = false
        statusObserverJob?.cancel()
        serviceScope.cancel()
        ScreenDimController.clear()
        super.onDestroy()
    }

    override fun onBind(intent: Intent?): IBinder? = null

    private fun observeConnectionStatus() {
        statusObserverJob?.cancel()
        statusObserverJob = serviceScope.launch {
            combine(
                combine(
                    engine.connectionStatus,
                    engine.connectionPath,
                    engine.sessionTrusted,
                ) { status, path, trusted -> Triple(status, path, trusted) },
                combine(
                    engine.connectedPeerName,
                    engine.rttMs,
                    engine.phoneScreenSharingActive,
                ) { peerName, rtt, sharing -> Triple(peerName, rtt, sharing) },
            ) { left, right ->
                val (status, path, trusted) = left
                val (peerName, rtt, sharing) = right
                val pathLabel = when (path) {
                    ConnectionPath.USB -> "USB Kablolu"
                    ConnectionPath.LAN -> "Ev Wi-Fi"
                    ConnectionPath.P2P -> "Uzaktan P2P"
                    ConnectionPath.BLUETOOTH -> "Bluetooth"
                    ConnectionPath.SEARCHING -> "Bağlı"
                }
                when {
                    sharing -> "Ekran Paylaşılıyor · $pathLabel · ${peerName ?: "Masaüstü"}"
                    status == ConnectionStatus.CONNECTED && trusted -> {
                        val name = peerName ?: "Masaüstü"
                        if (rtt != null) "$pathLabel · $rtt ms · $name" else "$pathLabel · $name"
                    }
                    status == ConnectionStatus.CONNECTING -> "Eşleşme / Bağlantı bekleniyor..."
                    else -> "Bağlantı Aranıyor... (Arka planda aktif)"
                }
            }.distinctUntilChanged().collect { summary ->
                val nm = getSystemService(Context.NOTIFICATION_SERVICE) as NotificationManager
                nm.notify(NOTIFICATION_ID, buildNotification(summary))
            }
        }
    }

    private fun startForegroundWithType(notification: Notification, includeMediaProjection: Boolean) {
        if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.Q) {
            val type = if (includeMediaProjection) {
                ServiceInfo.FOREGROUND_SERVICE_TYPE_DATA_SYNC or
                    ServiceInfo.FOREGROUND_SERVICE_TYPE_MEDIA_PROJECTION
            } else {
                ServiceInfo.FOREGROUND_SERVICE_TYPE_DATA_SYNC
            }
            startForeground(NOTIFICATION_ID, notification, type)
        } else {
            startForeground(NOTIFICATION_ID, notification)
        }
    }

    private fun createNotificationChannel() {
        val channel = NotificationChannel(
            CHANNEL_ID,
            "Senkron Eşitleme",
            NotificationManager.IMPORTANCE_LOW,
        ).apply {
            description = "Arka planda kesintisiz cihaz eşitlemeyi aktif tutar"
            setShowBadge(false)
        }
        val nm = getSystemService(Context.NOTIFICATION_SERVICE) as NotificationManager
        nm.createNotificationChannel(channel)
    }

    private fun buildNotification(statusText: String): Notification {
        val openAppIntent = Intent(this, MainActivity::class.java).apply {
            flags = Intent.FLAG_ACTIVITY_NEW_TASK or Intent.FLAG_ACTIVITY_SINGLE_TOP
        }
        val openPending = PendingIntent.getActivity(
            this,
            100,
            openAppIntent,
            PendingIntent.FLAG_UPDATE_CURRENT or PendingIntent.FLAG_IMMUTABLE,
        )

        val pushClipIntent = Intent(this, ClipboardShareActivity::class.java).apply {
            flags = Intent.FLAG_ACTIVITY_NEW_TASK or Intent.FLAG_ACTIVITY_CLEAR_TOP
        }
        val pushClipPending = PendingIntent.getActivity(
            this,
            101,
            pushClipIntent,
            PendingIntent.FLAG_UPDATE_CURRENT or PendingIntent.FLAG_IMMUTABLE,
        )

        val builder = NotificationCompat.Builder(this, CHANNEL_ID)
            .setSmallIcon(R.drawable.ic_launcher_foreground)
            .setContentTitle("Senkron")
            .setContentText(statusText)
            .setOngoing(true)
            .setOnlyAlertOnce(true)
            .setSilent(true)
            .setContentIntent(openPending)
            .addAction(0, "Panoyu PC'ye Gönder", pushClipPending)
        if (mediaProjectionElevated) {
            val stopCaptureIntent = Intent(this, SenkronForegroundService::class.java).apply {
                action = ACTION_STOP_CAPTURE
            }
            val stopCapturePending = PendingIntent.getService(
                this,
                102,
                stopCaptureIntent,
                PendingIntent.FLAG_UPDATE_CURRENT or PendingIntent.FLAG_IMMUTABLE,
            )
            builder.addAction(0, "Paylaşımı Durdur", stopCapturePending)
        }
        return builder.build()
    }

    companion object {
        private const val CHANNEL_ID = "senkron_sync_channel"
        private const val NOTIFICATION_ID = 45871
        @Volatile
        private var serviceRunning = false
        const val ACTION_START_PROJECTION = "com.senkron.app.action.START_PROJECTION"
        const val ACTION_DOWNGRADE_PROJECTION = "com.senkron.app.action.DOWNGRADE_PROJECTION"
        const val ACTION_STOP_CAPTURE = "com.senkron.app.action.STOP_CAPTURE"
        const val EXTRA_PROJECTION_RESULT_CODE = "projection_result_code"
        const val EXTRA_PROJECTION_DATA = "projection_data"
        const val EXTRA_FPS = "projection_fps"
        const val EXTRA_MAX_WIDTH = "projection_max_width"
        const val EXTRA_QUALITY = "projection_quality"
        const val EXTRA_CODEC = "projection_codec"
        const val EXTRA_BITRATE_KBPS = "projection_bitrate_kbps"

        fun startService(context: Context) {
            val intent = Intent(context, SenkronForegroundService::class.java)
            try {
                ContextCompat.startForegroundService(context, intent)
            } catch (_: Exception) {
            }
        }

        fun startMediaProjection(
            context: Context,
            resultCode: Int,
            data: Intent,
            fps: Int = 60,
            maxWidth: Int = 900,
            quality: Int = 76,
            codec: String = "h264",
            bitrateKbps: Int = 7000,
        ) {
            val intent = Intent(context, SenkronForegroundService::class.java).apply {
                action = ACTION_START_PROJECTION
                putExtra(EXTRA_PROJECTION_RESULT_CODE, resultCode)
                putExtra(EXTRA_PROJECTION_DATA, data)
                putExtra(EXTRA_FPS, fps)
                putExtra(EXTRA_MAX_WIDTH, maxWidth)
                putExtra(EXTRA_QUALITY, quality)
                putExtra(EXTRA_CODEC, codec)
                putExtra(EXTRA_BITRATE_KBPS, bitrateKbps)
            }
            try {
                ContextCompat.startForegroundService(context, intent)
            } catch (_: Exception) {
            }
        }

        fun downgradeFromMediaProjection(context: Context) {
            if (!serviceRunning) return
            val intent = Intent(context, SenkronForegroundService::class.java).apply {
                action = ACTION_DOWNGRADE_PROJECTION
            }
            try {
                context.startService(intent)
            } catch (_: Exception) {
            }
        }
    }
}
