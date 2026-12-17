package com.senkron.app.sync

import android.content.ClipData
import android.content.ClipboardManager
import android.content.ContentValues
import android.content.Context
import android.content.Intent
import android.database.ContentObserver
import android.graphics.Bitmap
import android.graphics.BitmapFactory
import android.net.Uri
import android.net.wifi.WifiManager
import android.os.Build
import android.os.Environment
import android.os.Handler
import android.os.Looper
import android.os.SystemClock
import android.provider.MediaStore
import android.util.Log
import android.view.Surface
import androidx.core.content.FileProvider
import com.senkron.app.model.ConnectionStatus
import com.senkron.app.model.DiscoveredPeer
import com.senkron.app.model.NoteCard
import com.senkron.app.model.NoteColor
import com.senkron.app.protocol.BinaryFileCodec
import com.senkron.app.protocol.ProtocolCodec
import com.senkron.app.protocol.ProtocolConstants
import com.senkron.app.protocol.ScreenFrameCodec
import com.senkron.app.protocol.ScreenStreamPreset
import com.senkron.app.protocol.UdpBeacon
import com.senkron.app.protocol.WsFrame
import kotlinx.coroutines.CompletableDeferred
import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.Job
import kotlinx.coroutines.SupervisorJob
import kotlinx.coroutines.channels.Channel
import kotlinx.coroutines.delay
import kotlinx.coroutines.flow.MutableSharedFlow
import kotlinx.coroutines.flow.MutableStateFlow
import kotlinx.coroutines.flow.SharedFlow
import kotlinx.coroutines.flow.StateFlow
import kotlinx.coroutines.flow.asSharedFlow
import kotlinx.coroutines.flow.asStateFlow
import kotlinx.coroutines.isActive
import kotlinx.coroutines.launch
import okhttp3.OkHttpClient
import okhttp3.Request
import okhttp3.Response
import okhttp3.WebSocket
import okhttp3.WebSocketListener
import okio.ByteString
import okio.ByteString.Companion.toByteString
import java.io.ByteArrayOutputStream
import java.io.File
import java.io.FileInputStream
import java.net.DatagramPacket
import java.net.DatagramSocket
import java.net.Inet4Address
import java.net.InetAddress
import java.net.InetSocketAddress
import java.net.NetworkInterface
import java.net.Socket
import java.util.Base64
import java.util.UUID
import java.util.concurrent.ConcurrentHashMap
import java.util.concurrent.TimeUnit
import java.util.concurrent.atomic.AtomicReference
import javax.net.SocketFactory

class LanSyncEngine(context: Context) {

    private val appContext = context.applicationContext
    private val prefs = appContext.getSharedPreferences(PREFS_NAME, Context.MODE_PRIVATE)
    private val mainHandler = Handler(Looper.getMainLooper())
    private val clipboardManager =
        appContext.getSystemService(Context.CLIPBOARD_SERVICE) as? ClipboardManager

    val identity = DeviceIdentity(appContext)
    val store = NoteStore(
        deviceId = identity.deviceId,
        storageFile = File(appContext.filesDir, "notes.json"),
    )
    val pairedStore = PairedDeviceStore(
        storageFile = File(appContext.filesDir, "paired_devices.json"),
    )
    val clipboardStore = ClipboardStore(
        storageFile = File(appContext.filesDir, "clipboard.json"),
        imagesDir = File(appContext.filesDir, "clipboard_images"),
    )

    private val scope = CoroutineScope(SupervisorJob() + Dispatchers.IO)

    private val wsLock = Any()
    private var activeUsbTransport: WsTransport? = null
    private var activeWsTransport: WsTransport? = null
    private var activeP2pTransport: P2pTransport? = null
    private var activeBtTransport: BtTransport? = null
    private var pairingTransport: SyncSessionTransport? = null
    private val drainingTransports = java.util.concurrent.CopyOnWriteArrayList<SyncSessionTransport>()
    @Volatile
    private var activeSocketConnected = false
    @Volatile
    private var sessionTrustedFlag = false

    private fun bestTrustedTransportLocked(): SyncSessionTransport? {
        return listOfNotNull(activeUsbTransport, activeWsTransport, activeP2pTransport, activeBtTransport)
            .filter { it.trusted }
            .maxByOrNull { it.connectionPath.priority }
    }

    private fun bestOpenTransportLocked(): SyncSessionTransport? {
        return listOfNotNull(activeUsbTransport, activeWsTransport, activeP2pTransport, activeBtTransport)
            .maxByOrNull { it.connectionPath.priority }
    }

    val audioPlayer = AudioStreamPlayer()

    val fileTransferManager = FileTransferManager(
        context = appContext,
        scope = scope,
        deviceId = identity.deviceId,
        deviceName = identity.deviceName,
        activeTrustedTransportProvider = {
            synchronized(wsLock) {
                if (activeSocketConnected && sessionTrustedFlag) {
                    bestTrustedTransportLocked()
                } else {
                    null
                }
            }
        },
    )

    private val _notes = MutableStateFlow(store.activeNotes())
    val notes: StateFlow<List<NoteCard>> = _notes.asStateFlow()

    private val _clipboardItems = MutableStateFlow(clipboardStore.listItems())
    val clipboardItems: StateFlow<List<ClipboardItem>> = _clipboardItems.asStateFlow()

    private val _autoClipboardSync = MutableStateFlow(prefs.getBoolean(KEY_AUTO_CLIPBOARD, true))
    val autoClipboardSync: StateFlow<Boolean> = _autoClipboardSync.asStateFlow()

    private val _connectionStatus = MutableStateFlow(ConnectionStatus.SEARCHING)
    val connectionStatus: StateFlow<ConnectionStatus> = _connectionStatus.asStateFlow()

    private val _connectionPath = MutableStateFlow(ConnectionPath.SEARCHING)
    val connectionPath: StateFlow<ConnectionPath> = _connectionPath.asStateFlow()

    val usbLinkState: StateFlow<UsbLinkState> = UsbLinkMonitor.state

    private val _p2pConnecting = MutableStateFlow(false)
    val p2pConnecting: StateFlow<Boolean> = _p2pConnecting.asStateFlow()

    private val _p2pStatusHint = MutableStateFlow<String?>(null)
    val p2pStatusHint: StateFlow<String?> = _p2pStatusHint.asStateFlow()

    private val _btConnecting = MutableStateFlow(false)
    val btConnecting: StateFlow<Boolean> = _btConnecting.asStateFlow()

    private val _btConnectingAddress = MutableStateFlow<String?>(null)
    val btConnectingAddress: StateFlow<String?> = _btConnectingAddress.asStateFlow()

    private val _suitabilityResult = MutableStateFlow(SuitabilityResult())
    val suitabilityResult: StateFlow<SuitabilityResult> = _suitabilityResult.asStateFlow()

    private val _audioEnabled = MutableStateFlow(false)
    val audioEnabled: StateFlow<Boolean> = _audioEnabled.asStateFlow()

    private val _sessionTrusted = MutableStateFlow(false)
    val sessionTrusted: StateFlow<Boolean> = _sessionTrusted.asStateFlow()

    private val _connectedPeerIp = MutableStateFlow<String?>(null)
    val connectedPeerIp: StateFlow<String?> = _connectedPeerIp.asStateFlow()

    private val _connectedPeerName = MutableStateFlow<String?>(null)
    val connectedPeerName: StateFlow<String?> = _connectedPeerName.asStateFlow()

    private val _connectedPeerDeviceId = MutableStateFlow<String?>(null)
    val connectedPeerDeviceId: StateFlow<String?> = _connectedPeerDeviceId.asStateFlow()

    private val _rttMs = MutableStateFlow<Long?>(null)
    val rttMs: StateFlow<Long?> = _rttMs.asStateFlow()

    private val _discoveredPeers = MutableStateFlow<List<DiscoveredPeer>>(emptyList())
    val discoveredPeers: StateFlow<List<DiscoveredPeer>> = _discoveredPeers.asStateFlow()

    private val _pairedDevices = MutableStateFlow(pairedStore.listAll())
    val pairedDevices: StateFlow<List<PairedDevice>> = _pairedDevices.asStateFlow()

    private val _activePairChallenge = MutableStateFlow<ActivePairChallenge?>(null)
    val activePairChallenge: StateFlow<ActivePairChallenge?> = _activePairChallenge.asStateFlow()

    private val _pairingNotice = MutableStateFlow<String?>(null)
    val pairingNotice: StateFlow<String?> = _pairingNotice.asStateFlow()

    private val _manualIp = MutableStateFlow(identity.getSavedManualIp())
    val manualIp: StateFlow<String?> = _manualIp.asStateFlow()

    private val _lastError = MutableStateFlow<String?>(null)
    val lastError: StateFlow<String?> = _lastError.asStateFlow()

    private val _lastSyncAtMs = MutableStateFlow<Long?>(null)
    val lastSyncAtMs: StateFlow<Long?> = _lastSyncAtMs.asStateFlow()

    private val _phoneScreenSharingActive = MutableStateFlow(false)
    val phoneScreenSharingActive: StateFlow<Boolean> = _phoneScreenSharingActive.asStateFlow()

    private val _phoneScreenTelemetry = MutableStateFlow<RemoteScreenStatus?>(null)
    val phoneScreenTelemetry: StateFlow<RemoteScreenStatus?> = _phoneScreenTelemetry.asStateFlow()

    private val _viewingPcScreen = MutableStateFlow(false)
    val viewingPcScreen: StateFlow<Boolean> = _viewingPcScreen.asStateFlow()

    private val _remoteScreenFrame = MutableStateFlow<RemoteScreenFrame?>(null)
    val remoteScreenFrame: StateFlow<RemoteScreenFrame?> = _remoteScreenFrame.asStateFlow()

    private val _remoteScreenStatus = MutableStateFlow<RemoteScreenStatus?>(null)
    val remoteScreenStatus: StateFlow<RemoteScreenStatus?> = _remoteScreenStatus.asStateFlow()

    private val _pendingPhoneScreenRequest = MutableStateFlow<PendingPhoneScreenRequest?>(null)
    val pendingPhoneScreenRequest: StateFlow<PendingPhoneScreenRequest?> = _pendingPhoneScreenRequest.asStateFlow()

    private val _secondDisplayState = MutableStateFlow<SecondDisplayState?>(null)
    val secondDisplayState: StateFlow<SecondDisplayState?> = _secondDisplayState.asStateFlow()

    private val _streamPreset = MutableStateFlow(
        ScreenStreamPreset.fromId(prefs.getString(KEY_STREAM_PRESET, ScreenStreamPreset.BALANCED.id)),
    )
    val streamPreset: StateFlow<ScreenStreamPreset> = _streamPreset.asStateFlow()

    private val _activePcCodec = MutableStateFlow("h264")
    val activePcCodec: StateFlow<String> = _activePcCodec.asStateFlow()

    private val _h264RxTelemetry = MutableStateFlow<RemoteScreenStatus?>(null)
    val h264RxTelemetry: StateFlow<RemoteScreenStatus?> = _h264RxTelemetry.asStateFlow()

    private val _wifiLinkInfo = MutableStateFlow(WifiLinkMonitor.readCurrentLinkInfo(appContext))
    val wifiLinkInfo: StateFlow<WifiLinkInfo> = _wifiLinkInfo.asStateFlow()

    private val _peerWifiLinkInfo = MutableStateFlow<WifiLinkInfo?>(null)
    val peerWifiLinkInfo: StateFlow<WifiLinkInfo?> = _peerWifiLinkInfo.asStateFlow()

    val phoneDimmed: StateFlow<Boolean> = ScreenDimController.isDimmed

    private val _pcDimmed = MutableStateFlow(false)
    val pcDimmed: StateFlow<Boolean> = _pcDimmed.asStateFlow()

    private val rxScreenFrameTimestamps = ArrayDeque<Long>()
    private val latestIncomingScreenFrame = AtomicReference<ByteString?>(null)
    private val screenDecodeSignal = Channel<Unit>(Channel.CONFLATED)
    private var screenDecoderJob: Job? = null
    private val screenDecodeOptions = BitmapFactory.Options().apply {
        inPreferredConfig = Bitmap.Config.RGB_565
    }

    val h264Decoder = H264SurfaceDecoder(
        onRequestKeyframe = {
            sendFrameIfTrusted(ProtocolCodec.encodeScreenKeyframe())
        },
        onTelemetry = { width, height, fps ->
            _viewingPcScreen.value = true
            _activePcCodec.value = "h264"
            _h264RxTelemetry.value = RemoteScreenStatus(
                active = true,
                direction = if (_secondDisplayState.value?.active == true) "second_display" else "pc_to_phone",
                width = width,
                height = height,
                fps = fps,
                codec = "h264",
            )
        },
        onFallbackToJpeg = { reason ->
            _activePcCodec.value = "jpeg"
            _h264RxTelemetry.value = null
            val preset = _streamPreset.value
            val second = _secondDisplayState.value
            if (second != null && second.active) {
                sendFrameIfTrusted(
                    ProtocolCodec.encodeScreenStart(
                        direction = "second_display",
                        fps = preset.jpegFps,
                        maxWidth = preset.pcMaxWidth,
                        quality = preset.quality,
                        codec = "jpeg",
                        preset = preset.id,
                        sourceMode = second.sourceMode,
                        monitorName = second.monitorName,
                        keepScreenOn = second.keepScreenOn,
                        forceLandscape = second.forceLandscape,
                    ),
                )
            } else if (_viewingPcScreen.value) {
                sendFrameIfTrusted(
                    ProtocolCodec.encodeScreenStart(
                        direction = "pc_to_phone",
                        fps = preset.jpegFps,
                        maxWidth = preset.pcMaxWidth,
                        quality = preset.quality,
                        codec = "jpeg",
                        preset = preset.id,
                    ),
                )
            }
            _remoteScreenStatus.value = _remoteScreenStatus.value?.copy(
                codec = "jpeg",
                message = reason,
            )
        },
    )

    val screenCaptureManager = ScreenCaptureManager(
        context = appContext,
        activeTrustedTransportProvider = {
            synchronized(wsLock) {
                if (activeSocketConnected && sessionTrustedFlag) {
                    bestTrustedTransportLocked()
                } else {
                    null
                }
            }
        },
        onCaptureStateChanged = { active, width, height, fps, codec, bitrateKbps, message ->
            val activePath = _connectionPath.value
            val (bandOut, speedOut, stdOut) = transportLinkTelemetry(activePath)
            val effectiveBitrate = if (codec == "h264") bitrateKbps else null
            val rttInt = _rttMs.value?.toInt()
            _phoneScreenSharingActive.value = active
            _phoneScreenTelemetry.value = if (active) {
                RemoteScreenStatus(
                    active = true,
                    direction = "phone_to_pc",
                    width = width,
                    height = height,
                    fps = fps,
                    codec = codec,
                    bitrateKbps = effectiveBitrate,
                    wifiBand = bandOut,
                    linkSpeedMbps = speedOut,
                    wifiStandard = stdOut,
                    rttMs = rttInt,
                    message = message,
                )
            } else {
                null
            }
            sendFrameIfTrusted(
                ProtocolCodec.encodeScreenStatus(
                    active = active,
                    direction = "phone_to_pc",
                    width = width.takeIf { it > 0 },
                    height = height.takeIf { it > 0 },
                    fps = fps.takeIf { it > 0 },
                    codec = codec,
                    bitrateKbps = effectiveBitrate,
                    wifiBand = bandOut,
                    linkSpeedMbps = speedOut,
                    wifiStandard = stdOut,
                    rttMs = rttInt,
                    message = message,
                ),
            )
            if (!active) {
                SenkronForegroundService.downgradeFromMediaProjection(appContext)
            }
        },
    )

    private val _remoteNoteApplied = MutableSharedFlow<NoteCard>(extraBufferCapacity = 32)
    val remoteNoteApplied: SharedFlow<NoteCard> = _remoteNoteApplied.asSharedFlow()

    private val peerMap = ConcurrentHashMap<String, DiscoveredPeer>()
    private val pendingPings = ConcurrentHashMap<Long, Long>()
    private val pendingLinkPings = ConcurrentHashMap<Long, Long>()
    private val typingDebounceJobs = ConcurrentHashMap<String, Job>()

    private var multicastLock: WifiManager.MulticastLock? = null
    private var udpListenJob: Job? = null
    private var udpBroadcastJob: Job? = null
    private var connectLoopJob: Job? = null
    private var usbPingJob: Job? = null
    private var usbLinkPingJob: Job? = null
    private var wsPingJob: Job? = null
    private var wsLinkPingJob: Job? = null
    private var p2pPingJob: Job? = null
    private var p2pLinkPingJob: Job? = null
    private var btPingJob: Job? = null
    private var btLinkPingJob: Job? = null
    private var pairingTimerJob: Job? = null
    private var p2pConnectJob: Job? = null
    private var btConnectJob: Job? = null
    private var usbProbeJob: Job? = null
    private var mediaFailoverGraceJob: Job? = null
    private var udpSocket: DatagramSocket? = null
    private var screenshotObserver: ContentObserver? = null

    private var remoteDeviceId: String? = null
    private var remoteDeviceName: String? = null
    private var targetIp: String? = identity.getSavedManualIp()
    private var targetPort: Int = ProtocolConstants.WS_PORT
    private var targetName: String? = null
    private var targetDeviceId: String? = null
    private var usbTargetIp: String? = null
    private var usbTargetPort: Int = ProtocolConstants.WS_PORT
    private var usbTargetName: String? = null
    private var usbTargetDeviceId: String? = null
    private var usbWifiStandardTag: String = "usb_rndis"
    private var localUsbE2eeNonce: String? = null
    private var peerUsbE2eeNonce: String? = null
    private var localWsE2eeNonce: String? = null
    private var peerWsE2eeNonce: String? = null
    private var localP2pE2eeNonce: String? = null
    private var peerP2pE2eeNonce: String? = null
    private var localBtE2eeNonce: String? = null
    private var peerBtE2eeNonce: String? = null
    private var reconnectBackoffMs = 300L
    private var autoReconnectPaused = false
    private var started = false
    private var lastUsbPongElapsedMs = 0L
    private var lastWsPongElapsedMs = 0L
    private var lastP2pPongElapsedMs = 0L
    private var lastBtPongElapsedMs = 0L
    private var lastLanUpgradeAttemptElapsedMs = 0L
    private var lastUsbUpgradeAttemptElapsedMs = 0L

    @Volatile
    private var lastAppliedRemoteContentHash: String? = null

    @Volatile
    private var lastLocalPushedContentHash: String? = null

    @Volatile
    private var lastSeenClipTimestamp: Long = 0L

    @Volatile
    private var lastObservedScreenshotUri: String? = null

    private val silentOverlayGate = SilentClipboardCooldownGate(cooldownMs = 300L)

    private val clipboardOverlayReader = ClipboardOverlayReader(
        appContext = appContext,
        mainHandler = mainHandler,
        onWindowFocused = {
            pushCurrentSystemClipboardInternal(onlyIfChanged = true)
        },
    )

    private val clipboardListener = ClipboardManager.OnPrimaryClipChangedListener {
        if (!_autoClipboardSync.value || !sessionTrustedFlag) return@OnPrimaryClipChangedListener
        handleBackgroundClipboardCue(allowSilentOverlayFallback = true)
    }

    private val tcpNoDelaySocketFactory = object : SocketFactory() {
        private val delegate = getDefault()

        private fun configure(socket: Socket): Socket {
            try {
                socket.tcpNoDelay = true
                socket.sendBufferSize = 524_288
                socket.receiveBufferSize = 524_288
            } catch (_: Exception) {
            }
            return socket
        }

        override fun createSocket(): Socket = configure(delegate.createSocket())
        override fun createSocket(host: String?, port: Int): Socket =
            configure(delegate.createSocket(host, port))

        override fun createSocket(
            host: String?,
            port: Int,
            localHost: InetAddress?,
            localPort: Int,
        ): Socket = configure(delegate.createSocket(host, port, localHost, localPort))

        override fun createSocket(host: InetAddress?, port: Int): Socket =
            configure(delegate.createSocket(host, port))

        override fun createSocket(
            address: InetAddress?,
            port: Int,
            localAddress: InetAddress?,
            localPort: Int,
        ): Socket = configure(delegate.createSocket(address, port, localAddress, localPort))
    }

    private val httpClient: OkHttpClient = OkHttpClient.Builder()
        .socketFactory(tcpNoDelaySocketFactory)
        .connectTimeout(3, TimeUnit.SECONDS)
        .readTimeout(0, TimeUnit.MILLISECONDS)
        .writeTimeout(15, TimeUnit.SECONDS)
        .build()

    private val usbProbeHttpClient: OkHttpClient = httpClient.newBuilder()
        .connectTimeout(ProtocolConstants.USB_ADB_PROBE_TIMEOUT_MS, TimeUnit.MILLISECONDS)
        .build()

    fun start() {
        if (started) return
        started = true
        WifiLinkMonitor.setLocalLanLossListener {
            // Wi-Fi loss MUST ONLY disconnect ConnectionPath.LAN — NEVER ConnectionPath.USB, P2P, or BT!
            val hadLan = synchronized(wsLock) { activeWsTransport != null }
            if (hadLan) {
                scope.launch(Dispatchers.IO) {
                    closeActiveSocket()
                    val fallback = synchronized(wsLock) { bestTrustedTransportLocked() }
                    if (fallback == null) {
                        scheduleMediaFailoverGraceOrReset(fromUsb = false)
                        _connectionStatus.value = ConnectionStatus.SEARCHING
                        _connectionPath.value = ConnectionPath.SEARCHING
                    } else {
                        _connectionPath.value = fallback.connectionPath
                        _connectionStatus.value = ConnectionStatus.CONNECTED
                    }
                }
            }
        }
        WifiLinkMonitor.register(appContext)
        UsbLinkMonitor.setStateListener { usb ->
            onUsbLinkStateChanged(usb)
        }
        UsbLinkMonitor.register(appContext)
        _wifiLinkInfo.value = WifiLinkMonitor.readCurrentLinkInfo(appContext)
        acquireMulticastLock()
        registerClipboardListener()
        registerScreenshotObserver()
        startScreenDecoderLoop()
        startUdpListener()
        startUdpBroadcaster()
        onUsbLinkStateChanged(UsbLinkMonitor.current())
        val initialIp = targetIp?.takeIf { it.isNotBlank() }
        if (initialIp != null && !autoReconnectPaused) {
            ensureConnectingTo(initialIp, targetPort, targetName, targetDeviceId)
        }
    }

    fun stop() {
        if (!started) return
        started = false
        unregisterClipboardListener()
        unregisterScreenshotObserver()
        udpListenJob?.cancel()
        udpBroadcastJob?.cancel()
        connectLoopJob?.cancel()
        usbPingJob?.cancel()
        usbLinkPingJob?.cancel()
        wsPingJob?.cancel()
        wsLinkPingJob?.cancel()
        p2pPingJob?.cancel()
        p2pLinkPingJob?.cancel()
        btPingJob?.cancel()
        btLinkPingJob?.cancel()
        pairingTimerJob?.cancel()
        p2pConnectJob?.cancel()
        btConnectJob?.cancel()
        usbProbeJob?.cancel()
        mediaFailoverGraceJob?.cancel()
        screenDecoderJob?.cancel()
        udpListenJob = null
        udpBroadcastJob = null
        connectLoopJob = null
        usbPingJob = null
        usbLinkPingJob = null
        wsPingJob = null
        wsLinkPingJob = null
        p2pPingJob = null
        p2pLinkPingJob = null
        btPingJob = null
        btLinkPingJob = null
        pairingTimerJob = null
        p2pConnectJob = null
        btConnectJob = null
        usbProbeJob = null
        mediaFailoverGraceJob = null
        screenDecoderJob = null
        _p2pConnecting.value = false
        _p2pStatusHint.value = null
        _btConnecting.value = false
        _btConnectingAddress.value = null
        _connectedPeerDeviceId.value = null
        latestIncomingScreenFrame.set(null)
        try {
            udpSocket?.close()
        } catch (_: Exception) {
        }
        udpSocket = null
        screenCaptureManager.stopCapture(notify = false)
        audioPlayer.stop()
        _audioEnabled.value = false
        h264Decoder.shutdown()
        _phoneScreenSharingActive.value = false
        _phoneScreenTelemetry.value = null
        _viewingPcScreen.value = false
        _remoteScreenFrame.value = null
        _remoteScreenStatus.value = null
        _h264RxTelemetry.value = null
        _activePcCodec.value = "h264"
        _pendingPhoneScreenRequest.value = null
        _secondDisplayState.value = null
        _pcDimmed.value = false
        _connectionPath.value = ConnectionPath.SEARCHING
        ScreenDimController.clear()
        WifiLinkMonitor.setLocalLanLossListener(null)
        WifiLinkMonitor.unregister(appContext)
        UsbLinkMonitor.setStateListener(null)
        UsbLinkMonitor.unregister(appContext)
        SenkronForegroundService.downgradeFromMediaProjection(appContext)
        closeActiveUsb()
        closeActiveSocket()
        closeActiveP2p()
        closeActiveBt()
        BtRfcommSession.abortPendingConnect()
        synchronized(wsLock) { pairingTransport = null }
        drainingTransports.forEach { runCatching { it.close() } }
        drainingTransports.clear()
        fileTransferManager.onDisconnected()
        releaseMulticastLock()
    }

    fun startPhoneScreenCaptureWithProjection(
        resultCode: Int,
        data: Intent,
        fps: Int = _streamPreset.value.fps,
        maxWidth: Int = _streamPreset.value.phoneMaxWidth,
        quality: Int = _streamPreset.value.quality,
        codec: String = "h264",
        bitrateKbps: Int = _streamPreset.value.bitrateKbps,
    ) {
        _pendingPhoneScreenRequest.value = null
        val isBt = _connectionPath.value == ConnectionPath.BLUETOOTH
        val effFps = if (isBt) fps.coerceIn(5, ProtocolConstants.BT_MAX_VIDEO_FPS) else fps
        val effWidth = if (isBt) maxWidth.coerceAtMost(ProtocolConstants.BT_MAX_VIDEO_WIDTH) else maxWidth
        val effQuality = if (isBt) quality.coerceAtMost(60) else quality
        val effBitrate = if (isBt) bitrateKbps.coerceAtMost(ProtocolConstants.BT_MAX_VIDEO_BITRATE_KBPS) else bitrateKbps
        screenCaptureManager.startCapture(
            resultCode = resultCode,
            data = data,
            fps = effFps,
            maxWidth = effWidth,
            quality = effQuality,
            codec = codec,
            bitrateKbps = effBitrate,
        )
    }

    fun stopPhoneScreenShare(reason: String = "user_stopped") {
        val wasRunning = screenCaptureManager.isRunning()
        screenCaptureManager.stopCapture(notify = false)
        _phoneScreenSharingActive.value = false
        _phoneScreenTelemetry.value = null
        _pendingPhoneScreenRequest.value = null
        if (wasRunning) {
            sendFrameIfTrusted(ProtocolCodec.encodeScreenStop(reason))
            sendFrameIfTrusted(
                ProtocolCodec.encodeScreenStatus(
                    active = false,
                    direction = "phone_to_pc",
                    codec = screenCaptureManager.currentCodec(),
                    message = "Ekran paylaşımı durduruldu",
                ),
            )
        }
        SenkronForegroundService.downgradeFromMediaProjection(appContext)
    }

    fun dismissPhoneScreenRequest(rejectPeer: Boolean = false) {
        val hadPending = _pendingPhoneScreenRequest.value != null
        _pendingPhoneScreenRequest.value = null
        if (rejectPeer && hadPending) {
            sendFrameIfTrusted(ProtocolCodec.encodeScreenStop("user_rejected"))
            sendFrameIfTrusted(
                ProtocolCodec.encodeScreenStatus(
                    active = false,
                    direction = "phone_to_pc",
                    message = "Telefon kullanıcısı izni reddetti",
                ),
            )
        }
    }

    fun requestPcScreenStart(
        fps: Int = _streamPreset.value.fps,
        maxWidth: Int = resolvedPresetMaxWidth(_streamPreset.value, isPhoneSource = false),
        quality: Int = _streamPreset.value.quality,
        codec: String = "h264",
        bitrateKbps: Int = resolvedPresetBitrateKbps(_streamPreset.value),
        presetId: String = _streamPreset.value.id,
    ) {
        val isBt = _connectionPath.value == ConnectionPath.BLUETOOTH
        val effFps = if (isBt) fps.coerceIn(5, ProtocolConstants.BT_MAX_VIDEO_FPS) else fps
        val effWidth = if (isBt) maxWidth.coerceAtMost(ProtocolConstants.BT_MAX_VIDEO_WIDTH) else maxWidth
        val effQuality = if (isBt) quality.coerceAtMost(55) else quality
        val effBitrate = if (isBt) bitrateKbps.coerceAtMost(ProtocolConstants.BT_MAX_VIDEO_BITRATE_KBPS) else bitrateKbps
        _activePcCodec.value = codec
        _h264RxTelemetry.value = null
        _remoteScreenFrame.value = null
        _viewingPcScreen.value = true
        sendFrameIfTrusted(
            ProtocolCodec.encodeScreenStart(
                direction = "pc_to_phone",
                fps = effFps,
                maxWidth = effWidth,
                quality = effQuality,
                codec = codec,
                bitrateKbps = effBitrate,
                preset = presetId,
            ),
        )
    }

    fun attachPcH264Surface(surface: Surface) {
        h264Decoder.attachSurface(surface)
    }

    fun detachPcH264Surface(surface: Surface?) {
        h264Decoder.detachSurface(surface)
    }

    fun requestRemoteKeyframe() {
        sendFrameIfTrusted(ProtocolCodec.encodeScreenKeyframe())
    }

    fun resolvedPhoneShareMaxWidth(preset: ScreenStreamPreset = _streamPreset.value): Int {
        return resolvedPresetMaxWidth(preset, isPhoneSource = true)
    }

    fun resolvedPhoneShareBitrateKbps(preset: ScreenStreamPreset = _streamPreset.value): Int {
        return resolvedPresetBitrateKbps(preset)
    }

    private fun effectiveWifiBand(): String {
        val local = _wifiLinkInfo.value.band
        val peer = _peerWifiLinkInfo.value?.band
        return when {
            local == "2.4ghz" || peer == "2.4ghz" -> "2.4ghz"
            local != "unknown" -> local
            peer != null && peer != "unknown" -> peer
            else -> "unknown"
        }
    }

    private fun resolvedPresetBitrateKbps(preset: ScreenStreamPreset): Int {
        return when (_connectionPath.value) {
            ConnectionPath.BLUETOOTH -> ProtocolConstants.BT_MAX_VIDEO_BITRATE_KBPS
            ConnectionPath.USB -> if (preset == ScreenStreamPreset.AUTO) {
                ProtocolConstants.USB_MIN_BITRATE_KBPS
            } else {
                preset.bitrateKbps.coerceIn(ProtocolConstants.USB_MIN_BITRATE_KBPS, ProtocolConstants.USB_MAX_BITRATE_KBPS)
            }
            else -> if (preset == ScreenStreamPreset.AUTO) {
                val speed = _wifiLinkInfo.value.linkSpeedMbps ?: _peerWifiLinkInfo.value?.linkSpeedMbps
                ScreenStreamPreset.initialBitrateForWifi(effectiveWifiBand(), speed)
            } else {
                preset.bitrateKbps
            }
        }
    }

    private fun resolvedPresetMaxWidth(preset: ScreenStreamPreset, isPhoneSource: Boolean): Int {
        if (_connectionPath.value == ConnectionPath.BLUETOOTH) {
            return ProtocolConstants.BT_MAX_VIDEO_WIDTH
        }
        return if (preset == ScreenStreamPreset.AUTO) {
            if (_connectionPath.value == ConnectionPath.USB) {
                if (isPhoneSource) 1080 else 1920
            } else {
                ScreenStreamPreset.maxWidthForWifi(effectiveWifiBand(), isPhoneSource)
            }
        } else {
            if (isPhoneSource) preset.phoneMaxWidth else preset.pcMaxWidth
        }
    }

    fun setStreamPreset(preset: ScreenStreamPreset) {
        _streamPreset.value = preset
        prefs.edit().putString(KEY_STREAM_PRESET, preset.id).apply()
        val isBt = _connectionPath.value == ConnectionPath.BLUETOOTH
        val resolvedBitrate = resolvedPresetBitrateKbps(preset)
        if (screenCaptureManager.isRunning()) {
            val activeCodec = screenCaptureManager.currentCodec()
            val rawFps = if (activeCodec == "h264") preset.fps else preset.jpegFps
            val targetFps = if (isBt) rawFps.coerceIn(5, ProtocolConstants.BT_MAX_VIDEO_FPS) else rawFps
            screenCaptureManager.updateStreamConfig(
                fps = targetFps,
                maxWidth = resolvedPresetMaxWidth(preset, isPhoneSource = true),
                quality = if (isBt) preset.quality.coerceAtMost(60) else preset.quality,
                codec = activeCodec,
                bitrateKbps = resolvedBitrate,
            )
        }
        val pcCodec = _activePcCodec.value
        val rawPcFps = if (pcCodec == "h264") preset.fps else preset.jpegFps
        val pcTargetFps = if (isBt) rawPcFps.coerceIn(5, ProtocolConstants.BT_MAX_VIDEO_FPS) else rawPcFps
        val pcMaxWidth = resolvedPresetMaxWidth(preset, isPhoneSource = false)
        val secondDisplay = _secondDisplayState.value
        if (secondDisplay != null && secondDisplay.active) {
            sendFrameIfTrusted(
                ProtocolCodec.encodeScreenStart(
                    direction = "second_display",
                    fps = pcTargetFps,
                    maxWidth = pcMaxWidth,
                    quality = preset.quality,
                    codec = pcCodec,
                    bitrateKbps = resolvedBitrate,
                    preset = preset.id,
                    sourceMode = secondDisplay.sourceMode,
                    monitorName = secondDisplay.monitorName,
                    keepScreenOn = secondDisplay.keepScreenOn,
                    forceLandscape = secondDisplay.forceLandscape,
                ),
            )
        } else if (_viewingPcScreen.value) {
            sendFrameIfTrusted(
                ProtocolCodec.encodeScreenStart(
                    direction = "pc_to_phone",
                    fps = pcTargetFps,
                    maxWidth = pcMaxWidth,
                    quality = preset.quality,
                    codec = pcCodec,
                    bitrateKbps = resolvedBitrate,
                    preset = preset.id,
                ),
            )
        }
    }

    fun togglePhoneDim(): Boolean = ScreenDimController.toggle(appContext)

    fun togglePcDim() {
        if (!sessionTrustedFlag) return
        _pcDimmed.value = !_pcDimmed.value
        sendPcRemoteInput(action = "screen_dim_toggle")
    }

    fun toggleAudio() {
        setAudioEnabled(!_audioEnabled.value)
    }

    fun setAudioEnabled(enabled: Boolean) {
        if (enabled && _connectionPath.value == ConnectionPath.BLUETOOTH) {
            _audioEnabled.value = false
            audioPlayer.setEnabled(false)
            _lastError.value = "Bluetooth üzerinden canlı ses desteklenmez. Ev Wi-Fi veya USB kullanın."
            return
        }
        _audioEnabled.value = enabled
        audioPlayer.setEnabled(enabled)
        if (sessionTrustedFlag) {
            sendFrameIfTrusted(ProtocolCodec.encodeAudioControl(enabled))
        }
    }

    fun runSuitabilityTest() {
        if (_suitabilityResult.value.isTesting) return
        _suitabilityResult.value = _suitabilityResult.value.copy(isTesting = true)
        scope.launch(Dispatchers.IO) {
            _suitabilityResult.value = StunClient.runSuitabilityTest()
        }
    }

    fun requestPcScreenStop() {
        _viewingPcScreen.value = false
        _secondDisplayState.value = null
        _remoteScreenFrame.value = null
        _remoteScreenStatus.value = null
        _h264RxTelemetry.value = null
        _pcDimmed.value = false
        if (_audioEnabled.value) {
            _audioEnabled.value = false
            audioPlayer.stop()
            if (sessionTrustedFlag) {
                sendFrameIfTrusted(ProtocolCodec.encodeAudioControl(false))
            }
        }
        h264Decoder.reset()
        sendFrameIfTrusted(ProtocolCodec.encodeScreenStop("user_stopped"))
    }

    fun sendPcRemoteInput(
        action: String,
        x: Float? = null,
        y: Float? = null,
        x2: Float? = null,
        y2: Float? = null,
        durationMs: Long? = null,
        deltaY: Float? = null,
        text: String? = null,
    ) {
        sendFrameIfTrusted(
            ProtocolCodec.encodeRemoteInput(
                WsFrame.RemoteInput(
                    target = "pc",
                    action = action,
                    x = x,
                    y = y,
                    x2 = x2,
                    y2 = y2,
                    durationMs = durationMs,
                    deltaY = deltaY,
                    text = text,
                ),
            ),
        )
    }

    fun markRemoteClipboardGuardForText(text: String) {
        lastAppliedRemoteContentHash = BinaryFileCodec.sha256Hex(text.toByteArray(Charsets.UTF_8))
    }

    fun setAutoClipboardSync(enabled: Boolean) {
        _autoClipboardSync.value = enabled
        prefs.edit().putBoolean(KEY_AUTO_CLIPBOARD, enabled).apply()
    }

    fun readSystemClipboardText(): String? {
        return try {
            val clip = clipboardManager?.primaryClip ?: return null
            if (clip.itemCount == 0) return null
            clip.getItemAt(0).coerceToText(appContext)?.toString()?.takeIf { it.isNotBlank() }
        } catch (_: Exception) {
            null
        }
    }

    fun onWindowFocusGained() {
        if (!_autoClipboardSync.value || !sessionTrustedFlag) return
        pushCurrentSystemClipboardInternal(onlyIfChanged = true)
    }

    fun handleBackgroundClipboardCue(
        allowSilentOverlayFallback: Boolean,
        retryIfUnchanged: Boolean = true,
    ) {
        if (!_autoClipboardSync.value || !sessionTrustedFlag) return
        val desc = try {
            clipboardManager?.primaryClipDescription
        } catch (_: Exception) {
            null
        }
        if (desc != null) {
            // We already have clipboard access in the current context; check timestamp without toast first.
            val ts = desc.timestamp
            if (ts > 0L && ts == lastSeenClipTimestamp) {
                return
            }
            pushCurrentSystemClipboardInternal(onlyIfChanged = true)
            return
        }
        if (!allowSilentOverlayFallback) return
        if (SenkronClipboardAccessibilityService.isSoftKeyboardVisible()) {
            SenkronClipboardAccessibilityService.deferProbeUntilImeCloses()
            return
        }
        if (!silentOverlayGate.tryAcquire(SystemClock.elapsedRealtime())) return

        clipboardOverlayReader.probeClipboardInFocus(retryIfUnchanged = retryIfUnchanged)
    }

    fun pushClipboardImageUriAsync(uri: Uri, label: String = "Paylaşılan görsel") {
        scope.launch(Dispatchers.IO) {
            pushClipboardImageUri(uri, label = label)
        }
    }

    fun pushCurrentSystemClipboardInternal(onlyIfChanged: Boolean): Boolean {
        val desc = try {
            clipboardManager?.primaryClipDescription
        } catch (_: Exception) {
            null
        }
        val clipTimestamp = desc?.timestamp ?: 0L
        if (onlyIfChanged && clipTimestamp > 0L && clipTimestamp == lastSeenClipTimestamp) {
            return false
        }

        val clip = try {
            clipboardManager?.primaryClip
        } catch (_: Exception) {
            null
        } ?: return false
        if (clip.itemCount == 0) return false
        if (clipTimestamp > 0L) {
            lastSeenClipTimestamp = clipTimestamp
        }

        val item = clip.getItemAt(0)
        val uri = item.uri
        if (uri != null) {
            val mime = appContext.contentResolver.getType(uri)
            if (mime != null && mime.startsWith("image/", ignoreCase = true)) {
                scope.launch(Dispatchers.IO) {
                    pushClipboardImageUri(uri, label = "Pano görseli")
                }
                return true
            }
        }

        val text = item.coerceToText(appContext)?.toString()?.trim()?.takeIf { it.isNotEmpty() }
            ?: return false
        val hash = BinaryFileCodec.sha256Hex(text.toByteArray(Charsets.UTF_8))
        if (onlyIfChanged && (hash == lastAppliedRemoteContentHash || hash == lastLocalPushedContentHash)) {
            return false
        }
        return pushClipboardText(text) != null
    }

    fun writeSystemClipboardItem(item: ClipboardItem, markAsRemoteEchoGuard: Boolean) {
        if (item.kind == ClipboardStore.KIND_IMAGE) {
            val file = clipboardStore.getImageFile(item.id, item.mimeType) ?: return
            if (!file.exists()) return
            val imageBytes = try {
                file.readBytes()
            } catch (_: Exception) {
                return
            }
            val hash = BinaryFileCodec.sha256Hex(imageBytes)
            if (markAsRemoteEchoGuard) {
                lastAppliedRemoteContentHash = hash
            } else {
                lastLocalPushedContentHash = hash
            }
            val uri = try {
                FileProvider.getUriForFile(
                    appContext,
                    "${appContext.packageName}.fileprovider",
                    file,
                )
            } catch (_: Exception) {
                return
            }
            mainHandler.post {
                try {
                    clipboardManager?.setPrimaryClip(
                        ClipData.newUri(appContext.contentResolver, "Senkron Görsel", uri),
                    )
                    val ts = clipboardManager?.primaryClipDescription?.timestamp ?: 0L
                    if (ts > 0L) lastSeenClipTimestamp = ts
                } catch (e: Exception) {
                    Log.w("SenkronSync", "writeSystemClipboardItem(image) failed: ${e.message}")
                }
            }
        } else {
            val hash = BinaryFileCodec.sha256Hex(item.content.toByteArray(Charsets.UTF_8))
            if (markAsRemoteEchoGuard) {
                lastAppliedRemoteContentHash = hash
            } else {
                lastLocalPushedContentHash = hash
            }
            mainHandler.post {
                try {
                    clipboardManager?.setPrimaryClip(ClipData.newPlainText("Senkron", item.content))
                    val ts = clipboardManager?.primaryClipDescription?.timestamp ?: 0L
                    if (ts > 0L) lastSeenClipTimestamp = ts
                } catch (e: Exception) {
                    Log.w("SenkronSync", "writeSystemClipboardItem(text) failed: ${e.message}")
                }
            }
        }
    }

    fun pushClipboardText(rawContent: String): ClipboardItem? {
        val content = rawContent.trim()
        if (content.isEmpty()) return null
        lastLocalPushedContentHash = BinaryFileCodec.sha256Hex(content.toByteArray(Charsets.UTF_8))
        val item = ClipboardItem(
            id = UUID.randomUUID().toString(),
            content = content,
            kind = ClipboardStore.detectKind(content),
            createdAt = System.currentTimeMillis(),
            sourceDeviceId = identity.deviceId,
            sourceDeviceName = identity.deviceName,
            pinned = false,
        )
        if (clipboardStore.addOrUpdate(item)) {
            _clipboardItems.value = clipboardStore.listItems()
        }
        sendFrameIfTrusted(ProtocolCodec.encodeClipboardPush(item))
        _lastSyncAtMs.value = System.currentTimeMillis()
        return item
    }

    fun pushClipboardImageUri(uri: Uri, label: String = "Ekran görüntüsü") {
        val encoded = encodeImageFromUri(uri) ?: return
        val (bytes, mimeType, width, height) = encoded
        val hash = BinaryFileCodec.sha256Hex(bytes)
        if (hash == lastAppliedRemoteContentHash || hash == lastLocalPushedContentHash) return
        lastLocalPushedContentHash = hash

        val b64 = Base64.getEncoder().encodeToString(bytes)
        val item = ClipboardItem(
            id = UUID.randomUUID().toString(),
            content = "$label (${width}x${height})",
            kind = ClipboardStore.KIND_IMAGE,
            createdAt = System.currentTimeMillis(),
            sourceDeviceId = identity.deviceId,
            sourceDeviceName = identity.deviceName,
            pinned = false,
            mimeType = mimeType,
            imageWidth = width,
            imageHeight = height,
            imageBase64 = b64,
        )
        if (clipboardStore.addOrUpdate(item)) {
            _clipboardItems.value = clipboardStore.listItems()
        }
        sendFrameIfTrusted(ProtocolCodec.encodeClipboardPush(item))
        _lastSyncAtMs.value = System.currentTimeMillis()
    }

    fun saveClipboardImageToDownloads(item: ClipboardItem): String? {
        val srcFile = clipboardStore.getImageFile(item.id, item.mimeType) ?: return null
        if (!srcFile.exists()) return null
        val isJpeg = item.mimeType == ClipboardStore.MIME_JPEG || srcFile.name.endsWith(".jpg")
        val ext = if (isJpeg) "jpg" else "png"
        val mime = if (isJpeg) ClipboardStore.MIME_JPEG else ClipboardStore.MIME_PNG
        val fileName = "Senkron_Pano_${item.createdAt}.$ext"

        val customCfg = fileTransferManager.customDownloadFolder.value
        val customTreeUri = customCfg.treeUri
        if (customTreeUri != null) {
            val savedCustom = CustomDownloadFolder.writeToCustomTree(
                context = appContext,
                treeUriString = customTreeUri,
                folderLabel = customCfg.label,
                srcFile = srcFile,
                fileName = fileName,
                mimeType = mime,
            )
            if (savedCustom != null) {
                return savedCustom.second
            }
        }

        return try {
            if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.Q) {
                val values = ContentValues().apply {
                    put(MediaStore.Downloads.DISPLAY_NAME, fileName)
                    put(MediaStore.Downloads.MIME_TYPE, mime)
                    put(MediaStore.Downloads.RELATIVE_PATH, "${Environment.DIRECTORY_DOWNLOADS}/Senkron")
                    put(MediaStore.Downloads.IS_PENDING, 1)
                }
                val resolver = appContext.contentResolver
                val destUri = resolver.insert(MediaStore.Downloads.EXTERNAL_CONTENT_URI, values) ?: return null
                resolver.openOutputStream(destUri)?.use { out ->
                    FileInputStream(srcFile).use { input -> input.copyTo(out) }
                }
                values.clear()
                values.put(MediaStore.Downloads.IS_PENDING, 0)
                resolver.update(destUri, values, null, null)
                "Downloads/Senkron/$fileName"
            } else {
                val baseDir = appContext.getExternalFilesDir(Environment.DIRECTORY_DOWNLOADS) ?: appContext.filesDir
                val dir = File(baseDir, "Senkron").apply { mkdirs() }
                val dest = File(dir, fileName)
                srcFile.copyTo(dest, overwrite = true)
                dest.absolutePath
            }
        } catch (_: Exception) {
            null
        }
    }

    fun togglePinClipboardItem(id: String) {
        val updated = clipboardStore.togglePin(id) ?: return
        _clipboardItems.value = clipboardStore.listItems()
        sendFrameIfTrusted(ProtocolCodec.encodeClipboardPush(updated))
    }

    fun deleteClipboardItem(id: String) {
        if (clipboardStore.delete(id)) {
            _clipboardItems.value = clipboardStore.listItems()
            sendFrameIfTrusted(ProtocolCodec.encodeClipboardDelete(id))
        }
    }

    fun sendFiles(uris: List<Uri>) {
        val peer = _connectedPeerName.value ?: "Masaüstü"
        fileTransferManager.sendFiles(uris, peer)
    }

    fun dismissPairingNotice() {
        _pairingNotice.value = null
    }

    fun connectManualIp(rawInput: String) {
        val cleaned = rawInput.trim()
        if (cleaned.isEmpty()) return
        val host: String
        val port: Int
        if (cleaned.contains(':')) {
            val parts = cleaned.split(':')
            host = parts[0].trim()
            port = parts.getOrNull(1)?.toIntOrNull() ?: ProtocolConstants.WS_PORT
        } else {
            host = cleaned
            port = ProtocolConstants.WS_PORT
        }
        if (host.isEmpty()) return
        identity.saveManualIp(if (port == ProtocolConstants.WS_PORT) host else "$host:$port")
        _manualIp.value = identity.getSavedManualIp()
        _lastError.value = null
        _pairingNotice.value = null
        autoReconnectPaused = false
        reconnectBackoffMs = 300L
        disconnectRemoteP2p()
        val knownId = peerMap.values.firstOrNull { it.ip == host }?.deviceId
            ?: pairedStore.getByIp(host)?.deviceId
        ensureConnectingTo(host, port, null, knownId, forceReconnect = true)
    }

    fun connectToPeer(peer: DiscoveredPeer) {
        val port = if (peer.wsPort > 0) peer.wsPort else ProtocolConstants.WS_PORT
        _lastError.value = null
        _pairingNotice.value = null
        autoReconnectPaused = false
        reconnectBackoffMs = 300L
        disconnectRemoteP2p()
        ensureConnectingTo(peer.ip, port, peer.deviceName, peer.deviceId, forceReconnect = true)
    }

    fun connectToPairedDevice(device: PairedDevice) {
        if (device.lastIp.isBlank()) return
        _lastError.value = null
        _pairingNotice.value = null
        autoReconnectPaused = false
        reconnectBackoffMs = 300L
        disconnectRemoteP2p()
        ensureConnectingTo(
            ip = device.lastIp,
            port = ProtocolConstants.WS_PORT,
            name = device.deviceName,
            deviceId = device.deviceId,
            forceReconnect = true,
        )
    }

    fun connectRemoteP2p(device: PairedDevice) {
        if (_p2pConnecting.value) return

        p2pConnectJob?.cancel()
        _p2pConnecting.value = true
        _p2pStatusHint.value = "Ağ adresi alınıyor..."
        _lastError.value = null
        _pairingNotice.value = null
        autoReconnectPaused = true
        connectLoopJob?.cancel()
        connectLoopJob = null
        closeActiveSocket()
        closeActiveP2p()

        p2pConnectJob = scope.launch(Dispatchers.IO) {
            var udpSock: DatagramSocket? = null
            try {
                udpSock = DatagramSocket()
                val stunMappings = StunClient.queryOnBoundSocket(udpSock, timeoutMs = 2200)
                if (stunMappings.isEmpty()) {
                    runCatching { udpSock.close() }
                    _p2pConnecting.value = false
                    _p2pStatusHint.value = null
                    _lastError.value = "Ağ erişimi veya doğrudan bağlantı adresi alınamadı"
                    autoReconnectPaused = false
                    return@launch
                }
                val bestMapping = stunMappings.first()
                _p2pStatusHint.value = "Evdeki PC aranıyor..."
                val offerNonceHex = E2eeCrypto.generateNonceHex()
                val offerTicket = NostrTicket(
                    fromDeviceId = identity.deviceId,
                    role = "offer",
                    pubIp = bestMapping.publicIp,
                    pubPort = bestMapping.publicPort,
                    lanIps = StunClient.collectLocalIpv4s(),
                    tsMs = System.currentTimeMillis(),
                    sessionNonce = offerNonceHex,
                )
                val exchange = NostrSignaling.exchangeOfferForAnswer(
                    httpClient = httpClient,
                    pairToken = device.pairToken,
                    selfDeviceId = identity.deviceId,
                    targetDeviceId = device.deviceId,
                    offerTicket = offerTicket,
                    timeoutMs = 10_000L,
                )
                val answer = exchange.ticket
                if (answer == null) {
                    runCatching { udpSock.close() }
                    _p2pConnecting.value = false
                    _p2pStatusHint.value = null
                    _lastError.value = exchange.errorMessage
                        ?: "${device.deviceName} uzaktan erişime yanıt vermedi"
                    autoReconnectPaused = false
                    return@launch
                }

                _p2pStatusHint.value = "Doğrudan tünel açılıyor..."
                val targets = LinkedHashSet<InetSocketAddress>()
                runCatching {
                    val pubInet = InetAddress.getByName(answer.pubIp)
                    targets.add(InetSocketAddress(pubInet, answer.pubPort))
                    for (delta in listOf(1, -1, 2, -2)) {
                        val p = answer.pubPort + delta
                        if (p in 1..65535) targets.add(InetSocketAddress(pubInet, p))
                    }
                }
                for (lanIp in answer.lanIps) {
                    runCatching {
                        targets.add(InetSocketAddress(InetAddress.getByName(lanIp), answer.pubPort))
                    }
                }

                val offerNonceBytes = E2eeCrypto.hexToBytes(offerNonceHex)
                val answerNonceBytes = E2eeCrypto.hexToBytes(answer.sessionNonce)
                var p2pTransportRef: P2pTransport? = null
                val session = Skp2P2pSession(
                    socket = udpSock,
                    scope = scope,
                    offerNonceBytes = offerNonceBytes,
                    answerNonceBytes = answerNonceBytes,
                    candidateTargets = targets.toList(),
                    onReliableMessage = { raw ->
                        val transport = p2pTransportRef ?: return@Skp2P2pSession
                        handleIncomingP2pReliable(transport, raw)
                    },
                    onMediaFrame = { kind, raw ->
                        val transport = p2pTransportRef ?: return@Skp2P2pSession
                        handleIncomingP2pMedia(transport, kind, raw)
                    },
                    onRequestKeyframe = {
                        if (sessionTrustedFlag) {
                            sendFrameIfTrusted(ProtocolCodec.encodeScreenKeyframe())
                        }
                    },
                    onRttUpdated = { rtt ->
                        if (synchronized(wsLock) { activeP2pTransport === p2pTransportRef }) {
                            _rttMs.value = rtt
                            adaptPhoneStreamBitrateForRtt(rtt)
                        }
                    },
                    onDisconnected = { err ->
                        val transport = p2pTransportRef ?: return@Skp2P2pSession
                        onP2pDisconnected(transport, err)
                    },
                )
                val transport = P2pTransport(session)
                p2pTransportRef = transport

                synchronized(wsLock) {
                    activeP2pTransport = transport
                    localP2pE2eeNonce = E2eeCrypto.generateNonceHex()
                    peerP2pE2eeNonce = null
                    remoteDeviceId = device.deviceId
                    remoteDeviceName = device.deviceName
                    targetDeviceId = device.deviceId
                }

                val ok = session.punchAndConnect()
                if (!ok) {
                    _p2pConnecting.value = false
                    _p2pStatusHint.value = null
                    if (_lastError.value.isNullOrBlank()) {
                        _lastError.value = "Doğrudan P2P bağlantısı kurulamadı (zaman aşımı)"
                    }
                    autoReconnectPaused = false
                    return@launch
                }

                _p2pStatusHint.value = "Şifreli oturum başlatılıyor..."
                synchronized(wsLock) {
                    if (activeP2pTransport !== transport) {
                        session.close()
                        return@launch
                    }
                    activeSocketConnected = true
                    sessionTrustedFlag = false
                    _sessionTrusted.value = false
                    lastP2pPongElapsedMs = SystemClock.elapsedRealtime()
                }
                _connectionStatus.value = ConnectionStatus.CONNECTING
                _connectedPeerIp.value = "${answer.pubIp}:${answer.pubPort}"
                _connectedPeerName.value = device.deviceName

                val linkInfo = WifiLinkMonitor.readCurrentLinkInfo(appContext).also {
                    _wifiLinkInfo.value = it
                }
                val nonce = synchronized(wsLock) { localP2pE2eeNonce }
                transport.sendTextControl(
                    ProtocolCodec.encodeHello(
                        deviceId = identity.deviceId,
                        deviceName = identity.deviceName,
                        pairToken = device.pairToken,
                        wifiBand = linkInfo.band,
                        linkSpeedMbps = linkInfo.linkSpeedMbps,
                        wifiStandard = linkInfo.standard,
                        rttMs = _rttMs.value,
                        e2ee = E2eeCrypto.ALGO_ID,
                        e2eeNonce = nonce,
                        transport = "p2p",
                    ),
                )
                startPingLoop(transport)
                startLinkPingLoop(transport)
                scope.launch(Dispatchers.IO) {
                    delay(12_000L)
                    val stillUntrusted = synchronized(wsLock) {
                        activeP2pTransport === transport && !transport.trusted
                    }
                    if (stillUntrusted) {
                        transport.close()
                        onP2pDisconnected(transport, "Şifreli oturum zaman aşımına uğradı — tekrar deneyin")
                    }
                }
            } catch (ce: kotlinx.coroutines.CancellationException) {
                runCatching { udpSock?.close() }
                _p2pConnecting.value = false
                _p2pStatusHint.value = null
                throw ce
            } catch (e: Exception) {
                runCatching { udpSock?.close() }
                _p2pConnecting.value = false
                _p2pStatusHint.value = null
                autoReconnectPaused = false
                _lastError.value = e.message ?: "Uzaktan bağlantı kurulamadı"
            }
        }
    }

    fun disconnectRemoteP2p() {
        p2pConnectJob?.cancel()
        p2pConnectJob = null
        _p2pConnecting.value = false
        _p2pStatusHint.value = null
        val hadP2p = synchronized(wsLock) { activeP2pTransport != null }
        closeActiveP2p()
        if (hadP2p) {
            val remaining = synchronized(wsLock) { bestTrustedTransportLocked() }
            if (remaining == null) {
                resetSessionUiState()
                _connectionStatus.value = ConnectionStatus.SEARCHING
                _connectionPath.value = ConnectionPath.SEARCHING
                autoReconnectPaused = false
            } else {
                _connectionPath.value = remaining.connectionPath
                _connectionStatus.value = ConnectionStatus.CONNECTED
            }
        }
    }

    fun connectBluetooth(device: PairedDevice?, btAddress: String, btName: String) {
        val cleanAddr = btAddress.trim().uppercase()
        if (cleanAddr.isEmpty()) return
        if (_btConnecting.value) return

        btConnectJob?.cancel()
        _btConnecting.value = true
        _btConnectingAddress.value = cleanAddr
        _lastError.value = null
        _pairingNotice.value = null

        val pairedTarget = device ?: pairedStore.getByBtAddress(cleanAddr)

        btConnectJob = scope.launch(Dispatchers.IO) {
            var session: BtRfcommSession? = null
            var btTransportRef: BtTransport? = null
            try {
                session = BtRfcommSession.connect(
                    context = appContext,
                    address = cleanAddr,
                    onFrame = { raw ->
                        val t = btTransportRef ?: return@connect
                        handleIncomingBtFrame(t, raw)
                    },
                    onClosed = { err ->
                        val t = btTransportRef ?: return@connect
                        onBtDisconnected(t, err)
                    },
                )
                if (!isActive) {
                    session.close()
                    return@launch
                }
                val transport = BtTransport(session)
                btTransportRef = transport
                val nonce = E2eeCrypto.generateNonceHex()
                val alreadyHigherTrusted: Boolean
                synchronized(wsLock) {
                    closeActiveBtLocked()?.close()
                    activeBtTransport = transport
                    localBtE2eeNonce = nonce
                    peerBtE2eeNonce = null
                    lastBtPongElapsedMs = SystemClock.elapsedRealtime()
                    if (pairedTarget != null) {
                        remoteDeviceId = pairedTarget.deviceId
                        remoteDeviceName = pairedTarget.deviceName
                        targetDeviceId = pairedTarget.deviceId
                    } else if (btName.isNotBlank()) {
                        remoteDeviceName = btName
                    }
                    alreadyHigherTrusted = bestTrustedTransportLocked()?.let {
                        it.connectionPath.priority > ConnectionPath.BLUETOOTH.priority
                    } == true
                    if (!alreadyHigherTrusted) {
                        activeSocketConnected = true
                        sessionTrustedFlag = false
                        _sessionTrusted.value = false
                    }
                }
                if (alreadyHigherTrusted) {
                    closeActiveBt()
                    _btConnecting.value = false
                    _btConnectingAddress.value = null
                    return@launch
                }
                _connectionStatus.value = ConnectionStatus.CONNECTING
                _connectedPeerName.value = pairedTarget?.deviceName ?: btName.ifBlank { session.remoteName }

                val sentHello = transport.sendTextControl(
                    ProtocolCodec.encodeHello(
                        deviceId = identity.deviceId,
                        deviceName = identity.deviceName,
                        pairToken = pairedTarget?.pairToken,
                        wifiBand = "unknown",
                        linkSpeedMbps = null,
                        wifiStandard = "bt",
                        rttMs = _rttMs.value,
                        e2ee = E2eeCrypto.ALGO_ID,
                        e2eeNonce = nonce,
                        transport = ConnectionPath.BLUETOOTH.wireName,
                    ),
                )
                if (!sentHello) {
                    throw java.io.IOException("Bluetooth başlangıç mesajı gönderilemedi")
                }
                startPingLoop(transport)
                startLinkPingLoop(transport)
                scope.launch(Dispatchers.IO) {
                    delay(12_000L)
                    val stillUntrusted = synchronized(wsLock) {
                        activeBtTransport === transport &&
                            !transport.trusted &&
                            pairingTransport !== transport
                    }
                    if (stillUntrusted && _activePairChallenge.value == null) {
                        transport.close()
                        onBtDisconnected(transport, "Bluetooth şifreli oturum zaman aşımına uğradı")
                    }
                }
            } catch (ce: kotlinx.coroutines.CancellationException) {
                runCatching { session?.close() }
                _btConnecting.value = false
                _btConnectingAddress.value = null
                throw ce
            } catch (e: Exception) {
                runCatching { session?.close() }
                closeActiveBt()
                _btConnecting.value = false
                _btConnectingAddress.value = null
                _lastError.value = e.message ?: "Bluetooth bağlantısı kurulamadı"
                if (synchronized(wsLock) { bestTrustedTransportLocked() == null }) {
                    _connectionStatus.value = ConnectionStatus.SEARCHING
                    _connectionPath.value = ConnectionPath.SEARCHING
                }
            }
        }
    }

    fun disconnectBluetooth() {
        BtRfcommSession.abortPendingConnect()
        btConnectJob?.cancel()
        btConnectJob = null
        _btConnecting.value = false
        _btConnectingAddress.value = null
        val hadBt = synchronized(wsLock) { activeBtTransport != null }
        closeActiveBt()
        if (hadBt) {
            val remaining = synchronized(wsLock) { bestTrustedTransportLocked() }
            if (remaining == null) {
                resetSessionUiState()
                _connectionStatus.value = ConnectionStatus.SEARCHING
                _connectionPath.value = ConnectionPath.SEARCHING
                autoReconnectPaused = false
            } else {
                _connectionPath.value = remaining.connectionPath
                _connectionStatus.value = ConnectionStatus.CONNECTED
            }
        }
    }

    fun selectPairingNumber(number: Int) {
        val challenge = _activePairChallenge.value ?: return
        if (challenge.submitting) return
        _activePairChallenge.value = challenge.copy(submitting = true)
        val target = synchronized(wsLock) { pairingTransport ?: bestOpenTransportLocked() }
        target?.sendTextControl(ProtocolCodec.encodePairResponseSelect(challenge.challengeId, number))
    }

    fun cancelPairing() {
        val challenge = _activePairChallenge.value
        pairingTimerJob?.cancel()
        pairingTimerJob = null
        _activePairChallenge.value = null
        val target = synchronized(wsLock) {
            val pt = pairingTransport
            pairingTransport = null
            pt ?: bestOpenTransportLocked()
        }
        if (challenge != null) {
            target?.sendTextControl(ProtocolCodec.encodePairResponseCancel(challenge.challengeId))
        }
        autoReconnectPaused = true
        connectLoopJob?.cancel()
        connectLoopJob = null
        if (target != null) {
            closeTransport(target)
        } else {
            closeActiveUsb()
            closeActiveSocket()
            closeActiveBt()
        }
        _btConnecting.value = false
        _btConnectingAddress.value = null
        if (synchronized(wsLock) { bestTrustedTransportLocked() == null }) {
            _connectionStatus.value = ConnectionStatus.SEARCHING
            _connectionPath.value = ConnectionPath.SEARCHING
        }
        _pairingNotice.value = "Eşleşme iptal edildi"
    }

    fun unpairDevice(deviceId: String) {
        val removed = pairedStore.removePaired(deviceId)
        if (removed) {
            _pairedDevices.value = pairedStore.listAll()
        }
        val isActiveTarget = synchronized(wsLock) {
            remoteDeviceId == deviceId || targetDeviceId == deviceId || usbTargetDeviceId == deviceId
        }
        if (isActiveTarget) {
            autoReconnectPaused = true
            connectLoopJob?.cancel()
            connectLoopJob = null
            mediaFailoverGraceJob?.cancel()
            mediaFailoverGraceJob = null
            _activePairChallenge.value = null
            closeActiveUsb()
            closeActiveSocket()
            closeActiveP2p()
            closeActiveBt()
            resetSessionUiState()
            _connectionStatus.value = ConnectionStatus.SEARCHING
            _connectionPath.value = ConnectionPath.SEARCHING
        }
    }

    fun createOrUpdateImmediate(
        id: String?,
        title: String,
        body: String,
        color: NoteColor,
        pinned: Boolean,
    ): NoteCard {
        if (id != null) {
            typingDebounceJobs.remove(id)?.cancel()
        }
        val saved = store.upsertLocal(
            id = id,
            title = title,
            body = body,
            color = color,
            pinned = pinned,
        )
        _notes.value = store.activeNotes()
        sendFrameIfTrusted(ProtocolCodec.encodeNoteUpsert(saved))
        _lastSyncAtMs.value = System.currentTimeMillis()
        return saved
    }

    fun scheduleDebouncedUpsert(
        id: String,
        title: String,
        body: String,
        color: NoteColor,
        pinned: Boolean,
    ) {
        typingDebounceJobs.remove(id)?.cancel()
        val job = scope.launch {
            delay(ProtocolConstants.TYPING_DEBOUNCE_MS)
            val saved = store.upsertLocal(
                id = id,
                title = title,
                body = body,
                color = color,
                pinned = pinned,
            )
            _notes.value = store.activeNotes()
            sendFrameIfTrusted(ProtocolCodec.encodeNoteUpsert(saved))
            _lastSyncAtMs.value = System.currentTimeMillis()
        }
        typingDebounceJobs[id] = job
    }

    fun deleteNote(id: String) {
        typingDebounceJobs.remove(id)?.cancel()
        val tombstone = store.deleteLocal(id)
        _notes.value = store.activeNotes()
        sendFrameIfTrusted(
            ProtocolCodec.encodeNoteDelete(
                id = tombstone.id,
                lamport = tombstone.lamport,
                updatedAt = tombstone.updatedAt,
                updatedBy = tombstone.updatedBy,
            ),
        )
        _lastSyncAtMs.value = System.currentTimeMillis()
    }

    private data class EncodedImagePayload(
        val bytes: ByteArray,
        val mimeType: String,
        val width: Int,
        val height: Int,
    )

    private fun encodeImageFromUri(uri: Uri): EncodedImagePayload? {
        return try {
            val rawBytes = appContext.contentResolver.openInputStream(uri)?.use { it.readBytes() }
                ?: return null
            val opts = BitmapFactory.Options().apply { inJustDecodeBounds = true }
            BitmapFactory.decodeByteArray(rawBytes, 0, rawBytes.size, opts)
            if (opts.outWidth <= 0 || opts.outHeight <= 0) return null

            var sampleSize = 1
            val maxDim = 1920
            while (opts.outWidth / sampleSize > maxDim || opts.outHeight / sampleSize > maxDim) {
                sampleSize *= 2
            }
            val decodeOpts = BitmapFactory.Options().apply { inSampleSize = sampleSize }
            val bitmap = BitmapFactory.decodeByteArray(rawBytes, 0, rawBytes.size, decodeOpts)
                ?: return null

            val w = bitmap.width
            val h = bitmap.height
            var outBytes: ByteArray
            var mime: String
            if (_connectionPath.value == ConnectionPath.BLUETOOTH) {
                val jpgOut = ByteArrayOutputStream()
                bitmap.compress(Bitmap.CompressFormat.JPEG, 78, jpgOut)
                outBytes = jpgOut.toByteArray()
                mime = ClipboardStore.MIME_JPEG
            } else {
                val pngOut = ByteArrayOutputStream()
                bitmap.compress(Bitmap.CompressFormat.PNG, 100, pngOut)
                outBytes = pngOut.toByteArray()
                mime = ClipboardStore.MIME_PNG
                if (outBytes.size > ClipboardStore.MAX_IMAGE_BYTES) {
                    val jpgOut = ByteArrayOutputStream()
                    bitmap.compress(Bitmap.CompressFormat.JPEG, 86, jpgOut)
                    outBytes = jpgOut.toByteArray()
                    mime = ClipboardStore.MIME_JPEG
                }
            }
            bitmap.recycle()
            if (outBytes.size > ClipboardStore.MAX_IMAGE_BYTES) return null
            EncodedImagePayload(outBytes, mime, w, h)
        } catch (_: Exception) {
            null
        }
    }

    private fun registerClipboardListener() {
        mainHandler.post {
            try {
                clipboardManager?.addPrimaryClipChangedListener(clipboardListener)
            } catch (_: Exception) {
            }
        }
    }

    private fun unregisterClipboardListener() {
        mainHandler.post {
            try {
                clipboardManager?.removePrimaryClipChangedListener(clipboardListener)
            } catch (_: Exception) {
            }
        }
    }

    private fun registerScreenshotObserver() {
        if (screenshotObserver != null) return
        val observer = object : ContentObserver(mainHandler) {
            override fun onChange(selfChange: Boolean, uri: Uri?) {
                super.onChange(selfChange, uri)
                if (!_autoClipboardSync.value || !sessionTrustedFlag) return
                scope.launch(Dispatchers.IO) {
                    delay(350L) // Let MediaStore finish writing screenshot metadata
                    checkLatestScreenshot(uri)
                }
            }
        }
        screenshotObserver = observer
        try {
            appContext.contentResolver.registerContentObserver(
                MediaStore.Images.Media.EXTERNAL_CONTENT_URI,
                true,
                observer,
            )
        } catch (_: Exception) {
        }
    }

    private fun unregisterScreenshotObserver() {
        val observer = screenshotObserver ?: return
        screenshotObserver = null
        try {
            appContext.contentResolver.unregisterContentObserver(observer)
        } catch (_: Exception) {
        }
    }

    private fun checkLatestScreenshot(changedUri: Uri?) {
        try {
            val nowSec = System.currentTimeMillis() / 1000L
            val projection = buildList {
                add(MediaStore.Images.Media._ID)
                add(MediaStore.Images.Media.DISPLAY_NAME)
                add(MediaStore.Images.Media.DATE_ADDED)
                if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.Q) {
                    add(MediaStore.Images.Media.RELATIVE_PATH)
                    add(MediaStore.Images.Media.IS_PENDING)
                }
            }.toTypedArray()

            val queryUri = if (changedUri != null && changedUri.toString().startsWith(MediaStore.Images.Media.EXTERNAL_CONTENT_URI.toString())) {
                changedUri
            } else {
                MediaStore.Images.Media.EXTERNAL_CONTENT_URI
            }
            val sortOrder = "${MediaStore.Images.Media.DATE_ADDED} DESC"
            appContext.contentResolver.query(queryUri, projection, null, null, sortOrder)?.use { cursor ->
                if (!cursor.moveToFirst()) return
                val idIdx = cursor.getColumnIndex(MediaStore.Images.Media._ID)
                val nameIdx = cursor.getColumnIndex(MediaStore.Images.Media.DISPLAY_NAME)
                val dateIdx = cursor.getColumnIndex(MediaStore.Images.Media.DATE_ADDED)
                val relIdx = if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.Q) {
                    cursor.getColumnIndex(MediaStore.Images.Media.RELATIVE_PATH)
                } else -1
                val pendingIdx = if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.Q) {
                    cursor.getColumnIndex(MediaStore.Images.Media.IS_PENDING)
                } else -1

                if (pendingIdx >= 0 && cursor.getInt(pendingIdx) == 1) return
                val addedSec = if (dateIdx >= 0) cursor.getLong(dateIdx) else 0L
                if (nowSec - addedSec > 15L) return

                val name = if (nameIdx >= 0) cursor.getString(nameIdx).orEmpty() else ""
                val relPath = if (relIdx >= 0) cursor.getString(relIdx).orEmpty() else ""
                val combined = "$relPath $name".lowercase()
                val isScreenshot = combined.contains("screenshot") || combined.contains("ekran")
                if (!isScreenshot) return

                val mediaId = if (idIdx >= 0) cursor.getLong(idIdx) else return
                val itemUri = Uri.withAppendedPath(MediaStore.Images.Media.EXTERNAL_CONTENT_URI, mediaId.toString())
                val uriStr = itemUri.toString()
                if (uriStr == lastObservedScreenshotUri) return
                lastObservedScreenshotUri = uriStr

                pushClipboardImageUri(itemUri, label = "Ekran görüntüsü")
            }
        } catch (_: Exception) {
        }
    }

    private fun acquireMulticastLock() {
        try {
            val wifiManager =
                appContext.getSystemService(Context.WIFI_SERVICE) as? WifiManager ?: return
            val lock = multicastLock ?: wifiManager.createMulticastLock("senkron_lan_udp").apply {
                setReferenceCounted(false)
            }
            multicastLock = lock
            if (!lock.isHeld) {
                lock.acquire()
            }
        } catch (_: Exception) {
        }
    }

    private fun releaseMulticastLock() {
        try {
            if (multicastLock?.isHeld == true) {
                multicastLock?.release()
            }
        } catch (_: Exception) {
        }
    }

    private fun startUdpListener() {
        udpListenJob?.cancel()
        udpListenJob = scope.launch {
            while (isActive) {
                var socket: DatagramSocket? = null
                try {
                    socket = DatagramSocket(null).apply {
                        reuseAddress = true
                        broadcast = true
                        soTimeout = 1000
                        bind(InetSocketAddress(ProtocolConstants.UDP_PORT))
                    }
                    udpSocket = socket
                    val buffer = ByteArray(4096)
                    while (isActive) {
                        val packet = DatagramPacket(buffer, buffer.size)
                        try {
                            socket.receive(packet)
                        } catch (_: java.net.SocketTimeoutException) {
                            continue
                        }
                        val payload = String(packet.data, packet.offset, packet.length, Charsets.UTF_8)
                        val beacon = ProtocolCodec.decodeUdpBeacon(payload) ?: continue
                        if (beacon.deviceId == identity.deviceId) continue
                        val senderIp = packet.address?.hostAddress ?: continue
                        val peer = DiscoveredPeer(
                            deviceId = beacon.deviceId,
                            deviceName = beacon.deviceName,
                            platform = beacon.platform,
                            ip = senderIp,
                            wsPort = beacon.wsPort,
                            noteCount = beacon.noteCount,
                            lastSeenMs = SystemClock.elapsedRealtime(),
                        )
                        peerMap[peer.deviceId] = peer
                        publishDiscoveredPeers()

                        val nowElapsed = SystemClock.elapsedRealtime()
                        val isUsbBeacon = beacon.transportHint == ProtocolConstants.TRANSPORT_HINT_USB ||
                            UsbLinkMonitor.isInUsbSubnet(senderIp)

                        if (isUsbBeacon && beacon.platform == ProtocolConstants.PLATFORM_WINDOWS && beacon.wsPort > 0) {
                            val canTryUsb = synchronized(wsLock) { activeUsbTransport == null } &&
                                (nowElapsed - lastUsbUpgradeAttemptElapsedMs) >= 3_000L
                            if (canTryUsb) {
                                lastUsbUpgradeAttemptElapsedMs = nowElapsed
                                val ifaceName = UsbLinkMonitor.current().usbInterfaceName
                                val stdTag = if (ifaceName?.startsWith("ncm") == true) "usb_ncm" else "usb_rndis"
                                scope.launch(Dispatchers.IO) {
                                    openUsbWebSocket(peer.ip, peer.wsPort, peer.deviceName, peer.deviceId, stdTag)
                                }
                            }
                            continue
                        }

                        val hasLowerTrusted = synchronized(wsLock) {
                            activeUsbTransport == null &&
                                activeWsTransport == null &&
                                (activeP2pTransport?.trusted == true || activeBtTransport?.trusted == true)
                        }
                        val lowerLanUpgradeAllowed = hasLowerTrusted &&
                            pairedStore.getByDeviceId(beacon.deviceId) != null &&
                            connectLoopJob?.isActive != true &&
                            (nowElapsed - lastLanUpgradeAttemptElapsedMs) >= 10_000L
                        val shouldUpgradeToLan = beacon.platform == ProtocolConstants.PLATFORM_WINDOWS &&
                            beacon.wsPort > 0 &&
                            synchronized(wsLock) { activeUsbTransport == null && activeWsTransport == null } &&
                            (
                                (!autoReconnectPaused && !activeSocketConnected && targetIp.isNullOrBlank()) ||
                                    lowerLanUpgradeAllowed
                                )
                        if (shouldUpgradeToLan) {
                            if (lowerLanUpgradeAllowed) {
                                lastLanUpgradeAttemptElapsedMs = nowElapsed
                            }
                            autoReconnectPaused = false
                            ensureConnectingTo(peer.ip, peer.wsPort, peer.deviceName, peer.deviceId)
                        }
                    }
                } catch (_: Exception) {
                    delay(1000L)
                } finally {
                    try {
                        socket?.close()
                    } catch (_: Exception) {
                    }
                    if (udpSocket === socket) {
                        udpSocket = null
                    }
                }
            }
        }
    }

    private fun startUdpBroadcaster() {
        udpBroadcastJob?.cancel()
        udpBroadcastJob = scope.launch {
            var sendSocket: DatagramSocket? = null
            try {
                sendSocket = DatagramSocket().apply {
                    broadcast = true
                    reuseAddress = true
                }
                while (isActive) {
                    pruneStalePeers()
                    val beacon = UdpBeacon(
                        proto = ProtocolConstants.PROTO_VERSION,
                        deviceId = identity.deviceId,
                        deviceName = identity.deviceName,
                        platform = ProtocolConstants.PLATFORM_ANDROID,
                        wsPort = 0,
                        noteCount = store.activeNoteCount(),
                        ts = System.currentTimeMillis(),
                    )
                    val bytes = ProtocolCodec.encodeUdpBeacon(beacon).toByteArray(Charsets.UTF_8)
                    val targets = collectBroadcastAddresses()
                    for (addr in targets) {
                        try {
                            val packet = DatagramPacket(
                                bytes,
                                bytes.size,
                                addr,
                                ProtocolConstants.UDP_PORT,
                            )
                            sendSocket.send(packet)
                        } catch (_: Exception) {
                        }
                    }
                    delay(ProtocolConstants.UDP_BROADCAST_INTERVAL_MS)
                }
            } catch (_: Exception) {
            } finally {
                try {
                    sendSocket?.close()
                } catch (_: Exception) {
                }
            }
        }
    }

    private fun collectBroadcastAddresses(): List<InetAddress> {
        val result = LinkedHashSet<InetAddress>()
        try {
            result.add(InetAddress.getByName("255.255.255.255"))
        } catch (_: Exception) {
        }
        try {
            val interfaces = NetworkInterface.getNetworkInterfaces() ?: return result.toList()
            while (interfaces.hasMoreElements()) {
                val iface = interfaces.nextElement()
                if (!iface.isUp || iface.isLoopback) continue
                for (ifAddr in iface.interfaceAddresses) {
                    val broadcast = ifAddr.broadcast
                    if (broadcast is Inet4Address) {
                        result.add(broadcast)
                    }
                }
            }
        } catch (_: Exception) {
        }
        return result.toList()
    }

    private fun pruneStalePeers() {
        val now = SystemClock.elapsedRealtime()
        var removed = false
        val it = peerMap.entries.iterator()
        while (it.hasNext()) {
            val entry = it.next()
            if (now - entry.value.lastSeenMs > ProtocolConstants.PEER_STALE_MS) {
                it.remove()
                removed = true
            }
        }
        if (removed) {
            publishDiscoveredPeers()
        }
    }

    private fun publishDiscoveredPeers() {
        _discoveredPeers.value = peerMap.values
            .sortedWith(
                compareByDescending<DiscoveredPeer> { it.platform == ProtocolConstants.PLATFORM_WINDOWS }
                    .thenBy { it.deviceName },
            )
    }

    private fun ensureConnectingTo(
        ip: String,
        port: Int,
        name: String?,
        deviceId: String?,
        forceReconnect: Boolean = false,
    ) {
        synchronized(wsLock) {
            if (!forceReconnect && targetIp == ip && targetPort == port && connectLoopJob?.isActive == true) {
                return
            }
            targetIp = ip
            targetPort = port
            targetName = name
            targetDeviceId = deviceId
        }
        connectLoopJob?.cancel()
        connectLoopJob = scope.launch {
            while (isActive && started && !autoReconnectPaused) {
                // Pause LAN retries while ConnectionPath.USB is trusted, or while BT/P2P is active without local Wi-Fi/Ethernet
                val skipLanDial = synchronized(wsLock) {
                    activeUsbTransport?.trusted == true ||
                        ((activeP2pTransport?.trusted == true || activeBtTransport?.trusted == true) &&
                            !WifiLinkMonitor.hasWifiOrEthernet(appContext))
                }
                if (skipLanDial) {
                    delay(5_000L)
                    continue
                }
                val currentIp: String
                val currentPort: Int
                synchronized(wsLock) {
                    currentIp = targetIp ?: return@launch
                    currentPort = targetPort
                }
                val closedSignal = CompletableDeferred<Unit>()
                openWebSocket(currentIp, currentPort, closedSignal)
                closedSignal.await()
                if (!isActive || !started || autoReconnectPaused) break
                val hasOtherTrusted = synchronized(wsLock) {
                    activeUsbTransport?.trusted == true ||
                        activeP2pTransport?.trusted == true ||
                        activeBtTransport?.trusted == true
                }
                val delayMs = if (hasOtherTrusted) {
                    10_000L
                } else {
                    val d = reconnectBackoffMs
                    reconnectBackoffMs = (reconnectBackoffMs * 2L).coerceAtMost(2000L)
                    d
                }
                delay(delayMs)
            }
        }
    }

    private fun onUsbLinkStateChanged(usb: UsbLinkState) {
        if (!started) return
        if (!usb.cableAttached && !usb.tetheringActive) {
            usbProbeJob?.cancel()
            usbProbeJob = null
            val hadUsb = synchronized(wsLock) { activeUsbTransport != null }
            if (hadUsb) {
                scope.launch(Dispatchers.IO) {
                    closeActiveUsb()
                    handlePostUsbDisconnect()
                }
            }
            return
        }
        if (!usb.adbAvailable) {
            // Only dial ADB loopback when USB debugging (adb function) is active; RNDIS/NCM arrives via UDP beacon
            return
        }
        if (usbProbeJob?.isActive == true) return
        usbProbeJob = scope.launch(Dispatchers.IO) {
            var missDelayMs = 2_500L
            while (isActive && started) {
                val cur = UsbLinkMonitor.current()
                if (!cur.cableAttached || !cur.adbAvailable) break
                val hasUsb = synchronized(wsLock) { activeUsbTransport != null }
                if (!hasUsb) {
                    // Dial WebSocket directly (600ms connect timeout) to avoid empty raw-TCP handshake noise on Desktop
                    val closed = CompletableDeferred<Unit>()
                    val attemptStart = SystemClock.elapsedRealtime()
                    val knownId = synchronized(wsLock) { remoteDeviceId ?: targetDeviceId }
                    val knownPeer = knownId?.let { pairedStore.getByDeviceId(it) }
                    openUsbWebSocket(
                        ip = "127.0.0.1",
                        port = ProtocolConstants.WS_PORT,
                        name = knownPeer?.deviceName,
                        deviceId = knownPeer?.deviceId,
                        wifiStandardTag = "usb_adb",
                        closedSignal = closed,
                    )
                    closed.await()
                    val elapsed = SystemClock.elapsedRealtime() - attemptStart
                    if (elapsed < 1_500L) {
                        delay(missDelayMs)
                        missDelayMs = (missDelayMs * 2L).coerceAtMost(10_000L)
                        continue
                    } else {
                        missDelayMs = 2_500L
                    }
                }
                delay(5_000L)
            }
        }
    }

    private fun openUsbWebSocket(
        ip: String,
        port: Int,
        name: String?,
        deviceId: String?,
        wifiStandardTag: String,
        closedSignal: CompletableDeferred<Unit>? = null,
    ) {
        synchronized(wsLock) {
            if (activeUsbTransport != null) {
                closedSignal?.complete(Unit)
                return
            }
            usbTargetIp = ip
            usbTargetPort = port
            usbTargetName = name
            usbTargetDeviceId = deviceId
            usbWifiStandardTag = wifiStandardTag
        }
        val url = "ws://$ip:$port/ws"
        val request = Request.Builder().url(url).build()
        val client = if (ip == "127.0.0.1") usbProbeHttpClient else httpClient

        synchronized(wsLock) {
            val ws = client.newWebSocket(
                request,
                object : WebSocketListener() {
                    override fun onOpen(webSocket: WebSocket, response: Response) {
                        val token: String?
                        val nonce = E2eeCrypto.generateNonceHex()
                        val transport: WsTransport
                        val stdTag: String
                        synchronized(wsLock) {
                            val current = activeUsbTransport
                            if (current == null || current.webSocket !== webSocket) {
                                webSocket.close(1000, "Replaced")
                                return
                            }
                            transport = current
                            localUsbE2eeNonce = nonce
                            peerUsbE2eeNonce = null
                            lastUsbPongElapsedMs = SystemClock.elapsedRealtime()
                            stdTag = usbWifiStandardTag
                            if (bestTrustedTransportLocked() == null) {
                                activeSocketConnected = true
                                sessionTrustedFlag = false
                                _sessionTrusted.value = false
                            }
                            val effectiveId = usbTargetDeviceId
                                ?: remoteDeviceId
                                ?: targetDeviceId
                                ?: peerMap.values.firstOrNull { it.ip == ip }?.deviceId
                                ?: pairedStore.listAll().singleOrNull()?.deviceId
                            token = pairedStore.findTokenForTarget(effectiveId, ip)
                        }
                        webSocket.send(
                            ProtocolCodec.encodeHello(
                                deviceId = identity.deviceId,
                                deviceName = identity.deviceName,
                                pairToken = token,
                                wifiBand = "unknown",
                                linkSpeedMbps = 480,
                                wifiStandard = stdTag,
                                rttMs = _rttMs.value,
                                e2ee = E2eeCrypto.ALGO_ID,
                                e2eeNonce = nonce,
                                transport = ConnectionPath.USB.wireName,
                            ),
                        )
                        startPingLoop(transport)
                        startLinkPingLoop(transport)
                    }

                    override fun onMessage(webSocket: WebSocket, text: String) {
                        val transport = synchronized(wsLock) {
                            activeUsbTransport?.takeIf { it.webSocket === webSocket }
                        } ?: return
                        handleIncomingTextFrame(transport, text, fromEncryptedEnvelope = false)
                    }

                    override fun onMessage(webSocket: WebSocket, bytes: ByteString) {
                        val transport = synchronized(wsLock) {
                            activeUsbTransport?.takeIf { it.webSocket === webSocket }
                        } ?: return
                        handleIncomingWsBinary(transport, bytes)
                    }

                    override fun onClosing(webSocket: WebSocket, code: Int, reason: String) {
                        webSocket.close(1000, null)
                    }

                    override fun onClosed(webSocket: WebSocket, code: Int, reason: String) {
                        onUsbSocketDisconnected(webSocket, null, closedSignal)
                    }

                    override fun onFailure(webSocket: WebSocket, t: Throwable, response: Response?) {
                        onUsbSocketDisconnected(webSocket, t.message ?: "USB bağlantısı kesildi", closedSignal)
                    }
                },
            )
            activeUsbTransport = WsTransport(ws, connectionPath = ConnectionPath.USB)
        }
    }

    private fun openWebSocket(
        ip: String,
        port: Int,
        closedSignal: CompletableDeferred<Unit>,
    ) {
        closeActiveSocket()
        val hasOtherTrusted = synchronized(wsLock) { bestTrustedTransportLocked() != null }
        if (!hasOtherTrusted) {
            _connectionStatus.value = ConnectionStatus.CONNECTING
            _connectionPath.value = ConnectionPath.SEARCHING
            _connectedPeerIp.value = "$ip:$port"
            if (!targetName.isNullOrBlank()) {
                _connectedPeerName.value = targetName
            }
        }

        val url = "ws://$ip:$port/ws"
        val request = Request.Builder().url(url).build()

        synchronized(wsLock) {
            val ws = httpClient.newWebSocket(
                request,
                object : WebSocketListener() {
                    override fun onOpen(webSocket: WebSocket, response: Response) {
                        val token: String?
                        val nonce = E2eeCrypto.generateNonceHex()
                        val transport: WsTransport
                        synchronized(wsLock) {
                            val current = activeWsTransport
                            if (current == null || current.webSocket !== webSocket) {
                                webSocket.close(1000, "Replaced")
                                return
                            }
                            transport = current
                            localWsE2eeNonce = nonce
                            peerWsE2eeNonce = null
                            lastWsPongElapsedMs = SystemClock.elapsedRealtime()
                            if (bestTrustedTransportLocked() == null) {
                                activeSocketConnected = true
                                sessionTrustedFlag = false
                                _sessionTrusted.value = false
                            }
                            reconnectBackoffMs = 300L
                            val effectiveId = targetDeviceId ?: peerMap.values.firstOrNull { it.ip == ip }?.deviceId
                            token = pairedStore.findTokenForTarget(effectiveId, ip)
                        }
                        _lastError.value = null
                        val linkInfo = WifiLinkMonitor.readCurrentLinkInfo(appContext).also {
                            _wifiLinkInfo.value = it
                        }
                        webSocket.send(
                            ProtocolCodec.encodeHello(
                                deviceId = identity.deviceId,
                                deviceName = identity.deviceName,
                                pairToken = token,
                                wifiBand = linkInfo.band,
                                linkSpeedMbps = linkInfo.linkSpeedMbps,
                                wifiStandard = linkInfo.standard,
                                rttMs = _rttMs.value,
                                e2ee = E2eeCrypto.ALGO_ID,
                                e2eeNonce = nonce,
                                transport = ConnectionPath.LAN.wireName,
                            ),
                        )
                        startPingLoop(transport)
                        startLinkPingLoop(transport)
                    }

                    override fun onMessage(webSocket: WebSocket, text: String) {
                        val transport = synchronized(wsLock) {
                            activeWsTransport?.takeIf { it.webSocket === webSocket }
                        } ?: drainingTransports.firstOrNull { (it as? WsTransport)?.webSocket === webSocket } as? WsTransport
                            ?: return
                        handleIncomingTextFrame(transport, text, fromEncryptedEnvelope = false)
                    }

                    override fun onMessage(webSocket: WebSocket, bytes: ByteString) {
                        val transport = synchronized(wsLock) {
                            activeWsTransport?.takeIf { it.webSocket === webSocket }
                        } ?: drainingTransports.firstOrNull { (it as? WsTransport)?.webSocket === webSocket } as? WsTransport
                            ?: return
                        handleIncomingWsBinary(transport, bytes)
                    }

                    override fun onClosing(webSocket: WebSocket, code: Int, reason: String) {
                        webSocket.close(1000, null)
                    }

                    override fun onClosed(webSocket: WebSocket, code: Int, reason: String) {
                        onSocketDisconnected(webSocket, null, closedSignal)
                    }

                    override fun onFailure(webSocket: WebSocket, t: Throwable, response: Response?) {
                        onSocketDisconnected(webSocket, t.message ?: "Bağlantı kesildi", closedSignal)
                    }
                },
            )
            activeWsTransport = WsTransport(ws, connectionPath = ConnectionPath.LAN)
        }
    }

    private fun handleIncomingWsBinary(transport: WsTransport, bytes: ByteString) {
        val raw = bytes.toByteArray()
        if (E2eeCrypto.isSkenFrame(raw)) {
            val e2ee = transport.e2eeSession ?: return
            val dec = e2ee.decrypt(raw) ?: return
            when (dec.innerType) {
                E2eeCrypto.INNER_JSON -> {
                    handleIncomingTextFrame(
                        transport,
                        String(dec.payload, Charsets.UTF_8),
                        fromEncryptedEnvelope = true,
                    )
                }
                E2eeCrypto.INNER_FILE_CHUNK -> {
                    if (transport.trusted) {
                        fileTransferManager.handleBinaryChunk(dec.payload.toByteString())
                    }
                }
                E2eeCrypto.INNER_SKSC -> {
                    if (transport.trusted) {
                        handleIncomingScreenBytes(dec.payload.toByteString())
                    }
                }
                E2eeCrypto.INNER_SKAU -> {
                    if (transport.trusted) {
                        audioPlayer.handleSkauFrame(dec.payload)
                    }
                }
            }
            return
        }
        // Plaintext binary fallback allowed ONLY on non-mandatory LAN when E2EE is not active AND this transport is trusted
        if (transport.e2eeMandatory || transport.e2eeSession != null || !transport.trusted) return
        if (ScreenFrameCodec.isScreenFrame(bytes)) {
            handleIncomingScreenBytes(bytes)
            return
        }
        if (AudioStreamPlayer.isSkauFrame(raw)) {
            audioPlayer.handleSkauFrame(raw)
            return
        }
        fileTransferManager.handleBinaryChunk(bytes)
    }

    private fun handleIncomingScreenBytes(bytes: ByteString) {
        if (!ScreenFrameCodec.isScreenFrame(bytes)) return
        val codec = ScreenFrameCodec.peekCodec(bytes)
        val source = ScreenFrameCodec.peekSource(bytes)
        if (source == ScreenFrameCodec.SOURCE_WINDOWS && codec == ScreenFrameCodec.CODEC_H264) {
            _activePcCodec.value = "h264"
            _viewingPcScreen.value = true
            h264Decoder.enqueueFrame(bytes)
            return
        }
        if (source == ScreenFrameCodec.SOURCE_WINDOWS && codec == ScreenFrameCodec.CODEC_JPEG) {
            _activePcCodec.value = "jpeg"
            // Never block reader thread with JPEG decode; keep only latest frame
            latestIncomingScreenFrame.set(bytes)
            screenDecodeSignal.trySend(Unit)
        }
    }

    private fun handleIncomingP2pReliable(transport: P2pTransport, raw: ByteArray) {
        val activeOrDraining = synchronized(wsLock) { activeP2pTransport === transport } ||
            drainingTransports.contains(transport)
        if (!activeOrDraining) return
        if (E2eeCrypto.isSkenFrame(raw)) {
            val e2ee = transport.e2eeSession ?: return
            val dec = e2ee.decrypt(raw) ?: return
            when (dec.innerType) {
                E2eeCrypto.INNER_JSON -> {
                    handleIncomingTextFrame(
                        transport,
                        String(dec.payload, Charsets.UTF_8),
                        fromEncryptedEnvelope = true,
                    )
                }
                E2eeCrypto.INNER_FILE_CHUNK -> {
                    if (transport.trusted) {
                        fileTransferManager.handleBinaryChunk(dec.payload.toByteString())
                    }
                }
            }
            return
        }
        val jsonText = runCatching { String(raw, Charsets.UTF_8) }.getOrNull() ?: return
        handleIncomingTextFrame(transport, jsonText, fromEncryptedEnvelope = false)
    }

    private fun handleIncomingP2pMedia(transport: P2pTransport, kind: Int, raw: ByteArray) {
        if (synchronized(wsLock) { activeP2pTransport !== transport }) return
        if (!transport.trusted) return
        val e2ee = transport.e2eeSession ?: return // E2EE mandatory on WAN SKP2
        val dec = e2ee.decrypt(raw) ?: return
        when {
            kind == 1 && dec.innerType == E2eeCrypto.INNER_SKSC -> {
                handleIncomingScreenBytes(dec.payload.toByteString())
            }
            kind == 2 && dec.innerType == E2eeCrypto.INNER_SKAU -> {
                audioPlayer.handleSkauFrame(dec.payload)
            }
        }
    }

    private fun handleIncomingBtFrame(transport: BtTransport, raw: ByteArray) {
        val activeOrDraining = synchronized(wsLock) { activeBtTransport === transport } ||
            drainingTransports.contains(transport)
        if (!activeOrDraining) return
        if (E2eeCrypto.isSkenFrame(raw)) {
            val e2ee = transport.e2eeSession ?: return
            val dec = e2ee.decrypt(raw) ?: return
            when (dec.innerType) {
                E2eeCrypto.INNER_JSON -> {
                    handleIncomingTextFrame(
                        transport,
                        String(dec.payload, Charsets.UTF_8),
                        fromEncryptedEnvelope = true,
                    )
                }
                E2eeCrypto.INNER_FILE_CHUNK -> {
                    if (transport.trusted) {
                        fileTransferManager.handleBinaryChunk(dec.payload.toByteString())
                    }
                }
                E2eeCrypto.INNER_SKSC -> {
                    if (transport.trusted) {
                        handleIncomingScreenBytes(dec.payload.toByteString())
                    }
                }
                // INNER_SKAU is never played over Bluetooth
            }
            return
        }
        if (raw.isNotEmpty() && raw[0] == '{'.code.toByte()) {
            val jsonText = runCatching { String(raw, Charsets.UTF_8) }.getOrNull() ?: return
            handleIncomingTextFrame(transport, jsonText, fromEncryptedEnvelope = false)
        }
    }

    private fun onBtDisconnected(transport: BtTransport, errorMsg: String?) {
        drainingTransports.remove(transport)
        var lostAll = false
        var fallback: SyncSessionTransport? = null
        synchronized(wsLock) {
            if (pairingTransport === transport) {
                pairingTransport = null
                pairingTimerJob?.cancel()
                pairingTimerJob = null
                _activePairChallenge.value = null
            }
            if (activeBtTransport === transport) {
                activeBtTransport = null
                localBtE2eeNonce = null
                peerBtE2eeNonce = null
                btPingJob?.cancel()
                btPingJob = null
                btLinkPingJob?.cancel()
                btLinkPingJob = null
                fallback = bestTrustedTransportLocked()
                if (fallback == null && bestOpenTransportLocked() == null) {
                    lostAll = true
                    activeSocketConnected = false
                    sessionTrustedFlag = false
                    _sessionTrusted.value = false
                    pendingLinkPings.clear()
                    _connectedPeerDeviceId.value = null
                    _rttMs.value = null
                    _peerWifiLinkInfo.value = null
                    _connectionPath.value = ConnectionPath.SEARCHING
                    _connectionStatus.value = if (errorMsg != null) ConnectionStatus.ERROR else ConnectionStatus.SEARCHING
                    if (errorMsg != null) _lastError.value = errorMsg
                }
            }
        }
        _btConnecting.value = false
        _btConnectingAddress.value = null
        if (lostAll) {
            resetSessionUiState()
            autoReconnectPaused = false
        } else if (fallback != null) {
            _connectionPath.value = fallback!!.connectionPath
            _connectionStatus.value = ConnectionStatus.CONNECTED
        }
    }

    private fun onUsbSocketDisconnected(
        webSocket: WebSocket,
        errorMsg: String?,
        closedSignal: CompletableDeferred<Unit>?,
    ) {
        var wasUsb = false
        var fallback: SyncSessionTransport? = null
        drainingTransports.removeIf { t ->
            val ws = t as? WsTransport
            if (ws != null && ws.webSocket === webSocket) {
                ws.markClosed()
                true
            } else {
                false
            }
        }
        synchronized(wsLock) {
            (pairingTransport as? WsTransport)?.takeIf { it.webSocket === webSocket }?.let {
                it.markClosed()
                pairingTransport = null
                pairingTimerJob?.cancel()
                pairingTimerJob = null
                _activePairChallenge.value = null
            }
            activeUsbTransport?.takeIf { it.webSocket === webSocket }?.let {
                it.markClosed()
                wasUsb = true
                activeUsbTransport = null
                localUsbE2eeNonce = null
                peerUsbE2eeNonce = null
                usbPingJob?.cancel()
                usbPingJob = null
                usbLinkPingJob?.cancel()
                usbLinkPingJob = null
                fallback = bestTrustedTransportLocked()
                if (fallback == null && bestOpenTransportLocked() == null) {
                    activeSocketConnected = false
                    sessionTrustedFlag = false
                    _sessionTrusted.value = false
                    pendingLinkPings.clear()
                    _connectedPeerDeviceId.value = null
                    _rttMs.value = null
                    _peerWifiLinkInfo.value = null
                    _connectionPath.value = ConnectionPath.SEARCHING
                    _connectionStatus.value = ConnectionStatus.SEARCHING
                    if (errorMsg != null && !autoReconnectPaused) {
                        _lastError.value = errorMsg
                    }
                }
            }
        }
        if (wasUsb) {
            if (fallback != null) {
                _connectionPath.value = fallback!!.connectionPath
                _connectionStatus.value = ConnectionStatus.CONNECTED
            } else {
                handlePostUsbDisconnect()
            }
        }
        closedSignal?.complete(Unit)
    }

    private fun handlePostUsbDisconnect() {
        val fallback = synchronized(wsLock) { bestTrustedTransportLocked() }
        if (fallback != null) {
            _connectionPath.value = fallback.connectionPath
            _connectionStatus.value = ConnectionStatus.CONNECTED
            return
        }
        // Match the previously connected remoteDeviceId's saved LAN IP (never blind firstOrNull across multi-PC)
        val matchedDevice = synchronized(wsLock) { remoteDeviceId ?: usbTargetDeviceId ?: targetDeviceId }
            ?.let { pairedStore.getByDeviceId(it) }
            ?: pairedStore.listAll().singleOrNull()
        val lanIp = matchedDevice?.lastIp?.takeIf { it.isNotBlank() && it != "127.0.0.1" && !UsbLinkMonitor.isInUsbSubnet(it) }
            ?: targetIp?.takeIf { it.isNotBlank() && it != "127.0.0.1" && !UsbLinkMonitor.isInUsbSubnet(it) }
        if (!lanIp.isNullOrBlank() && WifiLinkMonitor.hasWifiOrEthernet(appContext)) {
            autoReconnectPaused = false
            reconnectBackoffMs = 200L
            ensureConnectingTo(
                ip = lanIp,
                port = ProtocolConstants.WS_PORT,
                name = matchedDevice?.deviceName ?: targetName,
                deviceId = matchedDevice?.deviceId ?: targetDeviceId,
                forceReconnect = true,
            )
        }
        scheduleMediaFailoverGraceOrReset(fromUsb = true)
    }

    private fun scheduleMediaFailoverGraceOrReset(fromUsb: Boolean) {
        val hasActiveMedia = _viewingPcScreen.value ||
            _secondDisplayState.value?.active == true ||
            screenCaptureManager.isRunning() ||
            _audioEnabled.value
        if (!hasActiveMedia || !fromUsb) {
            mediaFailoverGraceJob?.cancel()
            mediaFailoverGraceJob = null
            resetSessionUiState()
            return
        }
        // 3.0s media failover grace so USB unplug -> Wi-Fi reconnect preserves screen & audio smoothly
        mediaFailoverGraceJob?.cancel()
        mediaFailoverGraceJob = scope.launch(Dispatchers.IO) {
            delay(3_000L)
            val recovered = synchronized(wsLock) { bestTrustedTransportLocked() != null }
            if (!recovered) {
                resetSessionUiState()
            }
        }
    }

    private fun onP2pDisconnected(transport: P2pTransport, errorMsg: String?) {
        var wasActiveP2p = false
        var fallback: SyncSessionTransport? = null
        drainingTransports.remove(transport)
        synchronized(wsLock) {
            if (pairingTransport === transport) {
                pairingTransport = null
                pairingTimerJob?.cancel()
                pairingTimerJob = null
                _activePairChallenge.value = null
            }
            if (activeP2pTransport === transport) {
                activeP2pTransport = null
                localP2pE2eeNonce = null
                peerP2pE2eeNonce = null
                p2pPingJob?.cancel()
                p2pPingJob = null
                p2pLinkPingJob?.cancel()
                p2pLinkPingJob = null
                fallback = bestTrustedTransportLocked()
                if (fallback == null && bestOpenTransportLocked() == null) {
                    wasActiveP2p = true
                    activeSocketConnected = false
                    sessionTrustedFlag = false
                    _sessionTrusted.value = false
                    pendingLinkPings.clear()
                    _connectedPeerDeviceId.value = null
                    _rttMs.value = null
                    _peerWifiLinkInfo.value = null
                    _connectionPath.value = ConnectionPath.SEARCHING
                    _connectionStatus.value = if (errorMsg != null) ConnectionStatus.ERROR else ConnectionStatus.SEARCHING
                    if (errorMsg != null) _lastError.value = errorMsg
                }
            }
        }
        _p2pConnecting.value = false
        _p2pStatusHint.value = null
        if (wasActiveP2p) {
            resetSessionUiState()
            autoReconnectPaused = false
        } else if (fallback != null) {
            _connectionPath.value = fallback!!.connectionPath
            _connectionStatus.value = ConnectionStatus.CONNECTED
        }
    }

    private fun startScreenDecoderLoop() {
        if (screenDecoderJob?.isActive == true) return
        screenDecoderJob = scope.launch(Dispatchers.Default) {
            for (signal in screenDecodeSignal) {
                if (!isActive) break
                val bytes = latestIncomingScreenFrame.getAndSet(null) ?: continue
                if (!sessionTrustedFlag) continue
                handleIncomingScreenFrame(bytes)
            }
        }
    }

    private fun handleIncomingScreenFrame(bytes: ByteString) {
        val packet = ScreenFrameCodec.decodeFrame(bytes) ?: return
        if (packet.codec != ScreenFrameCodec.CODEC_JPEG || packet.source != ScreenFrameCodec.SOURCE_WINDOWS) {
            return
        }
        val bitmap = try {
            BitmapFactory.decodeByteArray(packet.jpegBytes, 0, packet.jpegBytes.size, screenDecodeOptions)
        } catch (_: Throwable) {
            null
        } ?: return

        val nowElapsed = SystemClock.elapsedRealtime()
        val measuredFps = synchronized(rxScreenFrameTimestamps) {
            rxScreenFrameTimestamps.addLast(nowElapsed)
            while (rxScreenFrameTimestamps.isNotEmpty() && nowElapsed - rxScreenFrameTimestamps.first() > 1000L) {
                rxScreenFrameTimestamps.removeFirst()
            }
            rxScreenFrameTimestamps.size
        }

        _viewingPcScreen.value = true
        _remoteScreenFrame.value = RemoteScreenFrame(
            bitmap = bitmap,
            width = if (packet.width > 0) packet.width else bitmap.width,
            height = if (packet.height > 0) packet.height else bitmap.height,
            timestampMs = packet.timestampMs,
            measuredFps = measuredFps,
            latencyMs = _rttMs.value,
        )
    }

    private fun onSocketDisconnected(
        webSocket: WebSocket,
        errorMsg: String?,
        closedSignal: CompletableDeferred<Unit>,
    ) {
        var wasThisSocket = false
        var fallback: SyncSessionTransport? = null
        drainingTransports.removeIf { t ->
            val ws = t as? WsTransport
            if (ws != null && ws.webSocket === webSocket) {
                ws.markClosed()
                true
            } else {
                false
            }
        }
        synchronized(wsLock) {
            (pairingTransport as? WsTransport)?.takeIf { it.webSocket === webSocket }?.let {
                it.markClosed()
                pairingTransport = null
                pairingTimerJob?.cancel()
                pairingTimerJob = null
                _activePairChallenge.value = null
            }
            activeWsTransport?.takeIf { it.webSocket === webSocket }?.let {
                it.markClosed()
                activeWsTransport = null
                localWsE2eeNonce = null
                peerWsE2eeNonce = null
                wsPingJob?.cancel()
                wsPingJob = null
                wsLinkPingJob?.cancel()
                wsLinkPingJob = null
                fallback = bestTrustedTransportLocked()
                if (fallback == null && bestOpenTransportLocked() == null) {
                    wasThisSocket = true
                    activeSocketConnected = false
                    sessionTrustedFlag = false
                    _sessionTrusted.value = false
                    pendingLinkPings.clear()
                    pairingTimerJob?.cancel()
                    pairingTimerJob = null
                    _activePairChallenge.value = null
                    _connectedPeerDeviceId.value = null
                    _rttMs.value = null
                    _peerWifiLinkInfo.value = null
                    _connectionPath.value = ConnectionPath.SEARCHING
                    _connectionStatus.value = if (errorMsg != null && !autoReconnectPaused) {
                        ConnectionStatus.ERROR
                    } else {
                        ConnectionStatus.SEARCHING
                    }
                    if (errorMsg != null && !autoReconnectPaused) {
                        _lastError.value = errorMsg
                    }
                }
            }
        }
        if (wasThisSocket) {
            resetSessionUiState()
        } else if (fallback != null) {
            _connectionPath.value = fallback!!.connectionPath
            _connectionStatus.value = ConnectionStatus.CONNECTED
        }
        closedSignal.complete(Unit)
    }

    private fun resetSessionUiState() {
        latestIncomingScreenFrame.set(null)
        h264Decoder.reset()
        audioPlayer.stop()
        _audioEnabled.value = false
        fileTransferManager.onDisconnected()
        screenCaptureManager.stopCapture(notify = false)
        _phoneScreenSharingActive.value = false
        _phoneScreenTelemetry.value = null
        _viewingPcScreen.value = false
        _secondDisplayState.value = null
        _remoteScreenFrame.value = null
        _remoteScreenStatus.value = null
        _h264RxTelemetry.value = null
        _activePcCodec.value = "h264"
        _pendingPhoneScreenRequest.value = null
        _pcDimmed.value = false
        SenkronForegroundService.downgradeFromMediaProjection(appContext)
    }

    private fun closeActiveUsb() {
        val old: WsTransport?
        synchronized(wsLock) {
            old = activeUsbTransport
            activeUsbTransport = null
            localUsbE2eeNonce = null
            peerUsbE2eeNonce = null
            usbPingJob?.cancel()
            usbPingJob = null
            usbLinkPingJob?.cancel()
            usbLinkPingJob = null
            syncFlagsAfterSlotRemovedLocked()
        }
        old?.close()
    }

    private fun closeActiveSocket() {
        val old: WsTransport?
        synchronized(wsLock) {
            old = activeWsTransport
            activeWsTransport = null
            localWsE2eeNonce = null
            peerWsE2eeNonce = null
            wsPingJob?.cancel()
            wsPingJob = null
            wsLinkPingJob?.cancel()
            wsLinkPingJob = null
            syncFlagsAfterSlotRemovedLocked()
        }
        old?.close()
    }

    private fun closeActiveP2p() {
        val old: P2pTransport?
        synchronized(wsLock) {
            old = activeP2pTransport
            activeP2pTransport = null
            localP2pE2eeNonce = null
            peerP2pE2eeNonce = null
            p2pPingJob?.cancel()
            p2pPingJob = null
            p2pLinkPingJob?.cancel()
            p2pLinkPingJob = null
            syncFlagsAfterSlotRemovedLocked()
        }
        old?.close()
    }

    private fun closeActiveBtLocked(): BtTransport? {
        val old = activeBtTransport
        activeBtTransport = null
        localBtE2eeNonce = null
        peerBtE2eeNonce = null
        btPingJob?.cancel()
        btPingJob = null
        btLinkPingJob?.cancel()
        btLinkPingJob = null
        return old
    }

    private fun closeActiveBt() {
        val old: BtTransport?
        synchronized(wsLock) {
            old = closeActiveBtLocked()
            syncFlagsAfterSlotRemovedLocked()
        }
        old?.close()
    }

    private fun syncFlagsAfterSlotRemovedLocked() {
        val remainingTrusted = bestTrustedTransportLocked()
        if (remainingTrusted != null) {
            activeSocketConnected = true
            sessionTrustedFlag = true
            _sessionTrusted.value = true
        } else if (bestOpenTransportLocked() == null) {
            activeSocketConnected = false
            sessionTrustedFlag = false
            _sessionTrusted.value = false
            _connectedPeerDeviceId.value = null
            _pcDimmed.value = false
            pendingLinkPings.clear()
            pairingTimerJob?.cancel()
            pairingTimerJob = null
        }
    }

    private fun closeTransport(transport: SyncSessionTransport) {
        when (transport.connectionPath) {
            ConnectionPath.USB -> closeActiveUsb()
            ConnectionPath.LAN -> closeActiveSocket()
            ConnectionPath.P2P -> closeActiveP2p()
            ConnectionPath.BLUETOOTH -> closeActiveBt()
            ConnectionPath.SEARCHING -> transport.close()
        }
    }

    private fun closeLowerPriorityTransports(winner: SyncSessionTransport): Boolean {
        val toClose = ArrayList<SyncSessionTransport>(3)
        synchronized(wsLock) {
            val rank = winner.connectionPath.priority
            if (activeWsTransport != null && activeWsTransport !== winner && ConnectionPath.LAN.priority < rank) {
                activeWsTransport?.let { toClose.add(it) }
                activeWsTransport = null
                localWsE2eeNonce = null
                peerWsE2eeNonce = null
                wsPingJob?.cancel()
                wsPingJob = null
                wsLinkPingJob?.cancel()
                wsLinkPingJob = null
            }
            if (activeP2pTransport != null && activeP2pTransport !== winner && ConnectionPath.P2P.priority < rank) {
                activeP2pTransport?.let { toClose.add(it) }
                activeP2pTransport = null
                localP2pE2eeNonce = null
                peerP2pE2eeNonce = null
                p2pPingJob?.cancel()
                p2pPingJob = null
                p2pLinkPingJob?.cancel()
                p2pLinkPingJob = null
            }
            if (activeBtTransport != null && activeBtTransport !== winner && ConnectionPath.BLUETOOTH.priority < rank) {
                closeActiveBtLocked()?.let { toClose.add(it) }
            }
        }
        if (toClose.isNotEmpty()) {
            if (fileTransferManager.hasActiveTransfers()) {
                // Defer closing lower-priority transport until active file transfers AND outbound queues drain (max 60s)
                drainingTransports.addAll(toClose)
                scope.launch(Dispatchers.IO) {
                    val deadline = SystemClock.elapsedRealtime() + 60_000L
                    while (
                        (fileTransferManager.hasActiveTransfers() || toClose.any { it.outboundQueueBytes() > 0L }) &&
                        SystemClock.elapsedRealtime() < deadline
                    ) {
                        delay(250L)
                    }
                    toClose.forEach { t ->
                        drainingTransports.remove(t)
                        runCatching { t.close() }
                    }
                }
            } else {
                toClose.forEach { it.close() }
            }
        }
        return toClose.isNotEmpty()
    }

    private fun isTransportActive(transport: SyncSessionTransport): Boolean {
        return synchronized(wsLock) {
            activeUsbTransport === transport ||
                activeWsTransport === transport ||
                activeP2pTransport === transport ||
                activeBtTransport === transport
        }
    }

    private fun startPingLoop(transport: SyncSessionTransport) {
        val intervalMs = when (transport.connectionPath) {
            ConnectionPath.USB -> ProtocolConstants.USB_PING_INTERVAL_MS
            else -> ProtocolConstants.PING_INTERVAL_MS
        }
        val job = scope.launch {
            if (transport.isP2p || transport.isBluetooth) {
                delay(intervalMs)
            }
            while (isActive) {
                if (!isTransportActive(transport)) break

                val nowElapsed = SystemClock.elapsedRealtime()
                when (transport.connectionPath) {
                    ConnectionPath.USB -> {
                        if (nowElapsed - lastUsbPongElapsedMs > ProtocolConstants.USB_PONG_TIMEOUT_MS) {
                            (transport as? WsTransport)?.webSocket?.cancel()
                            break
                        }
                    }
                    ConnectionPath.LAN -> {
                        if (nowElapsed - lastWsPongElapsedMs > 9000L) {
                            (transport as? WsTransport)?.webSocket?.cancel()
                            break
                        }
                    }
                    ConnectionPath.BLUETOOTH -> {
                        if (nowElapsed - lastBtPongElapsedMs > 12_000L) {
                            transport.close()
                            break
                        }
                    }
                    else -> Unit
                }
                val ts = System.currentTimeMillis()
                pendingPings[ts] = nowElapsed
                if (pendingPings.size > 16) {
                    val oldestKey = pendingPings.keys.minOrNull()
                    if (oldestKey != null) pendingPings.remove(oldestKey)
                }
                val pingJson = ProtocolCodec.encodePing(ts)
                val useE2ee = transport.trusted && (
                    transport.e2eeMandatory || (transport as? WsTransport)?.e2eeSession != null
                    )
                if (useE2ee) {
                    transport.sendEncryptedJson(pingJson)
                } else {
                    transport.sendTextControl(pingJson)
                }
                delay(intervalMs)
            }
        }
        when (transport.connectionPath) {
            ConnectionPath.USB -> {
                usbPingJob?.cancel()
                usbPingJob = job
            }
            ConnectionPath.LAN -> {
                wsPingJob?.cancel()
                wsPingJob = job
            }
            ConnectionPath.P2P -> {
                p2pPingJob?.cancel()
                p2pPingJob = job
            }
            ConnectionPath.BLUETOOTH -> {
                btPingJob?.cancel()
                btPingJob = job
            }
            ConnectionPath.SEARCHING -> job.cancel()
        }
    }

    private fun startLinkPingLoop(transport: SyncSessionTransport) {
        val job = scope.launch {
            while (isActive) {
                if (!isTransportActive(transport)) break

                _wifiLinkInfo.value = WifiLinkMonitor.readCurrentLinkInfo(appContext)
                val streamRunning = transport.trusted &&
                    (screenCaptureManager.isRunning() || _viewingPcScreen.value || _secondDisplayState.value?.active == true)
                if (streamRunning) {
                    val tsMs = System.currentTimeMillis()
                    pendingLinkPings[tsMs] = SystemClock.elapsedRealtime()
                    if (pendingLinkPings.size > 16) {
                        pendingLinkPings.keys.minOrNull()?.let { pendingLinkPings.remove(it) }
                    }
                    transport.sendEncryptedJson(ProtocolCodec.encodeLinkPing(tsMs))
                }
                delay(2000L)
            }
        }
        when (transport.connectionPath) {
            ConnectionPath.USB -> {
                usbLinkPingJob?.cancel()
                usbLinkPingJob = job
            }
            ConnectionPath.LAN -> {
                wsLinkPingJob?.cancel()
                wsLinkPingJob = job
            }
            ConnectionPath.P2P -> {
                p2pLinkPingJob?.cancel()
                p2pLinkPingJob = job
            }
            ConnectionPath.BLUETOOTH -> {
                btLinkPingJob?.cancel()
                btLinkPingJob = job
            }
            ConnectionPath.SEARCHING -> job.cancel()
        }
    }

    private fun adaptPhoneStreamBitrateForRtt(rttMs: Long) {
        if (_streamPreset.value != ScreenStreamPreset.AUTO) return
        if (!screenCaptureManager.isRunning() || screenCaptureManager.currentCodec() != "h264") return

        val activePath = _connectionPath.value
        val (minBps, maxBps) = when (activePath) {
            ConnectionPath.USB -> ProtocolConstants.USB_MIN_BITRATE_KBPS to ProtocolConstants.USB_MAX_BITRATE_KBPS
            ConnectionPath.BLUETOOTH -> 300 to ProtocolConstants.BT_MAX_VIDEO_BITRATE_KBPS
            else -> ScreenStreamPreset.bitrateBoundsForWifi(effectiveWifiBand())
        }
        val currentBps = screenCaptureManager.currentBitrateKbps()
        val queueBackedUp = synchronized(wsLock) {
            val t = bestTrustedTransportLocked()
            val limit = if (activePath == ConnectionPath.BLUETOOTH) 32_000L else 128_000L
            (t?.outboundQueueBytes() ?: 0L) > limit
        }
        val nextBps = when {
            queueBackedUp || rttMs > 40L -> (currentBps * 0.80f).toInt().coerceIn(minBps, maxBps)
            rttMs < 15L -> (currentBps + if (activePath == ConnectionPath.BLUETOOTH) 80 else 500).coerceIn(minBps, maxBps)
            else -> currentBps.coerceIn(minBps, maxBps)
        }
        if (nextBps != currentBps && screenCaptureManager.updateBitrateLive(nextBps)) {
            val (bandOut, speedOut, stdOut) = transportLinkTelemetry(activePath)
            val current = _phoneScreenTelemetry.value
            _phoneScreenTelemetry.value = current?.copy(
                bitrateKbps = nextBps,
                wifiBand = bandOut,
                linkSpeedMbps = speedOut,
                wifiStandard = stdOut,
                rttMs = rttMs.toInt(),
            )
            sendFrameIfTrusted(
                ProtocolCodec.encodeScreenStatus(
                    active = true,
                    direction = "phone_to_pc",
                    width = current?.width?.takeIf { it > 0 },
                    height = current?.height?.takeIf { it > 0 },
                    fps = screenCaptureManager.currentMeasuredFps().takeIf { it > 0 }
                        ?: current?.fps?.takeIf { it > 0 },
                    codec = "h264",
                    bitrateKbps = nextBps,
                    wifiBand = bandOut,
                    linkSpeedMbps = speedOut,
                    wifiStandard = stdOut,
                    rttMs = rttMs.toInt(),
                ),
            )
        }
    }

    private fun transportLinkTelemetry(path: ConnectionPath): Triple<String?, Int?, String?> {
        return when (path) {
            ConnectionPath.USB -> Triple(null, 480, usbWifiStandardTag)
            ConnectionPath.BLUETOOTH -> Triple(null, null, "bt")
            else -> {
                val link = WifiLinkMonitor.readCurrentLinkInfo(appContext).also { _wifiLinkInfo.value = it }
                Triple(link.band, link.linkSpeedMbps, link.standard)
            }
        }
    }

    private fun sendFrameIfTrusted(json: String) {
        val transport = synchronized(wsLock) {
            if (activeSocketConnected && sessionTrustedFlag) bestTrustedTransportLocked() else null
        }
        transport?.sendEncryptedJson(json)
    }

    private fun onSessionTrustedOpened(transport: SyncSessionTransport) {
        transport.sendEncryptedJson(ProtocolCodec.encodeSyncRequest(store.knownVersions()))
        transport.sendEncryptedJson(ProtocolCodec.encodeClipboardSyncRequest(clipboardStore.knownIds()))
    }

    private fun handleIncomingTextFrame(
        transport: SyncSessionTransport,
        text: String,
        fromEncryptedEnvelope: Boolean,
    ) {
        val frame = ProtocolCodec.decodeWsFrame(text) ?: return
        val e2eeRequired = transport.e2eeMandatory ||
            (transport is WsTransport && transport.e2eeSession != null)
        if (!fromEncryptedEnvelope && e2eeRequired) {
            val allowedPlaintext = frame is WsFrame.Hello ||
                frame is WsFrame.PairStatus ||
                frame is WsFrame.PairChallenge ||
                frame is WsFrame.PairResult ||
                frame is WsFrame.Ping ||
                frame is WsFrame.Pong
            if (!allowedPlaintext) return
        }
        when (frame) {
            is WsFrame.Hello -> {
                if (frame.proto != ProtocolConstants.PROTO_VERSION || frame.deviceId == identity.deviceId) {
                    transport.close()
                    return
                }
                synchronized(wsLock) {
                    remoteDeviceId = frame.deviceId
                    remoteDeviceName = frame.deviceName
                    if (transport.connectionPath == ConnectionPath.USB) {
                        usbTargetDeviceId = frame.deviceId
                    } else if (transport.connectionPath == ConnectionPath.LAN) {
                        targetDeviceId = frame.deviceId
                    }
                    if (frame.e2ee == E2eeCrypto.ALGO_ID && E2eeCrypto.isValidNonceHex(frame.e2eeNonce)) {
                        when (transport.connectionPath) {
                            ConnectionPath.USB -> peerUsbE2eeNonce = frame.e2eeNonce
                            ConnectionPath.LAN -> peerWsE2eeNonce = frame.e2eeNonce
                            ConnectionPath.P2P -> peerP2pE2eeNonce = frame.e2eeNonce
                            ConnectionPath.BLUETOOTH -> peerBtE2eeNonce = frame.e2eeNonce
                            ConnectionPath.SEARCHING -> Unit
                        }
                    }
                }
                if (synchronized(wsLock) { bestTrustedTransportLocked()?.let { it.connectionPath.priority <= transport.connectionPath.priority } != false }) {
                    _connectedPeerName.value = frame.deviceName
                }
                if (frame.wifiBand != null || frame.linkSpeedMbps != null || frame.wifiStandard != null) {
                    _peerWifiLinkInfo.value = WifiLinkInfo(
                        band = frame.wifiBand ?: "unknown",
                        linkSpeedMbps = frame.linkSpeedMbps,
                        standard = frame.wifiStandard ?: "unknown",
                    )
                }
                if (frame.rttMs != null && _rttMs.value == null) {
                    _rttMs.value = frame.rttMs.coerceAtLeast(0L)
                }
            }

            is WsFrame.PairStatus -> {
                if (frame.status == "trusted") {
                    val peerId = frame.deviceId.ifBlank { remoteDeviceId ?: "" }
                    val peerName = frame.deviceName.ifBlank { remoteDeviceName ?: "Masaüstü" }
                    val lookupIp = when (transport.connectionPath) {
                        ConnectionPath.USB -> usbTargetIp.orEmpty()
                        else -> targetIp?.substringBefore(':')?.trim().orEmpty()
                    }
                    val token = pairedStore.findTokenForTarget(peerId.ifBlank { null }, lookupIp)
                        ?: (transport as? BtTransport)?.let { pairedStore.getByBtAddress(it.bt.remoteAddress)?.pairToken }
                    val e2eeOk = initTransportE2ee(transport, token)
                    if (transport.e2eeMandatory && !e2eeOk) {
                        _lastError.value = when (transport.connectionPath) {
                            ConnectionPath.BLUETOOTH -> "Şifreli Bluetooth oturumu başlatılamadı"
                            ConnectionPath.USB -> "Şifreli USB oturumu başlatılamadı"
                            else -> "Şifreli P2P oturumu başlatılamadı"
                        }
                        closeTransport(transport)
                        return
                    }
                    promoteTrustedTransport(transport, peerId, peerName, showUpgradeNotice = true)
                }
            }

            is WsFrame.PairChallenge -> {
                val peerId = frame.deviceId.ifBlank { remoteDeviceId ?: "" }
                val peerName = frame.deviceName.ifBlank { remoteDeviceName ?: "Masaüstü" }
                synchronized(wsLock) {
                    pairingTransport = transport
                    if (bestTrustedTransportLocked() == null) {
                        sessionTrustedFlag = false
                    }
                    if (peerId.isNotBlank()) {
                        remoteDeviceId = peerId
                    }
                    remoteDeviceName = peerName
                }
                if (synchronized(wsLock) { bestTrustedTransportLocked() == null }) {
                    _sessionTrusted.value = false
                }
                _p2pConnecting.value = false
                _p2pStatusHint.value = null
                _btConnecting.value = false
                _btConnectingAddress.value = null
                _connectedPeerName.value = peerName

                val nowElapsed = SystemClock.elapsedRealtime()
                val ttl = frame.ttlMs.coerceIn(1000L, ProtocolConstants.PAIRING_TTL_MS)
                val challenge = ActivePairChallenge(
                    challengeId = frame.challengeId,
                    deviceId = peerId,
                    deviceName = peerName,
                    platform = frame.platform,
                    options = frame.options,
                    ttlMs = ttl,
                    startedElapsedMs = nowElapsed,
                    expiresElapsedMs = nowElapsed + ttl,
                )
                _activePairChallenge.value = challenge

                pairingTimerJob?.cancel()
                pairingTimerJob = scope.launch {
                    delay(ttl)
                    val stillSame = _activePairChallenge.value?.challengeId == challenge.challengeId
                    if (stillSame) {
                        synchronized(wsLock) {
                            if (pairingTransport === transport) pairingTransport = null
                        }
                        _activePairChallenge.value = null
                        _p2pConnecting.value = false
                        _p2pStatusHint.value = null
                        _btConnecting.value = false
                        _btConnectingAddress.value = null
                        _pairingNotice.value = "3 dakikalık onay süresi doldu"
                        autoReconnectPaused = true
                        connectLoopJob?.cancel()
                        closeTransport(transport)
                        if (synchronized(wsLock) { bestTrustedTransportLocked() == null }) {
                            _connectionStatus.value = ConnectionStatus.SEARCHING
                            _connectionPath.value = ConnectionPath.SEARCHING
                        }
                    }
                }
            }

            is WsFrame.PairResult -> {
                synchronized(wsLock) {
                    if (pairingTransport === transport) pairingTransport = null
                }
                pairingTimerJob?.cancel()
                pairingTimerJob = null
                _activePairChallenge.value = null

                if (frame.status == "approved") {
                    val peerId = frame.deviceId?.takeIf { it.isNotBlank() }
                        ?: remoteDeviceId
                        ?: targetDeviceId
                        ?: ""
                    val peerName = frame.deviceName?.takeIf { it.isNotBlank() }
                        ?: remoteDeviceName
                        ?: targetName
                        ?: "Masaüstü"
                    val token = frame.pairToken.orEmpty()
                    val cleanIp = when (transport.connectionPath) {
                        ConnectionPath.LAN -> targetIp?.substringBefore(':')?.trim().orEmpty()
                        else -> ""
                    }
                    val btAddr = (transport as? BtTransport)?.bt?.remoteAddress.orEmpty()

                    if (peerId.isNotBlank() && token.isNotBlank()) {
                        pairedStore.savePaired(
                            PairedDevice(
                                deviceId = peerId,
                                deviceName = peerName,
                                pairToken = token,
                                lastIp = cleanIp,
                                pairedAt = System.currentTimeMillis(),
                                lastBtAddress = btAddr,
                            ),
                        )
                        _pairedDevices.value = pairedStore.listAll()
                    }
                    val e2eeOk = initTransportE2ee(transport, token.takeIf { it.isNotBlank() })
                    if (transport.e2eeMandatory && !e2eeOk) {
                        _lastError.value = when (transport.connectionPath) {
                            ConnectionPath.BLUETOOTH -> "Şifreli Bluetooth oturumu başlatılamadı"
                            ConnectionPath.USB -> "Şifreli USB oturumu başlatılamadı"
                            else -> "Şifreli P2P oturumu başlatılamadı"
                        }
                        closeTransport(transport)
                        return
                    }
                    promoteTrustedTransport(transport, peerId, peerName, showUpgradeNotice = false)
                    _pairingNotice.value = "$peerName ile güvenli eşleşme kuruldu"
                } else {
                    synchronized(wsLock) {
                        if (bestTrustedTransportLocked() == null) {
                            sessionTrustedFlag = false
                        }
                    }
                    if (synchronized(wsLock) { bestTrustedTransportLocked() == null }) {
                        _sessionTrusted.value = false
                    }
                    _p2pConnecting.value = false
                    _p2pStatusHint.value = null
                    _btConnecting.value = false
                    _btConnectingAddress.value = null
                    _pairingNotice.value = frame.reason ?: when (frame.status) {
                        "rejected" -> "Yanlış sayı seçildi"
                        "expired" -> "3 dakikalık onay süresi doldu"
                        else -> "Eşleşme iptal edildi"
                    }
                    autoReconnectPaused = true
                    connectLoopJob?.cancel()
                    connectLoopJob = null
                    closeTransport(transport)
                    if (synchronized(wsLock) { bestTrustedTransportLocked() == null }) {
                        _connectionStatus.value = ConnectionStatus.SEARCHING
                        _connectionPath.value = ConnectionPath.SEARCHING
                    }
                }
            }

            is WsFrame.PairResponse -> Unit

            is WsFrame.SyncRequest -> {
                if (!transport.trusted) return
                val diff = store.computeSyncDiff(frame.known)
                transport.sendEncryptedJson(ProtocolCodec.encodeSyncState(diff))
            }

            is WsFrame.SyncState -> {
                if (!transport.trusted) return
                val applied = store.applyRemoteBatch(frame.notes)
                if (applied.isNotEmpty()) {
                    _notes.value = store.activeNotes()
                    _lastSyncAtMs.value = System.currentTimeMillis()
                    for (note in applied) {
                        _remoteNoteApplied.tryEmit(note)
                    }
                }
            }

            is WsFrame.NoteUpsert -> {
                if (!transport.trusted) return
                val changed = store.applyRemoteNote(frame.note)
                if (changed) {
                    _notes.value = store.activeNotes()
                    _lastSyncAtMs.value = System.currentTimeMillis()
                    _remoteNoteApplied.tryEmit(frame.note)
                }
            }

            is WsFrame.NoteDelete -> {
                if (!transport.trusted) return
                val changed = store.applyRemoteDelete(
                    id = frame.id,
                    lamport = frame.lamport,
                    updatedAt = frame.updatedAt,
                    updatedBy = frame.updatedBy,
                )
                if (changed) {
                    _notes.value = store.activeNotes()
                    _lastSyncAtMs.value = System.currentTimeMillis()
                    store.getNote(frame.id)?.let { _remoteNoteApplied.tryEmit(it) }
                }
            }

            is WsFrame.ClipboardPush -> {
                if (!transport.trusted) return
                val isNew = clipboardStore.addOrUpdate(frame.item)
                if (isNew) {
                    _clipboardItems.value = clipboardStore.listItems()
                    _lastSyncAtMs.value = System.currentTimeMillis()
                    if (_autoClipboardSync.value && frame.item.sourceDeviceId != identity.deviceId) {
                        writeSystemClipboardItem(frame.item, markAsRemoteEchoGuard = true)
                    }
                }
            }

            is WsFrame.ClipboardSyncRequest -> {
                if (!transport.trusted) return
                val missing = clipboardStore.getMissingForPeer(frame.knownIds.toSet())
                transport.sendEncryptedJson(ProtocolCodec.encodeClipboardHistory(missing))
            }

            is WsFrame.ClipboardHistory -> {
                if (!transport.trusted) return
                val previousIds = clipboardStore.knownIds().toHashSet()
                if (clipboardStore.addBatch(frame.items)) {
                    _clipboardItems.value = clipboardStore.listItems()
                    _lastSyncAtMs.value = System.currentTimeMillis()
                    if (_autoClipboardSync.value) {
                        val nowMs = System.currentTimeMillis()
                        val newestFreshRemote = frame.items
                            .asSequence()
                            .filter { it.id !in previousIds && it.sourceDeviceId != identity.deviceId }
                            .filter { nowMs - it.createdAt in -60_000L..120_000L }
                            .maxByOrNull { it.createdAt }
                        if (newestFreshRemote != null) {
                            writeSystemClipboardItem(newestFreshRemote, markAsRemoteEchoGuard = true)
                        }
                    }
                }
            }

            is WsFrame.ClipboardDelete -> {
                if (!transport.trusted) return
                if (clipboardStore.delete(frame.id)) {
                    _clipboardItems.value = clipboardStore.listItems()
                    _lastSyncAtMs.value = System.currentTimeMillis()
                }
            }

            is WsFrame.FileOffer -> {
                if (!transport.trusted) return
                fileTransferManager.handleIncomingOffer(frame)
            }

            is WsFrame.FileAccept -> {
                if (!transport.trusted) return
                fileTransferManager.handleFileAccept(frame.transferId)
            }

            is WsFrame.FileReject -> {
                if (!transport.trusted) return
                fileTransferManager.handleFileReject(frame.transferId, frame.reason)
            }

            is WsFrame.FileComplete -> {
                if (!transport.trusted) return
                fileTransferManager.handleFileComplete(frame.transferId)
            }

            is WsFrame.FileAck -> {
                if (!transport.trusted) return
                fileTransferManager.handleFileAck(frame)
            }

            is WsFrame.FileCancel -> {
                if (!transport.trusted) return
                fileTransferManager.handleFileCancel(frame.transferId)
            }

            is WsFrame.ScreenStart -> {
                if (!transport.trusted) return
                when (frame.direction) {
                    "phone_to_pc" -> {
                        val isBt = transport.isBluetooth
                        if (screenCaptureManager.isRunning()) {
                            frame.bitrateKbps?.let { reqBps ->
                                val clampedBps = if (isBt) {
                                    reqBps.coerceAtMost(ProtocolConstants.BT_MAX_VIDEO_BITRATE_KBPS)
                                } else {
                                    reqBps
                                }
                                screenCaptureManager.updateBitrateLive(clampedBps)
                            }
                            val current = _phoneScreenTelemetry.value
                            val (bandOut, speedOut, stdOut) = transportLinkTelemetry(transport.connectionPath)
                            val codec = screenCaptureManager.currentCodec()
                            transport.sendEncryptedJson(
                                ProtocolCodec.encodeScreenStatus(
                                    active = true,
                                    direction = "phone_to_pc",
                                    width = current?.width?.takeIf { it > 0 },
                                    height = current?.height?.takeIf { it > 0 },
                                    fps = screenCaptureManager.currentMeasuredFps().takeIf { it > 0 }
                                        ?: current?.fps?.takeIf { it > 0 },
                                    codec = codec,
                                    bitrateKbps = if (codec == "h264") screenCaptureManager.currentBitrateKbps() else null,
                                    wifiBand = bandOut,
                                    linkSpeedMbps = speedOut,
                                    wifiStandard = stdOut,
                                    rttMs = _rttMs.value?.toInt(),
                                ),
                            )
                        } else {
                            val requestedPreset = frame.preset?.let { ScreenStreamPreset.fromId(it) }
                            val rawMaxWidth = if (requestedPreset == ScreenStreamPreset.AUTO) {
                                resolvedPresetMaxWidth(ScreenStreamPreset.AUTO, isPhoneSource = true)
                            } else {
                                frame.maxWidth.coerceIn(360, 1280)
                            }
                            val rawBitrate = if (requestedPreset == ScreenStreamPreset.AUTO) {
                                resolvedPresetBitrateKbps(ScreenStreamPreset.AUTO)
                            } else {
                                frame.bitrateKbps ?: _streamPreset.value.bitrateKbps
                            }
                            val effectiveMaxWidth = if (isBt) rawMaxWidth.coerceAtMost(ProtocolConstants.BT_MAX_VIDEO_WIDTH) else rawMaxWidth
                            val effectiveBitrate = if (isBt) rawBitrate.coerceAtMost(ProtocolConstants.BT_MAX_VIDEO_BITRATE_KBPS) else rawBitrate
                            val effectiveFps = if (isBt) frame.fps.coerceIn(5, ProtocolConstants.BT_MAX_VIDEO_FPS) else frame.fps.coerceIn(5, 60)
                            val effectiveQuality = if (isBt) frame.quality.coerceIn(30, 60) else frame.quality.coerceIn(30, 95)
                            _pendingPhoneScreenRequest.value = PendingPhoneScreenRequest(
                                fps = effectiveFps,
                                maxWidth = effectiveMaxWidth,
                                quality = effectiveQuality,
                                codec = frame.codec ?: "h264",
                                bitrateKbps = effectiveBitrate,
                                preset = frame.preset,
                                requestedAtMs = System.currentTimeMillis(),
                            )
                            val (bandOut, speedOut, stdOut) = transportLinkTelemetry(transport.connectionPath)
                            transport.sendEncryptedJson(
                                ProtocolCodec.encodeScreenStatus(
                                    active = false,
                                    direction = "phone_to_pc",
                                    codec = frame.codec ?: "h264",
                                    wifiBand = bandOut,
                                    linkSpeedMbps = speedOut,
                                    wifiStandard = stdOut,
                                    rttMs = _rttMs.value?.toInt(),
                                    message = "Telefonda ekran paylaşım onayı bekleniyor",
                                ),
                            )
                        }
                    }

                    "second_display" -> {
                        if (!transport.supportsSecondDisplay) {
                            transport.sendEncryptedJson(
                                ProtocolCodec.encodeScreenStatus(
                                    active = false,
                                    direction = "second_display",
                                    message = "2. Ekran için Ev Wi-Fi veya USB gereklidir",
                                ),
                            )
                            return
                        }
                        _activePcCodec.value = frame.codec ?: "h264"
                        _h264RxTelemetry.value = null
                        _remoteScreenFrame.value = null
                        _secondDisplayState.value = SecondDisplayState(
                            active = true,
                            sourceMode = frame.sourceMode,
                            monitorName = frame.monitorName,
                            keepScreenOn = frame.keepScreenOn,
                            forceLandscape = frame.forceLandscape,
                        )
                        _viewingPcScreen.value = true
                    }
                }
            }

            is WsFrame.ScreenKeyframe -> {
                if (!transport.trusted) return
                screenCaptureManager.requestKeyFrame()
            }

            is WsFrame.AudioControl -> {
                if (!transport.trusted) return
                if (frame.enabled && !transport.supportsAudio) {
                    _audioEnabled.value = false
                    audioPlayer.setEnabled(false)
                    return
                }
                _audioEnabled.value = frame.enabled
                audioPlayer.setEnabled(frame.enabled)
            }

            is WsFrame.LinkPing -> {
                if (!transport.trusted) return
                val (bandOut, speedOut, stdOut) = transportLinkTelemetry(transport.connectionPath)
                transport.sendEncryptedJson(
                    ProtocolCodec.encodeLinkPong(
                        tsMs = frame.tsMs,
                        wifiBand = bandOut,
                        linkSpeedMbps = speedOut,
                        wifiStandard = stdOut,
                    ),
                )
            }

            is WsFrame.LinkPong -> {
                if (!transport.trusted) return
                val nowElapsed = SystemClock.elapsedRealtime()
                val sentElapsed = pendingLinkPings.remove(frame.tsMs)
                val rtt = if (sentElapsed != null) {
                    (nowElapsed - sentElapsed).coerceAtLeast(0L)
                } else {
                    (System.currentTimeMillis() - frame.tsMs).coerceAtLeast(0L)
                }
                _rttMs.value = rtt
                if (frame.wifiBand != null || frame.linkSpeedMbps != null || frame.wifiStandard != null) {
                    _peerWifiLinkInfo.value = WifiLinkInfo(
                        band = frame.wifiBand ?: _peerWifiLinkInfo.value?.band ?: "unknown",
                        linkSpeedMbps = frame.linkSpeedMbps ?: _peerWifiLinkInfo.value?.linkSpeedMbps,
                        standard = frame.wifiStandard ?: _peerWifiLinkInfo.value?.standard ?: "unknown",
                    )
                }
                adaptPhoneStreamBitrateForRtt(rtt)
            }

            is WsFrame.ScreenStop -> {
                if (!transport.trusted) return
                _pendingPhoneScreenRequest.value = null
                if (screenCaptureManager.isRunning()) {
                    screenCaptureManager.stopCapture(notify = false)
                    _phoneScreenSharingActive.value = false
                    _phoneScreenTelemetry.value = null
                    SenkronForegroundService.downgradeFromMediaProjection(appContext)
                }
                if (_viewingPcScreen.value || _remoteScreenFrame.value != null || _secondDisplayState.value != null || _h264RxTelemetry.value != null) {
                    _secondDisplayState.value = null
                    _viewingPcScreen.value = false
                    _remoteScreenFrame.value = null
                    _h264RxTelemetry.value = null
                    h264Decoder.reset()
                    _remoteScreenStatus.value = RemoteScreenStatus(
                        active = false,
                        direction = "pc_to_phone",
                        message = "PC ekran paylaşımı durduruldu",
                    )
                }
            }

            is WsFrame.ScreenStatus -> {
                if (!transport.trusted) return
                if (frame.wifiBand != null || frame.linkSpeedMbps != null || frame.wifiStandard != null) {
                    _peerWifiLinkInfo.value = WifiLinkInfo(
                        band = frame.wifiBand ?: _peerWifiLinkInfo.value?.band ?: "unknown",
                        linkSpeedMbps = frame.linkSpeedMbps ?: _peerWifiLinkInfo.value?.linkSpeedMbps,
                        standard = frame.wifiStandard ?: _peerWifiLinkInfo.value?.standard ?: "unknown",
                    )
                }
                if (frame.rttMs != null) {
                    _rttMs.value = frame.rttMs.toLong().coerceAtLeast(0L)
                }
                val status = RemoteScreenStatus(
                    active = frame.active,
                    direction = frame.direction,
                    width = frame.width ?: 0,
                    height = frame.height ?: 0,
                    fps = frame.fps ?: 0,
                    codec = frame.codec,
                    bitrateKbps = frame.bitrateKbps,
                    wifiBand = frame.wifiBand,
                    linkSpeedMbps = frame.linkSpeedMbps,
                    wifiStandard = frame.wifiStandard,
                    rttMs = frame.rttMs,
                    message = frame.message,
                )
                if (frame.direction == "pc_to_phone") {
                    if (frame.codec != null) _activePcCodec.value = frame.codec
                    _remoteScreenStatus.value = status
                    _viewingPcScreen.value = frame.active
                    if (!frame.active) {
                        _remoteScreenFrame.value = null
                        _h264RxTelemetry.value = null
                        h264Decoder.reset()
                    }
                } else if (frame.direction == "second_display") {
                    if (frame.codec != null) _activePcCodec.value = frame.codec
                    _remoteScreenStatus.value = status
                    _viewingPcScreen.value = frame.active
                    if (frame.active) {
                        val existing = _secondDisplayState.value
                        _secondDisplayState.value = SecondDisplayState(
                            active = true,
                            sourceMode = frame.sourceMode ?: existing?.sourceMode,
                            monitorName = frame.monitorName ?: existing?.monitorName,
                            keepScreenOn = frame.keepScreenOn ?: (existing?.keepScreenOn ?: false),
                            forceLandscape = frame.forceLandscape ?: (existing?.forceLandscape ?: false),
                        )
                    } else {
                        _secondDisplayState.value = null
                        _remoteScreenFrame.value = null
                        _h264RxTelemetry.value = null
                        h264Decoder.reset()
                    }
                }
            }

            is WsFrame.RemoteInput -> {
                if (!transport.trusted) return
                if (frame.target == "phone") {
                    if (frame.action == "screen_dim_toggle") {
                        val toggled = ScreenDimController.toggle(appContext)
                        if (!toggled) {
                            transport.sendEncryptedJson(
                                ProtocolCodec.encodeScreenStatus(
                                    active = screenCaptureManager.isRunning(),
                                    direction = "phone_to_pc",
                                    message = "Ekran karartma için Erişilebilirlik veya Üstte Gösterme izni gerekli",
                                ),
                            )
                        }
                        return
                    }
                    val accessibility = SenkronClipboardAccessibilityService.activeInstance()
                    if (accessibility != null) {
                        accessibility.executeRemoteInput(
                            action = frame.action,
                            x = frame.x ?: 0.5f,
                            y = frame.y ?: 0.5f,
                            x2 = frame.x2 ?: 0.5f,
                            y2 = frame.y2 ?: 0.5f,
                            durationMs = frame.durationMs ?: if (frame.action == "long_press") 750L else 250L,
                            text = frame.text.orEmpty(),
                        )
                    } else {
                        transport.sendEncryptedJson(
                            ProtocolCodec.encodeScreenStatus(
                                active = screenCaptureManager.isRunning(),
                                direction = "phone_to_pc",
                                message = "Uzaktan kontrol için Android Erişilebilirlik izni gerekli",
                            ),
                        )
                    }
                }
            }

            is WsFrame.Ping -> {
                val pongJson = ProtocolCodec.encodePong(frame.ts)
                if (fromEncryptedEnvelope) {
                    transport.sendEncryptedJson(pongJson)
                } else {
                    transport.sendTextControl(pongJson)
                }
            }

            is WsFrame.Pong -> {
                val nowElapsed = SystemClock.elapsedRealtime()
                when (transport.connectionPath) {
                    ConnectionPath.USB -> lastUsbPongElapsedMs = nowElapsed
                    ConnectionPath.LAN -> lastWsPongElapsedMs = nowElapsed
                    ConnectionPath.P2P -> lastP2pPongElapsedMs = nowElapsed
                    ConnectionPath.BLUETOOTH -> lastBtPongElapsedMs = nowElapsed
                    ConnectionPath.SEARCHING -> Unit
                }
                val sentElapsed = pendingPings.remove(frame.ts)
                val rtt = if (sentElapsed != null) {
                    (nowElapsed - sentElapsed).coerceAtLeast(0L)
                } else {
                    (System.currentTimeMillis() - frame.ts).coerceAtLeast(0L)
                }
                if (synchronized(wsLock) { bestTrustedTransportLocked() === transport || bestOpenTransportLocked() === transport }) {
                    _rttMs.value = rtt
                }
            }

            is WsFrame.Unknown -> Unit
        }
    }

    private fun promoteTrustedTransport(
        transport: SyncSessionTransport,
        peerId: String,
        peerName: String,
        showUpgradeNotice: Boolean,
    ) {
        val rejectedLower: Boolean
        val hadGracePending: Boolean
        synchronized(wsLock) {
            val existingBest = bestTrustedTransportLocked()
            if (existingBest != null && existingBest !== transport && existingBest.connectionPath.priority > transport.connectionPath.priority) {
                rejectedLower = true
                hadGracePending = false
            } else {
                rejectedLower = false
                hadGracePending = mediaFailoverGraceJob?.isActive == true
                transport.trusted = true
                activeSocketConnected = true
                sessionTrustedFlag = true
                remoteDeviceId = peerId.ifBlank { remoteDeviceId }
                remoteDeviceName = peerName
            }
        }
        if (rejectedLower) {
            closeTransport(transport)
            return
        }

        mediaFailoverGraceJob?.cancel()
        mediaFailoverGraceJob = null

        val upgradedFromLower = closeLowerPriorityTransports(transport)

        _sessionTrusted.value = true
        _p2pConnecting.value = false
        _p2pStatusHint.value = null
        _btConnecting.value = false
        _btConnectingAddress.value = null
        _lastError.value = null
        _connectionStatus.value = ConnectionStatus.CONNECTED
        _connectionPath.value = transport.connectionPath
        _connectedPeerDeviceId.value = peerId.ifBlank { null }
        _connectedPeerName.value = peerName
        when (transport.connectionPath) {
            ConnectionPath.USB -> {
                val uIp = usbTargetIp ?: "127.0.0.1"
                _connectedPeerIp.value = "$uIp:$usbTargetPort"
            }
            ConnectionPath.LAN -> {
                if (targetIp != null) _connectedPeerIp.value = "$targetIp:$targetPort"
            }
            ConnectionPath.BLUETOOTH -> {
                val savedIp = peerId.takeIf { it.isNotBlank() }?.let { pairedStore.getByDeviceId(it)?.lastIp }.orEmpty()
                if (savedIp.isNotBlank()) _connectedPeerIp.value = "$savedIp:${ProtocolConstants.WS_PORT}"
            }
            else -> Unit
        }
        _activePairChallenge.value = null
        pairingTimerJob?.cancel()
        pairingTimerJob = null
        if (showUpgradeNotice && upgradedFromLower) {
            _pairingNotice.value = when (transport.connectionPath) {
                ConnectionPath.USB -> "USB kablolu bağlantıya geçildi"
                ConnectionPath.LAN -> "Ev Wi-Fi bağlantısına geçildi"
                else -> null
            }
        } else if (showUpgradeNotice) {
            _pairingNotice.value = null
        }

        if (peerId.isNotBlank()) {
            when (transport) {
                is WsTransport -> {
                    if (transport.connectionPath == ConnectionPath.LAN) {
                        val ip = targetIp?.substringBefore(':')?.trim().orEmpty()
                        if (ip.isNotBlank() && ip != "127.0.0.1" && !UsbLinkMonitor.isInUsbSubnet(ip)) {
                            pairedStore.updateLastIp(peerId, ip)
                            _pairedDevices.value = pairedStore.listAll()
                        }
                    }
                }
                is BtTransport -> {
                    pairedStore.updateLastBtAddress(peerId, transport.bt.remoteAddress)
                    _pairedDevices.value = pairedStore.listAll()
                }
                else -> Unit
            }
        }

        onSessionTrustedOpened(transport)

        // Any transfer bound to the broken socket before grace recovery cannot resume on a new socket
        if (hadGracePending && fileTransferManager.hasActiveTransfers()) {
            fileTransferManager.onDisconnected()
        }

        // Seamless media continuity on make-before-break upgrade or 3s failover recovery
        if (upgradedFromLower || hadGracePending) {
            if (transport.isBluetooth) {
                if (_audioEnabled.value) {
                    _audioEnabled.value = false
                    audioPlayer.stop()
                }
                if (_secondDisplayState.value?.active == true) {
                    _secondDisplayState.value = null
                    _viewingPcScreen.value = false
                }
                if (screenCaptureManager.isRunning()) {
                    screenCaptureManager.updateStreamConfig(
                        fps = ProtocolConstants.BT_MAX_VIDEO_FPS,
                        maxWidth = ProtocolConstants.BT_MAX_VIDEO_WIDTH,
                        quality = 55,
                        codec = screenCaptureManager.currentCodec(),
                        bitrateKbps = ProtocolConstants.BT_MAX_VIDEO_BITRATE_KBPS,
                    )
                }
            } else {
                if (_viewingPcScreen.value || _secondDisplayState.value?.active == true) {
                    requestRemoteKeyframe()
                }
                if (_audioEnabled.value && transport.supportsAudio) {
                    sendFrameIfTrusted(ProtocolCodec.encodeAudioControl(true))
                }
                if (screenCaptureManager.isRunning()) {
                    screenCaptureManager.requestSyncFrame()
                }
            }
        }
    }

    private fun initTransportE2ee(transport: SyncSessionTransport, pairToken: String?): Boolean {
        if (pairToken.isNullOrBlank()) return false
        val (localNonce, remoteNonce) = synchronized(wsLock) {
            when (transport.connectionPath) {
                ConnectionPath.USB -> localUsbE2eeNonce to peerUsbE2eeNonce
                ConnectionPath.LAN -> localWsE2eeNonce to peerWsE2eeNonce
                ConnectionPath.P2P -> localP2pE2eeNonce to peerP2pE2eeNonce
                ConnectionPath.BLUETOOTH -> localBtE2eeNonce to peerBtE2eeNonce
                ConnectionPath.SEARCHING -> null to null
            }
        }
        if (!E2eeCrypto.isValidNonceHex(localNonce) || !E2eeCrypto.isValidNonceHex(remoteNonce)) {
            return false
        }
        return runCatching {
            val session = E2eeCrypto.Session(pairToken, localNonce!!, remoteNonce!!)
            when (transport) {
                is WsTransport -> transport.e2eeSession = session
                is P2pTransport -> transport.e2eeSession = session
                is BtTransport -> transport.e2eeSession = session
            }
            true
        }.getOrDefault(false)
    }

    private class WsTransport(
        val webSocket: WebSocket,
        override val connectionPath: ConnectionPath = ConnectionPath.LAN,
        @Volatile var e2eeSession: E2eeCrypto.Session? = null,
    ) : SyncSessionTransport {
        @Volatile
        override var trusted: Boolean = false
        @Volatile
        private var closed: Boolean = false
        override val isOpen: Boolean
            get() = !closed
        override val maxFileQueueBytes: Long =
            if (connectionPath == ConnectionPath.USB) 8L * 1024L * 1024L else 4L * 1024L * 1024L
        override val maxH264QueueBytes: Long =
            if (connectionPath == ConnectionPath.USB) 512_000L else 262_144L
        override val maxJpegQueueBytes: Long =
            if (connectionPath == ConnectionPath.USB) 262_144L else 180_000L

        override fun sendTextControl(json: String): Boolean = webSocket.send(json)

        override fun sendEncryptedJson(json: String): Boolean {
            val e2ee = e2eeSession
            if (e2eeMandatory && e2ee == null) return false
            return if (e2ee != null) {
                val sken = e2ee.encrypt(E2eeCrypto.INNER_JSON, json.toByteArray(Charsets.UTF_8))
                webSocket.send(sken.toByteString())
            } else {
                webSocket.send(json)
            }
        }

        override fun sendEncryptedBinary(innerType: Int, data: ByteArray): Boolean {
            val e2ee = e2eeSession
            if (e2eeMandatory && e2ee == null) return false
            return if (e2ee != null) {
                val sken = e2ee.encrypt(innerType, data)
                webSocket.send(sken.toByteString())
            } else {
                webSocket.send(data.toByteString())
            }
        }

        override fun outboundQueueBytes(): Long = webSocket.queueSize()

        fun markClosed() {
            closed = true
        }

        override fun close() {
            closed = true
            runCatching { webSocket.close(1000, "Closing") }
        }
    }

    private class P2pTransport(
        val p2p: Skp2P2pSession,
        @Volatile var e2eeSession: E2eeCrypto.Session? = null,
    ) : SyncSessionTransport {
        override val connectionPath: ConnectionPath = ConnectionPath.P2P
        @Volatile
        override var trusted: Boolean = false
        override val isOpen: Boolean
            get() = p2p.isConnected()
        override val maxFileQueueBytes: Long = 256_000L
        override val maxH264QueueBytes: Long = 128_000L
        override val maxJpegQueueBytes: Long = 90_000L

        override fun sendTextControl(json: String): Boolean =
            p2p.sendReliable(json.toByteArray(Charsets.UTF_8))

        override fun sendEncryptedJson(json: String): Boolean {
            val e2ee = e2eeSession ?: return false
            val sken = e2ee.encrypt(E2eeCrypto.INNER_JSON, json.toByteArray(Charsets.UTF_8))
            return p2p.sendReliable(sken)
        }

        override fun sendEncryptedBinary(innerType: Int, data: ByteArray): Boolean {
            if ((innerType == E2eeCrypto.INNER_SKSC || innerType == E2eeCrypto.INNER_SKAU) &&
                p2p.hasRetryingReliable()
            ) {
                return false
            }
            val e2ee = e2eeSession ?: return false
            val sken = e2ee.encrypt(innerType, data)
            return when (innerType) {
                E2eeCrypto.INNER_SKSC -> p2p.sendMediaFrag(1, sken)
                E2eeCrypto.INNER_SKAU -> p2p.sendMediaFrag(2, sken)
                else -> p2p.sendReliable(sken)
            }
        }

        override fun outboundQueueBytes(): Long = p2p.pendingReliableBytes()

        override fun close() {
            p2p.close()
        }
    }

    private class BtTransport(
        val bt: BtRfcommSession,
        initialE2ee: E2eeCrypto.Session? = null,
    ) : SyncSessionTransport {
        @Volatile
        var e2eeSession: E2eeCrypto.Session? = initialE2ee
            set(value) {
                field = value
                bt.e2eeSession = value
            }

        init {
            bt.e2eeSession = initialE2ee
        }

        override val connectionPath: ConnectionPath = ConnectionPath.BLUETOOTH
        @Volatile
        override var trusted: Boolean = false
        override val isOpen: Boolean
            get() = bt.isOpen()
        override val maxFileQueueBytes: Long = 96_000L
        override val maxH264QueueBytes: Long = 48_000L
        override val maxJpegQueueBytes: Long = 32_000L

        override fun sendTextControl(json: String): Boolean =
            bt.sendCtrl(json.toByteArray(Charsets.UTF_8))

        override fun sendEncryptedJson(json: String): Boolean {
            if (e2eeSession == null) return false
            return bt.sendCtrlEncrypted(E2eeCrypto.INNER_JSON, json.toByteArray(Charsets.UTF_8))
        }

        override fun sendOrderedFileControl(json: String): Boolean {
            if (e2eeSession == null) return false
            return bt.sendBulkEncrypted(E2eeCrypto.INNER_JSON, json.toByteArray(Charsets.UTF_8))
        }

        override fun sendEncryptedBinary(innerType: Int, data: ByteArray): Boolean {
            if (innerType == E2eeCrypto.INNER_SKAU) return false
            if (e2eeSession == null) return false
            return bt.sendBulkEncrypted(innerType, data)
        }

        override fun outboundQueueBytes(): Long = bt.queuedBytes()

        override fun close() {
            bt.close()
        }
    }

    companion object {
        private const val PREFS_NAME = "senkron_prefs"
        private const val KEY_AUTO_CLIPBOARD = "auto_clipboard_sync"
        private const val KEY_STREAM_PRESET = "screen_stream_preset"
    }
}

data class RemoteScreenFrame(
    val bitmap: Bitmap,
    val width: Int,
    val height: Int,
    val timestampMs: Long,
    val measuredFps: Int,
    val latencyMs: Long?,
)

data class RemoteScreenStatus(
    val active: Boolean = false,
    val direction: String = "",
    val width: Int = 0,
    val height: Int = 0,
    val fps: Int = 0,
    val codec: String? = null,
    val bitrateKbps: Int? = null,
    val wifiBand: String? = null,
    val linkSpeedMbps: Int? = null,
    val wifiStandard: String? = null,
    val rttMs: Int? = null,
    val message: String? = null,
)

data class PendingPhoneScreenRequest(
    val fps: Int,
    val maxWidth: Int,
    val quality: Int,
    val codec: String = "h264",
    val bitrateKbps: Int = 7000,
    val preset: String? = null,
    val requestedAtMs: Long,
)

data class SecondDisplayState(
    val active: Boolean = false,
    val sourceMode: String? = null,
    val monitorName: String? = null,
    val keepScreenOn: Boolean = true,
    val forceLandscape: Boolean = true,
)

class SilentClipboardCooldownGate(
    private val cooldownMs: Long = 700L,
) {
    private var lastAllowedElapsedMs: Long = Long.MIN_VALUE

    @Synchronized
    fun tryAcquire(nowElapsedMs: Long): Boolean {
        if (lastAllowedElapsedMs != Long.MIN_VALUE && (nowElapsedMs - lastAllowedElapsedMs) < cooldownMs) {
            return false
        }
        lastAllowedElapsedMs = nowElapsedMs
        return true
    }
}
