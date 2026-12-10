package com.senkron.app.ui

import android.app.Activity
import android.content.Context
import android.content.ContextWrapper
import android.content.Intent
import android.content.pm.ActivityInfo
import android.graphics.SurfaceTexture
import android.media.projection.MediaProjectionManager
import android.net.Uri
import android.provider.Settings
import android.view.Surface
import android.view.TextureView
import android.view.ViewGroup
import android.view.WindowManager
import android.view.accessibility.AccessibilityManager
import androidx.activity.compose.BackHandler
import androidx.activity.compose.rememberLauncherForActivityResult
import androidx.activity.result.contract.ActivityResultContracts
import androidx.compose.animation.AnimatedVisibility
import androidx.compose.animation.fadeIn
import androidx.compose.animation.fadeOut
import androidx.compose.animation.slideInHorizontally
import androidx.compose.animation.slideOutHorizontally
import androidx.compose.foundation.BorderStroke
import androidx.compose.foundation.Image
import androidx.compose.foundation.background
import androidx.compose.foundation.gestures.awaitEachGesture
import androidx.compose.foundation.gestures.awaitFirstDown
import androidx.compose.foundation.gestures.calculateCentroid
import androidx.compose.foundation.gestures.calculatePan
import androidx.compose.foundation.gestures.calculateZoom
import androidx.compose.foundation.horizontalScroll
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.PaddingValues
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.aspectRatio
import androidx.compose.foundation.layout.fillMaxHeight
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.imePadding
import androidx.compose.foundation.layout.navigationBarsPadding
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.statusBarsPadding
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.layout.widthIn
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.foundation.text.BasicTextField
import androidx.compose.foundation.text.KeyboardActions
import androidx.compose.foundation.text.KeyboardOptions
import androidx.compose.foundation.verticalScroll
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.automirrored.rounded.Backspace
import androidx.compose.material.icons.automirrored.rounded.KeyboardReturn
import androidx.compose.material.icons.automirrored.rounded.Send
import androidx.compose.material.icons.outlined.BrightnessLow
import androidx.compose.material.icons.outlined.Cast
import androidx.compose.material.icons.outlined.DesktopWindows
import androidx.compose.material.icons.outlined.HighQuality
import androidx.compose.material.icons.outlined.Mouse
import androidx.compose.material.icons.outlined.PhoneAndroid
import androidx.compose.material.icons.outlined.ScreenshotMonitor
import androidx.compose.material.icons.outlined.StopCircle
import androidx.compose.material.icons.outlined.Tune
import androidx.compose.material.icons.rounded.Close
import androidx.compose.material.icons.rounded.Fullscreen
import androidx.compose.material.icons.rounded.ZoomOutMap
import androidx.compose.material3.Button
import androidx.compose.material3.ButtonDefaults
import androidx.compose.material3.Icon
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.OutlinedButton
import androidx.compose.material3.Surface
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.DisposableEffect
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableFloatStateOf
import androidx.compose.runtime.mutableIntStateOf
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberUpdatedState
import androidx.compose.runtime.saveable.rememberSaveable
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.draw.clipToBounds
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.SolidColor
import androidx.compose.ui.graphics.asImageBitmap
import androidx.compose.ui.graphics.graphicsLayer
import androidx.compose.ui.hapticfeedback.HapticFeedbackType
import androidx.compose.ui.input.pointer.pointerInput
import androidx.compose.ui.layout.ContentScale
import androidx.compose.ui.layout.onSizeChanged
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.platform.LocalHapticFeedback
import androidx.compose.ui.platform.LocalView
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.input.ImeAction
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.IntSize
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import androidx.compose.ui.viewinterop.AndroidView
import androidx.core.view.WindowInsetsCompat
import androidx.core.view.WindowInsetsControllerCompat
import androidx.lifecycle.Lifecycle
import androidx.lifecycle.LifecycleEventObserver
import androidx.lifecycle.compose.LocalLifecycleOwner
import com.senkron.app.model.ConnectionStatus
import com.senkron.app.protocol.ScreenCoordinateMapper
import com.senkron.app.protocol.ScreenStreamPreset
import com.senkron.app.sync.ConnectionPath
import com.senkron.app.sync.PendingPhoneScreenRequest
import com.senkron.app.sync.RemoteScreenFrame
import com.senkron.app.sync.RemoteScreenStatus
import com.senkron.app.sync.SenkronClipboardAccessibilityService
import com.senkron.app.sync.WifiLinkInfo
import com.senkron.app.ui.theme.JetBrainsMonoFamily
import com.senkron.app.ui.theme.PlusJakartaSansFamily
import com.senkron.app.ui.theme.SenkronColors
import com.senkron.app.ui.theme.SpaceGroteskFamily
import java.util.Locale
import kotlin.math.abs

private enum class MediaModeTab(val labelTr: String, val labelEn: String) {
    PC_VIEW("PC Ekranı", "PC Screen"),
    SHARE_PHONE("Ekranımı Yansıt", "Share My Screen"),
}

private enum class PcTouchMode(val labelTr: String, val labelEn: String) {
    LEFT_CLICK("Sol Tık", "Left Click"),
    RIGHT_CLICK("Sağ Tık", "Right Click"),
    DOUBLE_CLICK("Çift Tık", "Double Click"),
    DRAG("Sürükle", "Drag"),
    SCROLL("Kaydır", "Scroll"),
}

@Composable
private fun ScreenStreamPreset.localizedShortLabel(): String = when (this) {
    ScreenStreamPreset.AUTO -> s("Otomatik", "Auto")
    ScreenStreamPreset.FAST -> s("Hızlı", "Fast")
    ScreenStreamPreset.BALANCED -> s("Dengeli", "Balanced")
    ScreenStreamPreset.SHARP -> s("Net", "Sharp")
}

@Composable
fun MediaScreen(
    connectionStatus: ConnectionStatus,
    connectionPath: ConnectionPath = ConnectionPath.SEARCHING,
    p2pConnecting: Boolean = false,
    btConnecting: Boolean = false,
    hasPendingPairChallenge: Boolean = false,
    sessionTrusted: Boolean,
    rttMs: Long?,
    connectedPeerName: String?,
    viewingPcScreen: Boolean,
    remoteScreenFrame: RemoteScreenFrame?,
    remoteScreenStatus: RemoteScreenStatus?,
    phoneScreenSharingActive: Boolean,
    phoneScreenTelemetry: RemoteScreenStatus?,
    pendingPhoneScreenRequest: PendingPhoneScreenRequest?,
    streamPreset: ScreenStreamPreset,
    activePcCodec: String,
    h264RxTelemetry: RemoteScreenStatus?,
    wifiLinkInfo: WifiLinkInfo,
    phoneDimmed: Boolean,
    pcDimmed: Boolean,
    audioEnabled: Boolean = false,
    onToggleAudio: () -> Unit = {},
    onBackHome: () -> Unit,
    onOpenPeerDialog: () -> Unit,
    onStartPcScreen: () -> Unit,
    onStopPcScreen: () -> Unit,
    onAttachH264Surface: (Surface) -> Unit,
    onDetachH264Surface: (Surface?) -> Unit,
    onRequestKeyframe: () -> Unit,
    onSelectStreamPreset: (ScreenStreamPreset) -> Unit,
    onTogglePcDim: () -> Unit,
    onTogglePhoneDim: () -> Boolean,
    onSendPcRemoteInput: (
        action: String,
        x: Float?,
        y: Float?,
        x2: Float?,
        y2: Float?,
        durationMs: Long?,
        deltaY: Float?,
        text: String?,
    ) -> Unit,
    onStartPhoneScreenShare: (Int, Intent) -> Unit,
    onStopPhoneScreenShare: () -> Unit,
    onDismissPhoneRequest: () -> Unit,
    onShowMessage: (String) -> Unit,
) {
    val context = LocalContext.current
    val view = LocalView.current
    val lifecycleOwner = LocalLifecycleOwner.current
    var selectedTab by rememberSaveable { mutableStateOf(MediaModeTab.PC_VIEW) }
    var touchMode by rememberSaveable { mutableStateOf(PcTouchMode.LEFT_CLICK) }
    var keyboardDraft by remember { mutableStateOf("") }
    var isFullscreen by rememberSaveable { mutableStateOf(false) }
    var fullscreenDrawerOpen by remember { mutableStateOf(false) }
    var zoomScale by rememberSaveable { mutableFloatStateOf(1f) }
    var panOffset by remember { mutableStateOf(Offset.Zero) }
    var resumeTick by remember { mutableIntStateOf(0) }

    val resetZoom = {
        zoomScale = 1f
        panOffset = Offset.Zero
    }

    BackHandler(enabled = isFullscreen) {
        if (fullscreenDrawerOpen) {
            fullscreenDrawerOpen = false
        } else {
            isFullscreen = false
        }
    }

    LaunchedEffect(selectedTab) {
        if (selectedTab != MediaModeTab.PC_VIEW && isFullscreen) {
            isFullscreen = false
            fullscreenDrawerOpen = false
        }
    }

    LaunchedEffect(isFullscreen) {
        if (!isFullscreen) {
            fullscreenDrawerOpen = false
        }
    }

    DisposableEffect(isFullscreen) {
        val window = view.context.findActivity()?.window
        val controller = window?.let { WindowInsetsControllerCompat(it, view) }
        if (isFullscreen && controller != null) {
            controller.systemBarsBehavior =
                WindowInsetsControllerCompat.BEHAVIOR_SHOW_TRANSIENT_BARS_BY_SWIPE
            controller.hide(WindowInsetsCompat.Type.systemBars())
        } else {
            controller?.show(WindowInsetsCompat.Type.systemBars())
        }
        onDispose {
            controller?.show(WindowInsetsCompat.Type.systemBars())
        }
    }

    DisposableEffect(lifecycleOwner) {
        val observer = LifecycleEventObserver { _, event ->
            if (event == Lifecycle.Event.ON_RESUME) resumeTick++
        }
        lifecycleOwner.lifecycle.addObserver(observer)
        onDispose { lifecycleOwner.lifecycle.removeObserver(observer) }
    }

    val isAccessibilityEnabled = remember(resumeTick) {
        isRemoteControlAccessibilityEnabled(context)
    }

    LaunchedEffect(pendingPhoneScreenRequest) {
        if (pendingPhoneScreenRequest != null) {
            selectedTab = MediaModeTab.SHARE_PHONE
        }
    }

    val projectionLauncher = rememberLauncherForActivityResult(
        contract = ActivityResultContracts.StartActivityForResult(),
    ) { result ->
        val data = result.data
        if (result.resultCode == Activity.RESULT_OK && data != null) {
            onStartPhoneScreenShare(result.resultCode, data)
            onShowMessage(sNow("Telefon ekranı paylaşımı başlatıldı", "Phone screen sharing started"))
        } else {
            onDismissPhoneRequest()
            onShowMessage(sNow("Ekran paylaşımı izni verilmedi", "Screen sharing permission denied"))
        }
    }

    val launchProjectionConsent: () -> Unit = {
        val manager = context.getSystemService(Context.MEDIA_PROJECTION_SERVICE) as? MediaProjectionManager
        if (manager != null) {
            projectionLauncher.launch(manager.createScreenCaptureIntent())
        } else {
            onShowMessage(
                sNow(
                    "Bu cihazda ekran yakalama desteklenmiyor",
                    "Screen capture is not supported on this device",
                ),
            )
        }
    }

    val isTrustedLive = connectionStatus == ConnectionStatus.CONNECTED && sessionTrusted
    val isBtLive = isTrustedLive && connectionPath == ConnectionPath.BLUETOOTH

    if (isFullscreen) {
        FullscreenPcViewer(
            isTrustedLive = isTrustedLive,
            connectionPath = connectionPath,
            viewingPcScreen = viewingPcScreen,
            remoteScreenFrame = remoteScreenFrame,
            remoteScreenStatus = remoteScreenStatus,
            activePcCodec = activePcCodec,
            h264RxTelemetry = h264RxTelemetry,
            onAttachH264Surface = onAttachH264Surface,
            onDetachH264Surface = onDetachH264Surface,
            onRequestKeyframe = onRequestKeyframe,
            touchMode = touchMode,
            onSelectTouchMode = { touchMode = it },
            streamPreset = streamPreset,
            onSelectStreamPreset = onSelectStreamPreset,
            pcDimmed = pcDimmed,
            audioEnabled = audioEnabled,
            onToggleAudio = onToggleAudio,
            zoomScale = zoomScale,
            panOffset = panOffset,
            onZoomPanChange = { nextZoom, nextPan ->
                zoomScale = nextZoom
                panOffset = nextPan
            },
            onResetZoom = resetZoom,
            drawerOpen = fullscreenDrawerOpen,
            onToggleDrawer = { fullscreenDrawerOpen = !fullscreenDrawerOpen },
            onExitFullscreen = {
                fullscreenDrawerOpen = false
                isFullscreen = false
            },
            keyboardDraft = keyboardDraft,
            onKeyboardDraftChange = { keyboardDraft = it },
            onSendText = {
                val payload = keyboardDraft
                if (payload.isNotEmpty()) {
                    onSendPcRemoteInput("key_text", null, null, null, null, null, null, payload)
                    keyboardDraft = ""
                }
            },
            onSendEnter = {
                onSendPcRemoteInput("key_text", null, null, null, null, null, null, "\n")
            },
            onSendBackspace = {
                onSendPcRemoteInput("key_text", null, null, null, null, null, null, "\b")
            },
            onTogglePcDim = {
                onTogglePcDim()
                onShowMessage(sNow("PC ekran karartma komutu gönderildi", "PC screen dim command sent"))
            },
            onSendPcPointerInput = { action, x, y, deltaY ->
                onSendPcRemoteInput(action, x, y, null, null, null, deltaY, null)
            },
        )
        return
    }

    Column(
        modifier = Modifier
            .fillMaxSize()
            .background(SenkronColors.WarmPaperCanvas)
            .navigationBarsPadding()
            .imePadding(),
    ) {
        ModuleSubTopBar(
            title = s("Medya & Ekran", "Media & Screen"),
            connectionStatus = connectionStatus,
            connectionPath = connectionPath,
            p2pConnecting = p2pConnecting,
            btConnecting = btConnecting,
            hasPendingPairChallenge = hasPendingPairChallenge,
            sessionTrusted = sessionTrusted,
            rttMs = rttMs,
            onBackHome = onBackHome,
            onStatusClick = onOpenPeerDialog,
        )

        Column(
            modifier = Modifier
                .fillMaxSize()
                .verticalScroll(rememberScrollState())
                .padding(horizontal = 16.dp, vertical = 14.dp),
            verticalArrangement = Arrangement.spacedBy(12.dp),
        ) {
            // Segmented mode selector
            Surface(
                color = SenkronColors.RecessedStone,
                shape = RoundedCornerShape(14.dp),
                border = BorderStroke(1.dp, SenkronColors.WhisperBorder),
                modifier = Modifier.fillMaxWidth(),
            ) {
                Row(
                    modifier = Modifier
                        .fillMaxWidth()
                        .padding(4.dp),
                    horizontalArrangement = Arrangement.spacedBy(4.dp),
                ) {
                    MediaModeTab.entries.forEach { tab ->
                        val active = selectedTab == tab
                        Surface(
                            onClick = { selectedTab = tab },
                            color = if (active) SenkronColors.CharcoalInk else Color.Transparent,
                            shape = RoundedCornerShape(10.dp),
                            modifier = Modifier
                                .weight(1f)
                                .heightIn(min = 44.dp),
                        ) {
                            Box(
                                contentAlignment = Alignment.Center,
                                modifier = Modifier.padding(horizontal = 10.dp, vertical = 10.dp),
                            ) {
                                Text(
                                    text = s(tab.labelTr, tab.labelEn),
                                    style = MaterialTheme.typography.labelLarge.copy(
                                        fontSize = 13.sp,
                                        fontWeight = if (active) FontWeight.SemiBold else FontWeight.Medium,
                                    ),
                                    color = if (active) SenkronColors.OnInvertedInk else SenkronColors.GraphiteBody,
                                    maxLines = 1,
                                    overflow = TextOverflow.Ellipsis,
                                )
                            }
                        }
                    }
                }
            }

            if (isBtLive) {
                BluetoothMediaGuardrailCard()
            }

            if (pendingPhoneScreenRequest != null) {
                PendingProjectionRequestCard(
                    peerName = connectedPeerName ?: s("Masaüstü", "Desktop"),
                    onApprove = launchProjectionConsent,
                    onReject = {
                        onDismissPhoneRequest()
                        onShowMessage(sNow("Ekran paylaşım isteği reddedildi", "Screen share request rejected"))
                    },
                )
            }

            when (selectedTab) {
                MediaModeTab.PC_VIEW -> {
                    PcViewerSection(
                        isTrustedLive = isTrustedLive,
                        connectionPath = connectionPath,
                        connectedPeerName = connectedPeerName ?: s("Masaüstü", "Desktop"),
                        viewingPcScreen = viewingPcScreen,
                        remoteScreenFrame = remoteScreenFrame,
                        remoteScreenStatus = remoteScreenStatus,
                        activePcCodec = activePcCodec,
                        h264RxTelemetry = h264RxTelemetry,
                        onAttachH264Surface = onAttachH264Surface,
                        onDetachH264Surface = onDetachH264Surface,
                        onRequestKeyframe = onRequestKeyframe,
                        rttMs = rttMs,
                        wifiLinkInfo = wifiLinkInfo,
                        pcDimmed = pcDimmed,
                        audioEnabled = audioEnabled,
                        onToggleAudio = onToggleAudio,
                        touchMode = touchMode,
                        onSelectTouchMode = { touchMode = it },
                        streamPreset = streamPreset,
                        onSelectStreamPreset = onSelectStreamPreset,
                        zoomScale = zoomScale,
                        panOffset = panOffset,
                        onZoomPanChange = { nextZoom, nextPan ->
                            zoomScale = nextZoom
                            panOffset = nextPan
                        },
                        onResetZoom = resetZoom,
                        keyboardDraft = keyboardDraft,
                        onKeyboardDraftChange = { keyboardDraft = it },
                        onSendText = {
                            val payload = keyboardDraft
                            if (payload.isNotEmpty()) {
                                onSendPcRemoteInput("key_text", null, null, null, null, null, null, payload)
                                keyboardDraft = ""
                            }
                        },
                        onSendEnter = {
                            onSendPcRemoteInput("key_text", null, null, null, null, null, null, "\n")
                        },
                        onSendBackspace = {
                            onSendPcRemoteInput("key_text", null, null, null, null, null, null, "\b")
                        },
                        onStartPcScreen = onStartPcScreen,
                        onStopPcScreen = onStopPcScreen,
                        onEnterFullscreen = { isFullscreen = true },
                        onTogglePcDim = {
                            onTogglePcDim()
                            onShowMessage(sNow("PC ekran karartma komutu gönderildi", "PC screen dim command sent"))
                        },
                        onSendPcPointerInput = { action, x, y, deltaY ->
                            onSendPcRemoteInput(action, x, y, null, null, null, deltaY, null)
                        },
                        onOpenPeerDialog = onOpenPeerDialog,
                    )
                }

                MediaModeTab.SHARE_PHONE -> {
                    PhoneShareSection(
                        isTrustedLive = isTrustedLive,
                        connectionPath = connectionPath,
                        connectedPeerName = connectedPeerName ?: s("Masaüstü", "Desktop"),
                        phoneScreenSharingActive = phoneScreenSharingActive,
                        phoneScreenTelemetry = phoneScreenTelemetry,
                        rttMs = rttMs,
                        wifiLinkInfo = wifiLinkInfo,
                        streamPreset = streamPreset,
                        onSelectStreamPreset = onSelectStreamPreset,
                        phoneDimmed = phoneDimmed,
                        onTogglePhoneDim = {
                            val ok = onTogglePhoneDim()
                            if (!ok) {
                                onShowMessage(
                                    sNow(
                                        "Ekran karartma için Erişilebilirlik veya Üstte Gösterme izni gerekli",
                                        "Accessibility or Display Over Apps permission required to dim screen",
                                    ),
                                )
                            }
                        },
                        isAccessibilityEnabled = isAccessibilityEnabled,
                        onStartShare = launchProjectionConsent,
                        onStopShare = {
                            onStopPhoneScreenShare()
                            onShowMessage(sNow("Telefon ekran paylaşımı durduruldu", "Phone screen sharing stopped"))
                        },
                        onOpenAccessibilitySettings = {
                            runCatching {
                                context.startActivity(Intent(Settings.ACTION_ACCESSIBILITY_SETTINGS))
                            }
                        },
                        onOpenPeerDialog = onOpenPeerDialog,
                    )
                }
            }
        }
    }
}

@Composable
private fun BluetoothMediaGuardrailCard() {
    Surface(
        color = SenkronColors.SlateWash,
        shape = RoundedCornerShape(14.dp),
        border = BorderStroke(1.dp, SenkronColors.SlateBorder),
        modifier = Modifier.fillMaxWidth(),
    ) {
        Column(
            modifier = Modifier.padding(horizontal = 14.dp, vertical = 12.dp),
            verticalArrangement = Arrangement.spacedBy(6.dp),
        ) {
            Row(
                modifier = Modifier.fillMaxWidth(),
                horizontalArrangement = Arrangement.SpaceBetween,
                verticalAlignment = Alignment.CenterVertically,
            ) {
                Row(
                    verticalAlignment = Alignment.CenterVertically,
                    horizontalArrangement = Arrangement.spacedBy(8.dp),
                ) {
                    Box(
                        modifier = Modifier
                            .size(8.dp)
                            .clip(CircleShape)
                            .background(SenkronColors.SlateInk),
                    )
                    Text(
                        text = s("Bluetooth Bağlantısı Aktif", "Bluetooth Connection Active"),
                        fontFamily = SpaceGroteskFamily,
                        fontWeight = FontWeight.Bold,
                        fontSize = 13.5.sp,
                        color = SenkronColors.SlateInk,
                    )
                }
                Surface(
                    color = SenkronColors.PurePaperSurface,
                    shape = RoundedCornerShape(9999.dp),
                ) {
                    Text(
                        text = s("Önizleme", "Preview"),
                        fontFamily = JetBrainsMonoFamily,
                        fontWeight = FontWeight.Medium,
                        fontSize = 10.5.sp,
                        color = SenkronColors.SlateInk,
                        modifier = Modifier.padding(horizontal = 8.dp, vertical = 3.dp),
                    )
                }
            }
            Text(
                text = s(
                    "2. Ekran ve canlı ses aktarımı için Ev Wi-Fi veya USB gereklidir. Bluetooth üzerinde fare ve klavye tam hızda çalışır; ekranı düşük hızlı önizleme olarak açabilirsiniz.",
                    "Home Wi-Fi or USB is required for 2nd Display and live audio. Mouse and keyboard work at full speed over Bluetooth; you can open the screen as a low-rate preview.",
                ),
                fontFamily = PlusJakartaSansFamily,
                fontSize = 12.5.sp,
                lineHeight = 18.sp,
                color = SenkronColors.GraphiteBody,
            )
        }
    }
}

@Composable
private fun FullscreenPcViewer(
    isTrustedLive: Boolean,
    connectionPath: ConnectionPath = ConnectionPath.SEARCHING,
    viewingPcScreen: Boolean,
    remoteScreenFrame: RemoteScreenFrame?,
    remoteScreenStatus: RemoteScreenStatus?,
    activePcCodec: String,
    h264RxTelemetry: RemoteScreenStatus?,
    onAttachH264Surface: (Surface) -> Unit,
    onDetachH264Surface: (Surface?) -> Unit,
    onRequestKeyframe: () -> Unit,
    touchMode: PcTouchMode,
    onSelectTouchMode: (PcTouchMode) -> Unit,
    streamPreset: ScreenStreamPreset,
    onSelectStreamPreset: (ScreenStreamPreset) -> Unit,
    pcDimmed: Boolean,
    audioEnabled: Boolean = false,
    onToggleAudio: () -> Unit = {},
    zoomScale: Float,
    panOffset: Offset,
    onZoomPanChange: (Float, Offset) -> Unit,
    onResetZoom: () -> Unit,
    drawerOpen: Boolean,
    onToggleDrawer: () -> Unit,
    onExitFullscreen: () -> Unit,
    keyboardDraft: String,
    onKeyboardDraftChange: (String) -> Unit,
    onSendText: () -> Unit,
    onSendEnter: () -> Unit,
    onSendBackspace: () -> Unit,
    onTogglePcDim: () -> Unit,
    onSendPcPointerInput: (action: String, x: Float, y: Float, deltaY: Float?) -> Unit,
) {
    Box(
        modifier = Modifier
            .fillMaxSize()
            .background(SenkronColors.VideoCanvas),
    ) {
        PcScreenInteractiveCanvas(
            isTrustedLive = isTrustedLive,
            viewingPcScreen = viewingPcScreen,
            remoteScreenFrame = remoteScreenFrame,
            remoteScreenStatus = remoteScreenStatus,
            activePcCodec = activePcCodec,
            h264RxTelemetry = h264RxTelemetry,
            onAttachH264Surface = onAttachH264Surface,
            onDetachH264Surface = onDetachH264Surface,
            onRequestKeyframe = onRequestKeyframe,
            touchMode = touchMode,
            zoomScale = zoomScale,
            panOffset = panOffset,
            onZoomPanChange = onZoomPanChange,
            onSendPcPointerInput = onSendPcPointerInput,
            modifier = Modifier.fillMaxSize(),
        )

        // Zoom indicator pill when zoomed
        if (zoomScale > 1.02f) {
            Surface(
                onClick = onResetZoom,
                color = Color(0x99181B1E),
                shape = RoundedCornerShape(9999.dp),
                border = BorderStroke(1.dp, Color(0x44FFFFFF)),
                modifier = Modifier
                    .align(Alignment.BottomStart)
                    .navigationBarsPadding()
                    .padding(16.dp)
                    .heightIn(min = 44.dp),
            ) {
                Row(
                    verticalAlignment = Alignment.CenterVertically,
                    horizontalArrangement = Arrangement.spacedBy(6.dp),
                    modifier = Modifier.padding(horizontal = 12.dp, vertical = 9.dp),
                ) {
                    Icon(
                        imageVector = Icons.Rounded.ZoomOutMap,
                        contentDescription = null,
                        tint = Color.White,
                        modifier = Modifier.size(15.dp),
                    )
                    Text(
                        text = "${String.format(Locale.US, "%.1fx", zoomScale)} · ${s("1x Sıfırla", "Reset 1x")}",
                        fontFamily = JetBrainsMonoFamily,
                        fontSize = 11.5.sp,
                        color = Color.White,
                    )
                }
            }
        }

        // Top-right translucent controls: Ses Aç / Kapat + Kontroller + Close (×)
        Row(
            modifier = Modifier
                .align(Alignment.TopEnd)
                .statusBarsPadding()
                .padding(16.dp),
            horizontalArrangement = Arrangement.spacedBy(8.dp),
            verticalAlignment = Alignment.CenterVertically,
        ) {
            if (isTrustedLive) {
                val isBtLive = connectionPath == ConnectionPath.BLUETOOTH
                val audioCd = if (isBtLive) {
                    s("Ses (Wi-Fi / USB Gerekli)", "Audio (Wi-Fi / USB Required)")
                } else {
                    s("Ses Aç / Kapat", "Toggle Audio")
                }
                Surface(
                    onClick = onToggleAudio,
                    enabled = !isBtLive,
                    color = when {
                        isBtLive -> SenkronColors.RecessedStone
                        audioEnabled -> SenkronColors.SyncEmeraldWash
                        else -> SenkronColors.RecessedStone
                    },
                    shape = RoundedCornerShape(9999.dp),
                    border = BorderStroke(
                        1.dp,
                        when {
                            isBtLive -> SenkronColors.WhisperBorder
                            audioEnabled -> SenkronColors.SyncEmerald.copy(alpha = 0.35f)
                            else -> SenkronColors.WhisperBorder
                        },
                    ),
                    modifier = Modifier
                        .heightIn(min = 36.dp)
                        .semantics { contentDescription = audioCd },
                ) {
                    Row(
                        verticalAlignment = Alignment.CenterVertically,
                        horizontalArrangement = Arrangement.spacedBy(6.dp),
                        modifier = Modifier.padding(horizontal = 12.dp, vertical = 8.dp),
                    ) {
                        if (!isBtLive && audioEnabled) {
                            Box(
                                modifier = Modifier
                                    .size(8.dp)
                                    .clip(CircleShape)
                                    .background(SenkronColors.SyncEmerald),
                            )
                        }
                        Text(
                            text = when {
                                isBtLive -> s("Ses (Wi-Fi / USB Gerekli)", "Audio (Wi-Fi / USB Required)")
                                audioEnabled -> s("Ses Açık", "Audio On")
                                else -> s("Ses Kapalı", "Audio Off")
                            },
                            style = MaterialTheme.typography.labelLarge.copy(fontSize = 12.sp),
                            color = when {
                                isBtLive -> SenkronColors.MutedSteel
                                audioEnabled -> SenkronColors.SyncEmerald
                                else -> SenkronColors.GraphiteBody
                            },
                        )
                    }
                }
            }

            Surface(
                onClick = onToggleDrawer,
                color = if (drawerOpen) SenkronColors.BurntTerracotta else Color(0x99181B1E),
                shape = RoundedCornerShape(9999.dp),
                border = BorderStroke(1.dp, Color(0x44FFFFFF)),
                modifier = Modifier.heightIn(min = 44.dp),
            ) {
                Row(
                    verticalAlignment = Alignment.CenterVertically,
                    horizontalArrangement = Arrangement.spacedBy(6.dp),
                    modifier = Modifier.padding(horizontal = 14.dp, vertical = 10.dp),
                ) {
                    Icon(
                        imageVector = Icons.Outlined.Tune,
                        contentDescription = null,
                        tint = Color.White,
                        modifier = Modifier.size(16.dp),
                    )
                    Text(
                        text = s("Kontroller", "Controls"),
                        style = MaterialTheme.typography.labelLarge.copy(fontSize = 12.5.sp),
                        color = Color.White,
                    )
                }
            }

            Surface(
                onClick = onExitFullscreen,
                color = Color(0x99181B1E),
                shape = CircleShape,
                border = BorderStroke(1.dp, Color(0x44FFFFFF)),
                modifier = Modifier.size(44.dp),
            ) {
                Box(contentAlignment = Alignment.Center) {
                    Icon(
                        imageVector = Icons.Rounded.Close,
                        contentDescription = s("Tam ekrandan çık", "Exit fullscreen"),
                        tint = Color.White,
                        modifier = Modifier.size(22.dp),
                    )
                }
            }
        }

        // Collapsible translucent drawer
        AnimatedVisibility(
            visible = drawerOpen,
            enter = fadeIn() + slideInHorizontally(initialOffsetX = { it / 2 }),
            exit = fadeOut() + slideOutHorizontally(targetOffsetX = { it / 2 }),
            modifier = Modifier
                .align(Alignment.TopEnd)
                .statusBarsPadding()
                .padding(top = 68.dp, end = 16.dp, bottom = 16.dp),
        ) {
            Surface(
                color = Color(0xBD18181B),
                shape = RoundedCornerShape(16.dp),
                border = BorderStroke(1.dp, Color(0x33FFFFFF)),
                modifier = Modifier
                    .widthIn(min = 280.dp, max = 340.dp)
                    .imePadding(),
            ) {
                Column(
                    modifier = Modifier
                        .verticalScroll(rememberScrollState())
                        .padding(14.dp),
                    verticalArrangement = Arrangement.spacedBy(12.dp),
                ) {
                    Text(
                        text = s("Dokunma Modu", "Touch Mode"),
                        style = MaterialTheme.typography.labelLarge.copy(fontSize = 12.sp),
                        color = Color(0xFFD4D4D8),
                    )
                    Row(
                        modifier = Modifier
                            .fillMaxWidth()
                            .horizontalScroll(rememberScrollState()),
                        horizontalArrangement = Arrangement.spacedBy(6.dp),
                    ) {
                        PcTouchMode.entries.forEach { mode ->
                            val selected = touchMode == mode
                            Surface(
                                onClick = { onSelectTouchMode(mode) },
                                color = if (selected) SenkronColors.BurntTerracotta else Color(0x28FFFFFF),
                                shape = RoundedCornerShape(8.dp),
                                modifier = Modifier.heightIn(min = 40.dp),
                            ) {
                                Box(
                                    contentAlignment = Alignment.Center,
                                    modifier = Modifier.padding(horizontal = 10.dp, vertical = 8.dp),
                                ) {
                                    Text(
                                        text = s(mode.labelTr, mode.labelEn),
                                        style = MaterialTheme.typography.labelLarge.copy(fontSize = 12.sp),
                                        color = Color.White,
                                    )
                                }
                            }
                        }
                    }

                    Row(
                        modifier = Modifier.fillMaxWidth(),
                        horizontalArrangement = Arrangement.spacedBy(8.dp),
                    ) {
                        Surface(
                            onClick = onResetZoom,
                            color = Color(0x28FFFFFF),
                            shape = RoundedCornerShape(10.dp),
                            modifier = Modifier
                                .weight(1f)
                                .heightIn(min = 42.dp),
                        ) {
                            Box(
                                contentAlignment = Alignment.Center,
                                modifier = Modifier.padding(horizontal = 8.dp, vertical = 8.dp),
                            ) {
                                Text(
                                    text = s("Zoom 1x Sıfırla", "Reset Zoom 1x"),
                                    style = MaterialTheme.typography.labelLarge.copy(fontSize = 12.sp),
                                    color = Color.White,
                                )
                            }
                        }

                        Surface(
                            onClick = { onTogglePcDim() },
                            enabled = isTrustedLive,
                            color = when {
                                !isTrustedLive -> Color(0x16FFFFFF)
                                pcDimmed -> SenkronColors.BurntTerracotta
                                else -> Color(0x28FFFFFF)
                            },
                            shape = RoundedCornerShape(10.dp),
                            modifier = Modifier
                                .weight(1f)
                                .heightIn(min = 44.dp),
                        ) {
                            Box(
                                contentAlignment = Alignment.Center,
                                modifier = Modifier.padding(horizontal = 8.dp, vertical = 8.dp),
                            ) {
                                Text(
                                    text = if (pcDimmed) {
                                        s("PC Parlaklığını Aç", "Restore PC Brightness")
                                    } else {
                                        s("PC Karart (%5)", "Dim PC (5%)")
                                    },
                                    style = MaterialTheme.typography.labelLarge.copy(fontSize = 12.sp),
                                    color = if (isTrustedLive) Color.White else Color(0x88FFFFFF),
                                )
                            }
                        }
                    }

                    Text(
                        text = s("Kalite", "Quality"),
                        style = MaterialTheme.typography.labelLarge.copy(fontSize = 12.sp),
                        color = Color(0xFFD4D4D8),
                    )
                    if (connectionPath == ConnectionPath.BLUETOOTH) {
                        Surface(
                            color = SenkronColors.SlateWash,
                            shape = RoundedCornerShape(10.dp),
                            border = BorderStroke(1.dp, SenkronColors.SlateBorder),
                            modifier = Modifier
                                .fillMaxWidth()
                                .heightIn(min = 40.dp),
                        ) {
                            Row(
                                verticalAlignment = Alignment.CenterVertically,
                                horizontalArrangement = Arrangement.spacedBy(8.dp),
                                modifier = Modifier.padding(horizontal = 12.dp, vertical = 9.dp),
                            ) {
                                Box(
                                    modifier = Modifier
                                        .size(7.dp)
                                        .clip(CircleShape)
                                        .background(SenkronColors.SlateInk),
                                )
                                Text(
                                    text = "640p · 5–8 FPS · Bluetooth",
                                    fontFamily = JetBrainsMonoFamily,
                                    fontSize = 11.5.sp,
                                    fontWeight = FontWeight.Medium,
                                    color = SenkronColors.SlateInk,
                                    maxLines = 1,
                                    overflow = TextOverflow.Ellipsis,
                                )
                            }
                        }
                    } else {
                        Row(
                            modifier = Modifier
                                .fillMaxWidth()
                                .horizontalScroll(rememberScrollState()),
                            horizontalArrangement = Arrangement.spacedBy(6.dp),
                        ) {
                            ScreenStreamPreset.entries.forEach { preset ->
                                val selected = streamPreset == preset
                                Surface(
                                    onClick = { onSelectStreamPreset(preset) },
                                    color = if (selected) SenkronColors.BurntTerracotta else Color(0x28FFFFFF),
                                    shape = RoundedCornerShape(8.dp),
                                    modifier = Modifier.heightIn(min = 40.dp),
                                ) {
                                    Box(
                                        contentAlignment = Alignment.Center,
                                        modifier = Modifier.padding(horizontal = 10.dp, vertical = 8.dp),
                                    ) {
                                        Text(
                                            text = preset.localizedShortLabel(),
                                            style = MaterialTheme.typography.labelLarge.copy(fontSize = 12.sp),
                                            color = Color.White,
                                            maxLines = 1,
                                        )
                                    }
                                }
                            }
                        }
                    }

                    Text(
                        text = s("Hızlı Klavye", "Quick Keyboard"),
                        style = MaterialTheme.typography.labelLarge.copy(fontSize = 12.sp),
                        color = Color(0xFFD4D4D8),
                    )
                    Surface(
                        color = Color(0x24FFFFFF),
                        shape = RoundedCornerShape(10.dp),
                        border = BorderStroke(1.dp, Color(0x33FFFFFF)),
                        modifier = Modifier.fillMaxWidth(),
                    ) {
                        BasicTextField(
                            value = keyboardDraft,
                            onValueChange = onKeyboardDraftChange,
                            singleLine = true,
                            cursorBrush = SolidColor(SenkronColors.BurntTerracotta),
                            textStyle = MaterialTheme.typography.bodyMedium.copy(
                                fontFamily = PlusJakartaSansFamily,
                                color = Color.White,
                            ),
                            keyboardOptions = KeyboardOptions(imeAction = ImeAction.Send),
                            keyboardActions = KeyboardActions(
                                onSend = { if (isTrustedLive) onSendText() },
                            ),
                            decorationBox = { inner ->
                                Box(
                                    modifier = Modifier
                                        .fillMaxWidth()
                                        .padding(horizontal = 10.dp, vertical = 10.dp),
                                ) {
                                    if (keyboardDraft.isEmpty()) {
                                        Text(
                                            text = s("Bilgisayara metin yaz...", "Type text to PC..."),
                                            style = MaterialTheme.typography.bodyMedium.copy(fontSize = 13.sp),
                                            color = Color(0xFFA1A1AA),
                                        )
                                    }
                                    inner()
                                }
                            },
                        )
                    }

                    Row(
                        modifier = Modifier.fillMaxWidth(),
                        horizontalArrangement = Arrangement.spacedBy(6.dp),
                    ) {
                        Surface(
                            onClick = { if (isTrustedLive && keyboardDraft.isNotEmpty()) onSendText() },
                            color = SenkronColors.BurntTerracotta,
                            shape = RoundedCornerShape(8.dp),
                            modifier = Modifier
                                .weight(1.2f)
                                .heightIn(min = 42.dp),
                        ) {
                            Box(contentAlignment = Alignment.Center) {
                                Text(
                                    text = s("Gönder", "Send"),
                                    style = MaterialTheme.typography.labelLarge.copy(fontSize = 12.sp),
                                    color = Color.White,
                                )
                            }
                        }
                        Surface(
                            onClick = { if (isTrustedLive) onSendEnter() },
                            color = Color(0x28FFFFFF),
                            shape = RoundedCornerShape(8.dp),
                            modifier = Modifier
                                .weight(1f)
                                .heightIn(min = 42.dp),
                        ) {
                            Box(contentAlignment = Alignment.Center) {
                                Text(
                                    text = "Enter",
                                    style = MaterialTheme.typography.labelLarge.copy(fontSize = 12.sp),
                                    color = Color.White,
                                )
                            }
                        }
                        Surface(
                            onClick = { if (isTrustedLive) onSendBackspace() },
                            color = Color(0x28FFFFFF),
                            shape = RoundedCornerShape(8.dp),
                            modifier = Modifier
                                .weight(0.9f)
                                .heightIn(min = 42.dp),
                        ) {
                            Box(contentAlignment = Alignment.Center) {
                                Text(
                                    text = s("Sil", "Del"),
                                    style = MaterialTheme.typography.labelLarge.copy(fontSize = 12.sp),
                                    color = Color.White,
                                )
                            }
                        }
                    }
                }
            }
        }
    }
}

@Composable
private fun PcViewerSection(
    isTrustedLive: Boolean,
    connectionPath: ConnectionPath = ConnectionPath.SEARCHING,
    connectedPeerName: String,
    viewingPcScreen: Boolean,
    remoteScreenFrame: RemoteScreenFrame?,
    remoteScreenStatus: RemoteScreenStatus?,
    activePcCodec: String,
    h264RxTelemetry: RemoteScreenStatus?,
    onAttachH264Surface: (Surface) -> Unit,
    onDetachH264Surface: (Surface?) -> Unit,
    onRequestKeyframe: () -> Unit,
    rttMs: Long?,
    wifiLinkInfo: WifiLinkInfo,
    pcDimmed: Boolean,
    audioEnabled: Boolean = false,
    onToggleAudio: () -> Unit = {},
    touchMode: PcTouchMode,
    onSelectTouchMode: (PcTouchMode) -> Unit,
    streamPreset: ScreenStreamPreset,
    onSelectStreamPreset: (ScreenStreamPreset) -> Unit,
    zoomScale: Float,
    panOffset: Offset,
    onZoomPanChange: (Float, Offset) -> Unit,
    onResetZoom: () -> Unit,
    keyboardDraft: String,
    onKeyboardDraftChange: (String) -> Unit,
    onSendText: () -> Unit,
    onSendEnter: () -> Unit,
    onSendBackspace: () -> Unit,
    onStartPcScreen: () -> Unit,
    onStopPcScreen: () -> Unit,
    onEnterFullscreen: () -> Unit,
    onTogglePcDim: () -> Unit,
    onSendPcPointerInput: (action: String, x: Float, y: Float, deltaY: Float?) -> Unit,
    onOpenPeerDialog: () -> Unit,
) {
    val isH264 = activePcCodec == "h264"
    val activeFps = (if (isH264) h264RxTelemetry?.fps else remoteScreenFrame?.measuredFps)?.takeIf { it > 0 }
        ?: remoteScreenStatus?.fps?.takeIf { it > 0 }
        ?: 0
    val activeW = (if (isH264) h264RxTelemetry?.width else remoteScreenFrame?.width)?.takeIf { it > 0 }
        ?: remoteScreenStatus?.width
        ?: remoteScreenFrame?.width
        ?: 0
    val activeH = (if (isH264) h264RxTelemetry?.height else remoteScreenFrame?.height)?.takeIf { it > 0 }
        ?: remoteScreenStatus?.height
        ?: remoteScreenFrame?.height
        ?: 0
    val activeRtt = remoteScreenFrame?.latencyMs ?: rttMs
    val streamActive = viewingPcScreen || remoteScreenFrame != null || h264RxTelemetry != null
    val codecLabel = if (isH264) "H.264 HW" else "JPEG"
    val isBtLive = isTrustedLive && connectionPath == ConnectionPath.BLUETOOTH

    // Meta + Telemetry header (same line)
    Row(
        modifier = Modifier.fillMaxWidth(),
        horizontalArrangement = Arrangement.SpaceBetween,
        verticalAlignment = Alignment.CenterVertically,
    ) {
        Row(
            verticalAlignment = Alignment.CenterVertically,
            horizontalArrangement = Arrangement.spacedBy(8.dp),
            modifier = Modifier
                .weight(1f)
                .padding(end = 8.dp),
        ) {
            Icon(
                imageVector = Icons.Outlined.DesktopWindows,
                contentDescription = s("Masaüstü cihaz", "Desktop device"),
                tint = SenkronColors.CharcoalInk,
                modifier = Modifier.size(18.dp),
            )
            Text(
                text = "$connectedPeerName · Windows",
                style = MaterialTheme.typography.titleMedium,
                color = SenkronColors.CharcoalInk,
                maxLines = 1,
                overflow = TextOverflow.Ellipsis,
            )
        }

        Row(
            verticalAlignment = Alignment.CenterVertically,
            horizontalArrangement = Arrangement.spacedBy(6.dp),
            modifier = Modifier.horizontalScroll(rememberScrollState()),
        ) {
            WifiBadgePill(
                wifiLinkInfo = wifiLinkInfo,
                connectionPath = connectionPath,
                rttMs = if (streamActive) activeRtt else rttMs,
                isTrustedLive = isTrustedLive,
            )
            if (streamActive) {
                val resPart = if (activeW > 0 && activeH > 0) " · ${activeW}x${activeH}" else ""
                val msPart = if (activeRtt != null) " · $activeRtt ms" else ""
                Surface(
                    color = SenkronColors.SyncEmeraldWash,
                    shape = RoundedCornerShape(9999.dp),
                    border = BorderStroke(1.dp, SenkronColors.SyncEmeraldBorder),
                ) {
                    Row(
                        modifier = Modifier.padding(horizontal = 9.dp, vertical = 5.dp),
                        verticalAlignment = Alignment.CenterVertically,
                        horizontalArrangement = Arrangement.spacedBy(5.dp),
                    ) {
                        Box(
                            modifier = Modifier
                                .size(6.dp)
                                .clip(CircleShape)
                                .background(SenkronColors.SyncEmerald),
                        )
                        Text(
                            text = "$codecLabel · $activeFps FPS$msPart$resPart",
                            fontFamily = JetBrainsMonoFamily,
                            fontSize = 11.sp,
                            fontWeight = FontWeight.Medium,
                            color = SenkronColors.SyncEmerald,
                            maxLines = 1,
                        )
                    }
                }
            }
        }
    }

    // Charcoal Ink Frame
    val frameAspect = remember(activeW, activeH) {
        val w = if (activeW > 0) activeW else 16
        val h = if (activeH > 0) activeH else 9
        (w.toFloat() / h.toFloat()).coerceIn(0.45f, 2.4f)
    }

    Surface(
        color = SenkronColors.VideoCanvas,
        shape = RoundedCornerShape(16.dp),
        border = BorderStroke(1.dp, SenkronColors.WhisperBorder),
        modifier = Modifier
            .fillMaxWidth()
            .aspectRatio(frameAspect),
    ) {
        Box(modifier = Modifier.fillMaxSize()) {
            PcScreenInteractiveCanvas(
                isTrustedLive = isTrustedLive,
                viewingPcScreen = viewingPcScreen,
                remoteScreenFrame = remoteScreenFrame,
                remoteScreenStatus = remoteScreenStatus,
                activePcCodec = activePcCodec,
                h264RxTelemetry = h264RxTelemetry,
                onAttachH264Surface = onAttachH264Surface,
                onDetachH264Surface = onDetachH264Surface,
                onRequestKeyframe = onRequestKeyframe,
                touchMode = touchMode,
                zoomScale = zoomScale,
                panOffset = panOffset,
                onZoomPanChange = onZoomPanChange,
                onSendPcPointerInput = onSendPcPointerInput,
                modifier = Modifier.fillMaxSize(),
            )

            if (zoomScale > 1.02f) {
                Surface(
                    onClick = onResetZoom,
                    color = Color(0x99181B1E),
                    shape = RoundedCornerShape(9999.dp),
                    border = BorderStroke(1.dp, Color(0x44FFFFFF)),
                    modifier = Modifier
                        .align(Alignment.BottomStart)
                        .padding(10.dp),
                ) {
                    Row(
                        verticalAlignment = Alignment.CenterVertically,
                        horizontalArrangement = Arrangement.spacedBy(5.dp),
                        modifier = Modifier.padding(horizontal = 10.dp, vertical = 6.dp),
                    ) {
                        Icon(
                            imageVector = Icons.Rounded.ZoomOutMap,
                            contentDescription = null,
                            tint = Color.White,
                            modifier = Modifier.size(13.dp),
                        )
                        Text(
                            text = "${String.format(Locale.US, "%.1fx", zoomScale)} · ${s("1x Sıfırla", "Reset 1x")}",
                            fontFamily = JetBrainsMonoFamily,
                            fontSize = 11.sp,
                            color = Color.White,
                        )
                    }
                }
            }
        }
    }

    // Start / Stop + Tam Ekran row
    Row(
        modifier = Modifier.fillMaxWidth(),
        horizontalArrangement = Arrangement.spacedBy(8.dp),
        verticalAlignment = Alignment.CenterVertically,
    ) {
        if (streamActive) {
            Button(
                onClick = onStopPcScreen,
                colors = ButtonDefaults.buttonColors(
                    containerColor = SenkronColors.CrimsonDelete,
                    contentColor = SenkronColors.OnAccentWhite,
                ),
                shape = RoundedCornerShape(12.dp),
                modifier = Modifier
                    .weight(1f)
                    .height(48.dp),
            ) {
                Icon(
                    imageVector = Icons.Outlined.StopCircle,
                    contentDescription = null,
                    modifier = Modifier.size(18.dp),
                )
                Spacer(modifier = Modifier.width(8.dp))
                Text(
                    text = s("Durdur", "Stop"),
                    style = MaterialTheme.typography.labelLarge,
                )
            }
        } else {
            Button(
                onClick = if (isTrustedLive) onStartPcScreen else onOpenPeerDialog,
                colors = ButtonDefaults.buttonColors(
                    containerColor = if (isBtLive) SenkronColors.SlateInk else SenkronColors.BurntTerracotta,
                    contentColor = if (isBtLive) SenkronColors.OnInvertedInk else SenkronColors.OnAccentWhite,
                ),
                shape = RoundedCornerShape(12.dp),
                modifier = Modifier
                    .weight(1f)
                    .height(48.dp),
            ) {
                Icon(
                    imageVector = Icons.Outlined.DesktopWindows,
                    contentDescription = null,
                    modifier = Modifier.size(18.dp),
                )
                Spacer(modifier = Modifier.width(8.dp))
                Text(
                    text = when {
                        isBtLive -> s("Düşük Hızlı Önizleme Başlat", "Start Low-Rate Preview")
                        isTrustedLive -> s("PC Ekranını Başlat", "Start PC Screen")
                        else -> s("Bilgisayara Bağlan", "Connect to PC")
                    },
                    style = MaterialTheme.typography.labelLarge,
                    maxLines = 1,
                    overflow = TextOverflow.Ellipsis,
                )
            }
        }

        Surface(
            onClick = onEnterFullscreen,
            color = SenkronColors.RecessedStone,
            shape = RoundedCornerShape(12.dp),
            border = BorderStroke(1.dp, SenkronColors.WhisperBorder),
            modifier = Modifier.height(48.dp),
        ) {
            Row(
                verticalAlignment = Alignment.CenterVertically,
                horizontalArrangement = Arrangement.spacedBy(6.dp),
                modifier = Modifier.padding(horizontal = 14.dp),
            ) {
                Icon(
                    imageVector = Icons.Rounded.Fullscreen,
                    contentDescription = null,
                    tint = SenkronColors.CharcoalInk,
                    modifier = Modifier.size(18.dp),
                )
                Text(
                    text = s("Tam Ekran", "Fullscreen"),
                    style = MaterialTheme.typography.labelLarge,
                    color = SenkronColors.CharcoalInk,
                )
            }
        }
    }

    if (isTrustedLive) {
        val audioCd = if (isBtLive) {
            s("Ses (Wi-Fi / USB Gerekli)", "Audio (Wi-Fi / USB Required)")
        } else {
            s("Ses Aç / Kapat", "Toggle Audio")
        }
        Surface(
            onClick = onToggleAudio,
            enabled = !isBtLive,
            color = when {
                isBtLive -> SenkronColors.RecessedStone
                audioEnabled -> SenkronColors.SyncEmeraldWash
                else -> SenkronColors.RecessedStone
            },
            shape = RoundedCornerShape(10.dp),
            border = BorderStroke(
                1.dp,
                when {
                    isBtLive -> SenkronColors.WhisperBorder
                    audioEnabled -> SenkronColors.SyncEmerald.copy(alpha = 0.35f)
                    else -> SenkronColors.WhisperBorder
                },
            ),
            modifier = Modifier
                .fillMaxWidth()
                .heightIn(min = 40.dp)
                .semantics { contentDescription = audioCd },
        ) {
            Row(
                verticalAlignment = Alignment.CenterVertically,
                horizontalArrangement = Arrangement.Center,
                modifier = Modifier.padding(horizontal = 14.dp, vertical = 9.dp),
            ) {
                if (!isBtLive && audioEnabled) {
                    Box(
                        modifier = Modifier
                            .size(8.dp)
                            .clip(CircleShape)
                            .background(SenkronColors.SyncEmerald),
                    )
                    Spacer(modifier = Modifier.width(6.dp))
                }
                Text(
                    text = when {
                        isBtLive -> s("Ses (Wi-Fi / USB Gerekli)", "Audio (Wi-Fi / USB Required)")
                        audioEnabled -> s("Ses Açık (Kapat)", "Audio On (Mute)")
                        else -> s("Ses Aç / Kapat", "Toggle Audio")
                    },
                    style = MaterialTheme.typography.labelLarge.copy(fontSize = 13.sp),
                    color = when {
                        isBtLive -> SenkronColors.MutedSteel
                        audioEnabled -> SenkronColors.SyncEmerald
                        else -> SenkronColors.GraphiteBody
                    },
                )
            }
        }
    }

    // Resolution preset + PC Dim (%5) card
    StreamPresetAndDimCard(
        streamPreset = streamPreset,
        onSelectStreamPreset = onSelectStreamPreset,
        dimActionLabel = if (pcDimmed) {
            s("PC Parlaklığını Aç", "Restore PC Brightness")
        } else {
            s("PC Karart (%5)", "Dim PC (5%)")
        },
        dimActive = pcDimmed,
        dimEnabled = isTrustedLive,
        onToggleDim = onTogglePcDim,
        isBluetooth = connectionPath == ConnectionPath.BLUETOOTH,
    )

    // Interaction Mode Chips (>= 44dp touch targets)
    Surface(
        color = SenkronColors.PurePaperSurface,
        shape = RoundedCornerShape(16.dp),
        border = BorderStroke(1.dp, SenkronColors.WhisperBorder),
        modifier = Modifier.fillMaxWidth(),
    ) {
        Column(
            modifier = Modifier.padding(14.dp),
            verticalArrangement = Arrangement.spacedBy(10.dp),
        ) {
            Row(
                verticalAlignment = Alignment.CenterVertically,
                horizontalArrangement = Arrangement.spacedBy(6.dp),
            ) {
                Icon(
                    imageVector = Icons.Outlined.Mouse,
                    contentDescription = null,
                    tint = SenkronColors.MutedSteel,
                    modifier = Modifier.size(16.dp),
                )
                Text(
                    text = s(
                        "Dokunma Modu (Uzun Bas = Sağ Tık)",
                        "Touch Mode (Long Press = Right Click)",
                    ),
                    style = MaterialTheme.typography.labelLarge,
                    color = SenkronColors.CharcoalInk,
                )
            }

            Row(
                modifier = Modifier
                    .fillMaxWidth()
                    .horizontalScroll(rememberScrollState()),
                horizontalArrangement = Arrangement.spacedBy(8.dp),
            ) {
                PcTouchMode.entries.forEach { mode ->
                    val selected = touchMode == mode
                    Surface(
                        onClick = { onSelectTouchMode(mode) },
                        color = if (selected) SenkronColors.CharcoalInk else SenkronColors.RecessedStone,
                        shape = RoundedCornerShape(10.dp),
                        border = BorderStroke(
                            1.dp,
                            if (selected) SenkronColors.CharcoalInk else SenkronColors.WhisperBorder,
                        ),
                        modifier = Modifier.heightIn(min = 44.dp),
                    ) {
                        Box(
                            contentAlignment = Alignment.Center,
                            modifier = Modifier.padding(horizontal = 14.dp, vertical = 10.dp),
                        ) {
                            Text(
                                text = s(mode.labelTr, mode.labelEn),
                                style = MaterialTheme.typography.labelLarge.copy(fontSize = 12.5.sp),
                                color = if (selected) SenkronColors.OnInvertedInk else SenkronColors.GraphiteBody,
                            )
                        }
                    }
                }
            }
        }
    }

    // Compact PC Keyboard Bar
    Surface(
        color = SenkronColors.PurePaperSurface,
        shape = RoundedCornerShape(16.dp),
        border = BorderStroke(1.dp, SenkronColors.WhisperBorder),
        modifier = Modifier.fillMaxWidth(),
    ) {
        Column(
            modifier = Modifier.padding(14.dp),
            verticalArrangement = Arrangement.spacedBy(10.dp),
        ) {
            Text(
                text = s("Bilgisayar Klavyesi", "PC Keyboard"),
                style = MaterialTheme.typography.labelLarge,
                color = SenkronColors.CharcoalInk,
            )

            Surface(
                color = SenkronColors.RecessedStone,
                shape = RoundedCornerShape(12.dp),
                border = BorderStroke(1.dp, SenkronColors.WhisperBorder),
                modifier = Modifier.fillMaxWidth(),
            ) {
                BasicTextField(
                    value = keyboardDraft,
                    onValueChange = onKeyboardDraftChange,
                    singleLine = true,
                    cursorBrush = SolidColor(SenkronColors.BurntTerracotta),
                    textStyle = MaterialTheme.typography.bodyMedium.copy(
                        fontFamily = PlusJakartaSansFamily,
                        color = SenkronColors.CharcoalInk,
                    ),
                    keyboardOptions = KeyboardOptions(imeAction = ImeAction.Send),
                    keyboardActions = KeyboardActions(
                        onSend = { if (isTrustedLive) onSendText() },
                    ),
                    decorationBox = { inner ->
                        Box(
                            modifier = Modifier
                                .fillMaxWidth()
                                .padding(horizontal = 12.dp, vertical = 12.dp),
                        ) {
                            if (keyboardDraft.isEmpty()) {
                                Text(
                                    text = s("Bilgisayara metin yaz...", "Type text to PC..."),
                                    style = MaterialTheme.typography.bodyMedium,
                                    color = SenkronColors.MutedSteel,
                                )
                            }
                            inner()
                        }
                    },
                )
            }

            Row(
                modifier = Modifier.fillMaxWidth(),
                horizontalArrangement = Arrangement.spacedBy(8.dp),
            ) {
                Button(
                    onClick = onSendText,
                    enabled = isTrustedLive && keyboardDraft.isNotEmpty(),
                    colors = ButtonDefaults.buttonColors(
                        containerColor = SenkronColors.BurntTerracotta,
                        contentColor = SenkronColors.OnAccentWhite,
                    ),
                    shape = RoundedCornerShape(10.dp),
                    contentPadding = PaddingValues(horizontal = 14.dp, vertical = 10.dp),
                    modifier = Modifier
                        .weight(1.3f)
                        .heightIn(min = 44.dp),
                ) {
                    Icon(
                        imageVector = Icons.AutoMirrored.Rounded.Send,
                        contentDescription = null,
                        modifier = Modifier.size(16.dp),
                    )
                    Spacer(modifier = Modifier.width(6.dp))
                    Text(
                        text = s("Gönder", "Send"),
                        style = MaterialTheme.typography.labelLarge.copy(fontSize = 13.sp),
                    )
                }

                Surface(
                    onClick = { if (isTrustedLive) onSendEnter() },
                    color = SenkronColors.RecessedStone,
                    shape = RoundedCornerShape(10.dp),
                    border = BorderStroke(1.dp, SenkronColors.WhisperBorder),
                    modifier = Modifier
                        .weight(1f)
                        .heightIn(min = 44.dp),
                ) {
                    Row(
                        verticalAlignment = Alignment.CenterVertically,
                        horizontalArrangement = Arrangement.Center,
                        modifier = Modifier.padding(horizontal = 10.dp, vertical = 10.dp),
                    ) {
                        Icon(
                            imageVector = Icons.AutoMirrored.Rounded.KeyboardReturn,
                            contentDescription = null,
                            tint = SenkronColors.CharcoalInk,
                            modifier = Modifier.size(15.dp),
                        )
                        Spacer(modifier = Modifier.width(5.dp))
                        Text(
                            text = "Enter",
                            style = MaterialTheme.typography.labelLarge.copy(fontSize = 12.5.sp),
                            color = SenkronColors.CharcoalInk,
                        )
                    }
                }

                Surface(
                    onClick = { if (isTrustedLive) onSendBackspace() },
                    color = SenkronColors.RecessedStone,
                    shape = RoundedCornerShape(10.dp),
                    border = BorderStroke(1.dp, SenkronColors.WhisperBorder),
                    modifier = Modifier
                        .weight(0.9f)
                        .heightIn(min = 44.dp),
                ) {
                    Row(
                        verticalAlignment = Alignment.CenterVertically,
                        horizontalArrangement = Arrangement.Center,
                        modifier = Modifier.padding(horizontal = 10.dp, vertical = 10.dp),
                    ) {
                        Icon(
                            imageVector = Icons.AutoMirrored.Rounded.Backspace,
                            contentDescription = null,
                            tint = SenkronColors.CharcoalInk,
                            modifier = Modifier.size(15.dp),
                        )
                        Spacer(modifier = Modifier.width(5.dp))
                        Text(
                            text = s("Sil", "Del"),
                            style = MaterialTheme.typography.labelLarge.copy(fontSize = 12.5.sp),
                            color = SenkronColors.CharcoalInk,
                        )
                    }
                }
            }
        }
    }
}

@Composable
private fun PhoneShareSection(
    isTrustedLive: Boolean,
    connectionPath: ConnectionPath = ConnectionPath.SEARCHING,
    connectedPeerName: String,
    phoneScreenSharingActive: Boolean,
    phoneScreenTelemetry: RemoteScreenStatus?,
    rttMs: Long?,
    wifiLinkInfo: WifiLinkInfo,
    streamPreset: ScreenStreamPreset,
    onSelectStreamPreset: (ScreenStreamPreset) -> Unit,
    phoneDimmed: Boolean,
    onTogglePhoneDim: () -> Unit,
    isAccessibilityEnabled: Boolean,
    onStartShare: () -> Unit,
    onStopShare: () -> Unit,
    onOpenAccessibilitySettings: () -> Unit,
    onOpenPeerDialog: () -> Unit,
) {
    val isBtLive = isTrustedLive && connectionPath == ConnectionPath.BLUETOOTH
    Surface(
        color = SenkronColors.PurePaperSurface,
        shape = RoundedCornerShape(18.dp),
        border = BorderStroke(
            width = if (phoneScreenSharingActive) 1.5.dp else 1.dp,
            color = if (phoneScreenSharingActive) SenkronColors.SyncEmerald else SenkronColors.WhisperBorder,
        ),
        modifier = Modifier.fillMaxWidth(),
    ) {
        Column(
            modifier = Modifier.padding(18.dp),
            verticalArrangement = Arrangement.spacedBy(14.dp),
        ) {
            Row(
                modifier = Modifier.fillMaxWidth(),
                horizontalArrangement = Arrangement.SpaceBetween,
                verticalAlignment = Alignment.CenterVertically,
            ) {
                Row(
                    verticalAlignment = Alignment.CenterVertically,
                    horizontalArrangement = Arrangement.spacedBy(10.dp),
                    modifier = Modifier.weight(1f),
                ) {
                    Surface(
                        color = if (phoneScreenSharingActive) SenkronColors.SyncEmeraldWash else SenkronColors.TerracottaWash,
                        shape = RoundedCornerShape(12.dp),
                    ) {
                        Box(
                            modifier = Modifier.size(42.dp),
                            contentAlignment = Alignment.Center,
                        ) {
                            Icon(
                                imageVector = Icons.Outlined.PhoneAndroid,
                                contentDescription = null,
                                tint = if (phoneScreenSharingActive) SenkronColors.SyncEmerald else SenkronColors.BurntTerracotta,
                                modifier = Modifier.size(22.dp),
                            )
                        }
                    }
                    Column(verticalArrangement = Arrangement.spacedBy(2.dp)) {
                        Text(
                            text = s("Telefon Ekranını Yansıt", "Mirror Phone Screen"),
                            style = MaterialTheme.typography.titleMedium.copy(fontWeight = FontWeight.Bold),
                            color = SenkronColors.CharcoalInk,
                        )
                        Text(
                            text = if (phoneScreenSharingActive) {
                                s(
                                    "$connectedPeerName cihazına canlı akış açık",
                                    "Live stream active to $connectedPeerName",
                                )
                            } else {
                                s(
                                    "Güvenli bağlantı üzerinden doğrudan $connectedPeerName ekranına aktar",
                                    "Stream directly to $connectedPeerName over a secure connection",
                                )
                            },
                            style = MaterialTheme.typography.bodyMedium.copy(fontSize = 12.5.sp),
                            color = SenkronColors.MutedSteel,
                        )
                    }
                }
            }

            if (phoneScreenSharingActive) {
                val fallbackFps = if (isBtLive) minOf(streamPreset.fps, 8) else streamPreset.fps
                val fps = phoneScreenTelemetry?.fps?.takeIf { it > 0 } ?: fallbackFps
                val w = phoneScreenTelemetry?.width ?: 0
                val h = phoneScreenTelemetry?.height ?: 0
                val resText = if (w > 0 && h > 0) " · ${w}x${h}" else ""
                val rttText = if (rttMs != null) " · $rttMs ms" else ""
                val codecTag = if (phoneScreenTelemetry?.codec == "jpeg") "JPEG" else "H.264 HW"
                val kbpsText = phoneScreenTelemetry?.bitrateKbps?.let { " · $it kbps" } ?: ""
                Surface(
                    color = SenkronColors.SyncEmeraldWash,
                    shape = RoundedCornerShape(10.dp),
                    border = BorderStroke(1.dp, SenkronColors.SyncEmeraldBorder),
                    modifier = Modifier.fillMaxWidth(),
                ) {
                    Row(
                        modifier = Modifier.padding(horizontal = 12.dp, vertical = 10.dp),
                        verticalAlignment = Alignment.CenterVertically,
                        horizontalArrangement = Arrangement.spacedBy(8.dp),
                    ) {
                        Box(
                            modifier = Modifier
                                .size(8.dp)
                                .clip(CircleShape)
                                .background(SenkronColors.SyncEmerald),
                        )
                        Text(
                            text = "$codecTag · $fps FPS$kbpsText$rttText$resText",
                            fontFamily = JetBrainsMonoFamily,
                            fontSize = 12.sp,
                            fontWeight = FontWeight.Medium,
                            color = SenkronColors.SyncEmerald,
                        )
                    }
                }
            } else {
                WifiBadgePill(
                    wifiLinkInfo = wifiLinkInfo,
                    connectionPath = connectionPath,
                    rttMs = rttMs,
                    isTrustedLive = isTrustedLive,
                )
            }

            if (phoneScreenSharingActive) {
                Button(
                    onClick = onStopShare,
                    colors = ButtonDefaults.buttonColors(
                        containerColor = SenkronColors.CrimsonDelete,
                        contentColor = SenkronColors.OnAccentWhite,
                    ),
                    shape = RoundedCornerShape(12.dp),
                    modifier = Modifier
                        .fillMaxWidth()
                        .height(52.dp),
                ) {
                    Icon(
                        imageVector = Icons.Outlined.StopCircle,
                        contentDescription = null,
                        modifier = Modifier.size(18.dp),
                    )
                    Spacer(modifier = Modifier.width(8.dp))
                    Text(
                        text = s("Yayını Durdur", "Stop Stream"),
                        style = MaterialTheme.typography.labelLarge.copy(fontSize = 15.sp),
                    )
                }
            } else {
                Button(
                    onClick = if (isTrustedLive) onStartShare else onOpenPeerDialog,
                    colors = ButtonDefaults.buttonColors(
                        containerColor = if (isBtLive) SenkronColors.SlateInk else SenkronColors.BurntTerracotta,
                        contentColor = if (isBtLive) SenkronColors.OnInvertedInk else SenkronColors.OnAccentWhite,
                    ),
                    shape = RoundedCornerShape(12.dp),
                    modifier = Modifier
                        .fillMaxWidth()
                        .height(52.dp),
                ) {
                    Icon(
                        imageVector = Icons.Outlined.Cast,
                        contentDescription = null,
                        modifier = Modifier.size(18.dp),
                    )
                    Spacer(modifier = Modifier.width(8.dp))
                    Text(
                        text = when {
                            isBtLive -> s("Düşük Hızlı Önizleme Başlat", "Start Low-Rate Preview")
                            isTrustedLive -> s("Telefon Ekranını Yansıt", "Mirror Phone Screen")
                            else -> s("Bilgisayara Bağlan", "Connect to PC")
                        },
                        style = MaterialTheme.typography.labelLarge.copy(fontSize = 15.sp),
                    )
                }
            }
        }
    }

    StreamPresetAndDimCard(
        streamPreset = streamPreset,
        onSelectStreamPreset = onSelectStreamPreset,
        dimActionLabel = if (phoneDimmed) {
            s("Ekran Parlaklığını Aç", "Restore Screen Brightness")
        } else {
            s("Telefonumu Karart (%5)", "Dim Phone (5%)")
        },
        dimActive = phoneDimmed,
        dimEnabled = true,
        onToggleDim = onTogglePhoneDim,
        isBluetooth = connectionPath == ConnectionPath.BLUETOOTH,
    )

    // Remote touch/navigation accessibility guidance card
    Surface(
        color = SenkronColors.PurePaperSurface,
        shape = RoundedCornerShape(16.dp),
        border = BorderStroke(1.dp, SenkronColors.WhisperBorder),
        modifier = Modifier.fillMaxWidth(),
    ) {
        Column(
            modifier = Modifier.padding(14.dp),
            verticalArrangement = Arrangement.spacedBy(8.dp),
        ) {
            Row(
                modifier = Modifier.fillMaxWidth(),
                horizontalArrangement = Arrangement.SpaceBetween,
                verticalAlignment = Alignment.CenterVertically,
            ) {
                Text(
                    text = s("Bilgisayardan Uzaktan Kontrol", "Remote Control from PC"),
                    style = MaterialTheme.typography.labelLarge,
                    color = SenkronColors.CharcoalInk,
                )
                Surface(
                    color = if (isAccessibilityEnabled) SenkronColors.SyncEmeraldWash else SenkronColors.SearchingAmberWash,
                    shape = RoundedCornerShape(9999.dp),
                ) {
                    Text(
                        text = if (isAccessibilityEnabled) {
                            s("Aktif", "Active")
                        } else {
                            s("İzin Gerekli", "Permission Required")
                        },
                        style = MaterialTheme.typography.labelSmall.copy(fontSize = 10.5.sp),
                        color = if (isAccessibilityEnabled) SenkronColors.SyncEmerald else SenkronColors.SearchingAmber,
                        modifier = Modifier.padding(horizontal = 9.dp, vertical = 4.dp),
                    )
                }
            }
            Text(
                text = if (isAccessibilityEnabled) {
                    s(
                        "Bilgisayarınız telefon ekranına tıklayabilir, basılı tutabilir, kaydırabilir, ses/kilit ve metin gönderebilir.",
                        "Your PC can tap, long-press, scroll, control volume/lock, and send text to your phone.",
                    )
                } else {
                    s(
                        "Bilgisayarın telefonunuzu uzaktan yönetebilmesi için Senkron Erişilebilirlik hizmetini açın.",
                        "Enable the Senkron Accessibility service so your PC can remotely control your phone.",
                    )
                },
                style = MaterialTheme.typography.bodyMedium.copy(fontSize = 12.5.sp, lineHeight = 18.sp),
                color = SenkronColors.MutedSteel,
            )
            if (!isAccessibilityEnabled) {
                OutlinedButton(
                    onClick = onOpenAccessibilitySettings,
                    shape = RoundedCornerShape(10.dp),
                    border = BorderStroke(1.dp, SenkronColors.FocusedStoneBorder),
                    modifier = Modifier.heightIn(min = 44.dp),
                ) {
                    Text(
                        text = s("Erişilebilirlik Ayarlarını Aç", "Open Accessibility Settings"),
                        style = MaterialTheme.typography.labelLarge.copy(fontSize = 12.5.sp),
                        color = SenkronColors.CharcoalInk,
                    )
                }
            }

            val context = LocalContext.current
            val canWriteBrightness = remember(phoneDimmed, isAccessibilityEnabled) {
                Settings.System.canWrite(context)
            }
            if (!canWriteBrightness) {
                OutlinedButton(
                    onClick = {
                        runCatching {
                            val intent = Intent(
                                Settings.ACTION_MANAGE_WRITE_SETTINGS,
                                Uri.parse("package:${context.packageName}"),
                            )
                            context.startActivity(intent)
                        }
                    },
                    shape = RoundedCornerShape(10.dp),
                    border = BorderStroke(1.dp, SenkronColors.FocusedStoneBorder),
                    modifier = Modifier.heightIn(min = 44.dp),
                ) {
                    Text(
                        text = s("Sistem Parlaklığı İzni", "System Brightness Permission"),
                        style = MaterialTheme.typography.labelLarge.copy(fontSize = 12.5.sp),
                        color = SenkronColors.CharcoalInk,
                    )
                }
            }
        }
    }
}

@Composable
fun SecondDisplayReceiverOverlay(
    isTrustedLive: Boolean,
    connectionPath: ConnectionPath = ConnectionPath.LAN,
    viewingPcScreen: Boolean,
    remoteScreenFrame: RemoteScreenFrame?,
    remoteScreenStatus: RemoteScreenStatus?,
    activePcCodec: String,
    h264RxTelemetry: RemoteScreenStatus?,
    streamPreset: ScreenStreamPreset,
    forceLandscape: Boolean,
    keepScreenOn: Boolean,
    pcDimmed: Boolean = false,
    audioEnabled: Boolean = false,
    onToggleAudio: () -> Unit = {},
    onAttachH264Surface: (Surface) -> Unit,
    onDetachH264Surface: (Surface?) -> Unit,
    onRequestKeyframe: () -> Unit,
    onSelectStreamPreset: (ScreenStreamPreset) -> Unit,
    onTogglePcDim: () -> Unit,
    onSendPcRemoteInput: (
        action: String,
        x: Float?,
        y: Float?,
        x2: Float?,
        y2: Float?,
        durationMs: Long?,
        deltaY: Float?,
        text: String?,
    ) -> Unit,
    onExitSecondDisplay: () -> Unit,
) {
    val view = LocalView.current
    var touchMode by remember { mutableStateOf(PcTouchMode.LEFT_CLICK) }
    var keyboardDraft by remember { mutableStateOf("") }
    var drawerOpen by remember { mutableStateOf(false) }
    var zoomScale by remember { mutableFloatStateOf(1f) }
    var panOffset by remember { mutableStateOf(Offset.Zero) }

    BackHandler(enabled = true) {
        if (drawerOpen) {
            drawerOpen = false
        } else {
            onExitSecondDisplay()
        }
    }

    DisposableEffect(forceLandscape, keepScreenOn) {
        val activity = view.context.findActivity()
        val window = activity?.window
        val controller = window?.let { WindowInsetsControllerCompat(it, view) }
        if (forceLandscape && activity != null) {
            activity.requestedOrientation = ActivityInfo.SCREEN_ORIENTATION_SENSOR_LANDSCAPE
        }
        if (keepScreenOn && window != null) {
            window.addFlags(WindowManager.LayoutParams.FLAG_KEEP_SCREEN_ON)
        }
        if (controller != null) {
            controller.systemBarsBehavior =
                WindowInsetsControllerCompat.BEHAVIOR_SHOW_TRANSIENT_BARS_BY_SWIPE
            controller.hide(WindowInsetsCompat.Type.systemBars())
        }
        onDispose {
            controller?.show(WindowInsetsCompat.Type.systemBars())
            if (keepScreenOn && window != null) {
                window.clearFlags(WindowManager.LayoutParams.FLAG_KEEP_SCREEN_ON)
            }
            if (forceLandscape && activity != null) {
                activity.requestedOrientation = ActivityInfo.SCREEN_ORIENTATION_UNSPECIFIED
            }
        }
    }

    FullscreenPcViewer(
        isTrustedLive = isTrustedLive,
        connectionPath = connectionPath,
        viewingPcScreen = viewingPcScreen,
        remoteScreenFrame = remoteScreenFrame,
        remoteScreenStatus = remoteScreenStatus,
        activePcCodec = activePcCodec,
        h264RxTelemetry = h264RxTelemetry,
        onAttachH264Surface = onAttachH264Surface,
        onDetachH264Surface = onDetachH264Surface,
        onRequestKeyframe = onRequestKeyframe,
        touchMode = touchMode,
        onSelectTouchMode = { touchMode = it },
        streamPreset = streamPreset,
        onSelectStreamPreset = onSelectStreamPreset,
        pcDimmed = pcDimmed,
        audioEnabled = audioEnabled,
        onToggleAudio = onToggleAudio,
        zoomScale = zoomScale,
        panOffset = panOffset,
        onZoomPanChange = { nextZoom, nextPan ->
            zoomScale = nextZoom
            panOffset = nextPan
        },
        onResetZoom = {
            zoomScale = 1f
            panOffset = Offset.Zero
        },
        drawerOpen = drawerOpen,
        onToggleDrawer = { drawerOpen = !drawerOpen },
        onExitFullscreen = onExitSecondDisplay,
        keyboardDraft = keyboardDraft,
        onKeyboardDraftChange = { keyboardDraft = it },
        onSendText = {
            val payload = keyboardDraft
            if (payload.isNotEmpty()) {
                onSendPcRemoteInput("key_text", null, null, null, null, null, null, payload)
                keyboardDraft = ""
            }
        },
        onSendEnter = {
            onSendPcRemoteInput("key_text", null, null, null, null, null, null, "\n")
        },
        onSendBackspace = {
            onSendPcRemoteInput("key_text", null, null, null, null, null, null, "\b")
        },
        onTogglePcDim = onTogglePcDim,
        onSendPcPointerInput = { action, x, y, deltaY ->
            onSendPcRemoteInput(action, x, y, null, null, null, deltaY, null)
        },
    )
}

@Composable
private fun WifiBadgePill(
    wifiLinkInfo: WifiLinkInfo,
    rttMs: Long?,
    isTrustedLive: Boolean = true,
    connectionPath: ConnectionPath = ConnectionPath.SEARCHING,
) {
    val bgColor: Color
    val fgColor: Color
    val dotColor: Color
    val borderColor: Color
    val labelText: String

    when {
        isTrustedLive && connectionPath == ConnectionPath.USB -> {
            bgColor = SenkronColors.RecessedStone
            fgColor = SenkronColors.CharcoalInk
            dotColor = SenkronColors.SyncEmerald
            borderColor = SenkronColors.FocusedStoneBorder
            val base = s("USB Kablolu", "USB Wired")
            labelText = if (rttMs != null) "$base · $rttMs ms" else base
        }
        isTrustedLive && connectionPath == ConnectionPath.BLUETOOTH -> {
            bgColor = SenkronColors.SlateWash
            fgColor = SenkronColors.SlateInk
            dotColor = SenkronColors.SlateInk
            borderColor = SenkronColors.SlateBorder
            labelText = if (rttMs != null) "Bluetooth · $rttMs ms" else "Bluetooth"
        }
        isTrustedLive && connectionPath == ConnectionPath.P2P -> {
            bgColor = SenkronColors.TerracottaWash
            fgColor = SenkronColors.BurntTerracotta
            dotColor = SenkronColors.BurntTerracotta
            borderColor = SenkronColors.BurntTerracotta.copy(alpha = 0.30f)
            val base = s("Uzaktan P2P", "Remote P2P")
            labelText = if (rttMs != null) "$base · $rttMs ms" else base
        }
        else -> {
            val active = isTrustedLive && (wifiLinkInfo.band != "unknown" || wifiLinkInfo.standard == "ethernet")
            bgColor = if (active) SenkronColors.SyncEmeraldWash else SenkronColors.SearchingAmberWash
            fgColor = if (active) SenkronColors.SyncEmerald else SenkronColors.SearchingAmber
            dotColor = fgColor
            borderColor = if (active) SenkronColors.SyncEmeraldBorder else SenkronColors.SearchingAmberBorder
            labelText = wifiLinkInfo.formatBadge(rttMs)
        }
    }

    Surface(
        color = bgColor,
        shape = RoundedCornerShape(9999.dp),
        border = BorderStroke(1.dp, borderColor),
    ) {
        Row(
            modifier = Modifier.padding(horizontal = 9.dp, vertical = 5.dp),
            verticalAlignment = Alignment.CenterVertically,
            horizontalArrangement = Arrangement.spacedBy(5.dp),
        ) {
            Box(
                modifier = Modifier
                    .size(6.dp)
                    .clip(CircleShape)
                    .background(dotColor),
            )
            Text(
                text = labelText,
                fontFamily = JetBrainsMonoFamily,
                fontSize = 11.sp,
                fontWeight = FontWeight.Medium,
                color = fgColor,
                maxLines = 1,
            )
        }
    }
}

@Composable
private fun StreamPresetAndDimCard(
    streamPreset: ScreenStreamPreset,
    onSelectStreamPreset: (ScreenStreamPreset) -> Unit,
    dimActionLabel: String,
    dimActive: Boolean,
    dimEnabled: Boolean,
    onToggleDim: () -> Unit,
    isBluetooth: Boolean = false,
) {
    Surface(
        color = SenkronColors.PurePaperSurface,
        shape = RoundedCornerShape(16.dp),
        border = BorderStroke(1.dp, SenkronColors.WhisperBorder),
        modifier = Modifier.fillMaxWidth(),
    ) {
        Column(
            modifier = Modifier.padding(14.dp),
            verticalArrangement = Arrangement.spacedBy(10.dp),
        ) {
            Row(
                verticalAlignment = Alignment.CenterVertically,
                horizontalArrangement = Arrangement.spacedBy(6.dp),
            ) {
                Icon(
                    imageVector = Icons.Outlined.HighQuality,
                    contentDescription = null,
                    tint = SenkronColors.MutedSteel,
                    modifier = Modifier.size(16.dp),
                )
                Text(
                    text = s("Çözünürlük ve Ekran Işığı", "Resolution & Screen Brightness"),
                    style = MaterialTheme.typography.labelLarge,
                    color = SenkronColors.CharcoalInk,
                )
            }

            if (isBluetooth) {
                Surface(
                    color = SenkronColors.SlateWash,
                    shape = RoundedCornerShape(10.dp),
                    border = BorderStroke(1.dp, SenkronColors.SlateBorder),
                    modifier = Modifier
                        .fillMaxWidth()
                        .heightIn(min = 44.dp),
                ) {
                    Row(
                        verticalAlignment = Alignment.CenterVertically,
                        horizontalArrangement = Arrangement.spacedBy(8.dp),
                        modifier = Modifier.padding(horizontal = 12.dp, vertical = 10.dp),
                    ) {
                        Box(
                            modifier = Modifier
                                .size(7.dp)
                                .clip(CircleShape)
                                .background(SenkronColors.SlateInk),
                        )
                        Text(
                            text = "640p · 5–8 FPS · Bluetooth",
                            fontFamily = JetBrainsMonoFamily,
                            fontSize = 12.sp,
                            fontWeight = FontWeight.Medium,
                            color = SenkronColors.SlateInk,
                            maxLines = 1,
                            overflow = TextOverflow.Ellipsis,
                        )
                    }
                }
            } else {
                Row(
                    modifier = Modifier
                        .fillMaxWidth()
                        .horizontalScroll(rememberScrollState()),
                    horizontalArrangement = Arrangement.spacedBy(8.dp),
                ) {
                    ScreenStreamPreset.entries.forEach { preset ->
                        val selected = streamPreset == preset
                        val activeColor = if (preset == ScreenStreamPreset.AUTO) {
                            SenkronColors.BurntTerracotta
                        } else {
                            SenkronColors.CharcoalInk
                        }
                        Surface(
                            onClick = { onSelectStreamPreset(preset) },
                            color = if (selected) activeColor else SenkronColors.RecessedStone,
                            shape = RoundedCornerShape(10.dp),
                            border = BorderStroke(
                                1.dp,
                                if (selected) activeColor else SenkronColors.WhisperBorder,
                            ),
                            modifier = Modifier.heightIn(min = 44.dp),
                        ) {
                            Box(
                                contentAlignment = Alignment.Center,
                                modifier = Modifier.padding(horizontal = 12.dp, vertical = 10.dp),
                            ) {
                                val activeTextColor = if (preset == ScreenStreamPreset.AUTO) {
                                    SenkronColors.OnAccentWhite
                                } else {
                                    SenkronColors.OnInvertedInk
                                }
                                Text(
                                    text = preset.localizedShortLabel(),
                                    style = MaterialTheme.typography.labelLarge.copy(fontSize = 12.5.sp),
                                    color = if (selected) activeTextColor else SenkronColors.GraphiteBody,
                                    maxLines = 1,
                                )
                            }
                        }
                    }
                }
            }

            val dimBg = when {
                !dimEnabled -> SenkronColors.RecessedStone.copy(alpha = 0.55f)
                dimActive -> SenkronColors.CharcoalInk
                else -> SenkronColors.RecessedStone
            }
            val dimBorder = when {
                !dimEnabled -> SenkronColors.WhisperBorder.copy(alpha = 0.6f)
                dimActive -> SenkronColors.CharcoalInk
                else -> SenkronColors.WhisperBorder
            }
            val dimFg = when {
                !dimEnabled -> SenkronColors.MutedSteel.copy(alpha = 0.55f)
                dimActive -> SenkronColors.OnInvertedInk
                else -> SenkronColors.CharcoalInk
            }
            Surface(
                onClick = onToggleDim,
                enabled = dimEnabled,
                color = dimBg,
                shape = RoundedCornerShape(10.dp),
                border = BorderStroke(1.dp, dimBorder),
                modifier = Modifier
                    .fillMaxWidth()
                    .heightIn(min = 44.dp),
            ) {
                Row(
                    verticalAlignment = Alignment.CenterVertically,
                    horizontalArrangement = Arrangement.Center,
                    modifier = Modifier.padding(horizontal = 12.dp, vertical = 10.dp),
                ) {
                    Icon(
                        imageVector = Icons.Outlined.BrightnessLow,
                        contentDescription = dimActionLabel,
                        tint = dimFg,
                        modifier = Modifier.size(17.dp),
                    )
                    Spacer(modifier = Modifier.width(6.dp))
                    Text(
                        text = dimActionLabel,
                        style = MaterialTheme.typography.labelLarge.copy(fontSize = 12.5.sp),
                        color = dimFg,
                    )
                }
            }
        }
    }
}

@Composable
private fun PendingProjectionRequestCard(
    peerName: String,
    onApprove: () -> Unit,
    onReject: () -> Unit,
) {
    Surface(
        color = SenkronColors.TerracottaWash,
        shape = RoundedCornerShape(16.dp),
        border = BorderStroke(1.5.dp, SenkronColors.BurntTerracotta),
        modifier = Modifier.fillMaxWidth(),
    ) {
        Column(
            modifier = Modifier.padding(14.dp),
            verticalArrangement = Arrangement.spacedBy(10.dp),
        ) {
            Text(
                text = s("Ekran Paylaşımı İsteği", "Screen Share Request"),
                style = MaterialTheme.typography.titleMedium.copy(fontWeight = FontWeight.Bold),
                color = SenkronColors.CharcoalInk,
            )
            Text(
                text = s(
                    "$peerName telefon ekranınızı canlı izlemek istiyor. Devam etmek için ekran yakalama izni verin.",
                    "$peerName wants to view your phone screen live. Grant screen capture permission to continue.",
                ),
                style = MaterialTheme.typography.bodyMedium.copy(fontSize = 13.sp),
                color = SenkronColors.GraphiteBody,
            )
            Row(
                modifier = Modifier.fillMaxWidth(),
                horizontalArrangement = Arrangement.spacedBy(8.dp),
            ) {
                Button(
                    onClick = onApprove,
                    colors = ButtonDefaults.buttonColors(
                        containerColor = SenkronColors.BurntTerracotta,
                        contentColor = SenkronColors.OnAccentWhite,
                    ),
                    shape = RoundedCornerShape(10.dp),
                    modifier = Modifier
                        .weight(1f)
                        .heightIn(min = 44.dp),
                ) {
                    Text(
                        text = s("İzin Ver ve Başlat", "Allow & Start"),
                        style = MaterialTheme.typography.labelLarge,
                    )
                }
                OutlinedButton(
                    onClick = onReject,
                    shape = RoundedCornerShape(10.dp),
                    border = BorderStroke(1.dp, SenkronColors.FocusedStoneBorder),
                    modifier = Modifier.heightIn(min = 44.dp),
                ) {
                    Text(
                        text = s("Reddet", "Reject"),
                        style = MaterialTheme.typography.labelLarge,
                        color = SenkronColors.CharcoalInk,
                    )
                }
            }
        }
    }
}

@Composable
private fun PcScreenInteractiveCanvas(
    isTrustedLive: Boolean,
    viewingPcScreen: Boolean,
    remoteScreenFrame: RemoteScreenFrame?,
    remoteScreenStatus: RemoteScreenStatus?,
    activePcCodec: String,
    h264RxTelemetry: RemoteScreenStatus?,
    onAttachH264Surface: (Surface) -> Unit,
    onDetachH264Surface: (Surface?) -> Unit,
    onRequestKeyframe: () -> Unit,
    touchMode: PcTouchMode,
    zoomScale: Float,
    panOffset: Offset,
    onZoomPanChange: (Float, Offset) -> Unit,
    onSendPcPointerInput: (action: String, x: Float, y: Float, deltaY: Float?) -> Unit,
    modifier: Modifier = Modifier,
) {
    val haptic = LocalHapticFeedback.current
    val latestZoom by rememberUpdatedState(zoomScale)
    val latestPan by rememberUpdatedState(panOffset)
    val latestAttach by rememberUpdatedState(onAttachH264Surface)
    val latestDetach by rememberUpdatedState(onDetachH264Surface)
    val latestKeyframe by rememberUpdatedState(onRequestKeyframe)
    var boxSize by remember { mutableStateOf(IntSize.Zero) }
    var currentSurface by remember { mutableStateOf<Surface?>(null) }

    val frame = remoteScreenFrame
    val imageBitmap = remember(frame?.timestampMs, frame?.bitmap) {
        frame?.bitmap?.asImageBitmap()
    }
    val useH264Surface = activePcCodec == "h264" && (viewingPcScreen || h264RxTelemetry != null)
    val frameW = (if (useH264Surface) h264RxTelemetry?.width else frame?.width)
        ?.takeIf { it > 0 }
        ?: remoteScreenStatus?.width?.takeIf { it > 0 }
        ?: frame?.width?.takeIf { it > 0 }
        ?: 1600
    val frameH = (if (useH264Surface) h264RxTelemetry?.height else frame?.height)
        ?.takeIf { it > 0 }
        ?: remoteScreenStatus?.height?.takeIf { it > 0 }
        ?: frame?.height?.takeIf { it > 0 }
        ?: 900
    val hasActiveVideo = useH264Surface || frame != null
    val frameAspect = (frameW.toFloat() / frameH.toFloat()).coerceIn(0.45f, 2.4f)

    DisposableEffect(useH264Surface) {
        onDispose {
            val detached = currentSurface
            currentSurface = null
            if (detached != null) {
                latestDetach(detached)
                runCatching { detached.release() }
            }
        }
    }

    val mapPoint: (Offset, Int, Int) -> Pair<Float, Float> = { offset, fw, fh ->
        ScreenCoordinateMapper.inverseMapNormalizedPoint(
            touchX = offset.x,
            touchY = offset.y,
            boxWidth = boxSize.width.toFloat(),
            boxHeight = boxSize.height.toFloat(),
            frameWidth = fw,
            frameHeight = fh,
            zoomScale = latestZoom,
            panX = latestPan.x,
            panY = latestPan.y,
        )
    }

    val latestTouchMode by rememberUpdatedState(touchMode)
    val latestFrameW by rememberUpdatedState(frameW)
    val latestFrameH by rememberUpdatedState(frameH)
    val latestSendPointer by rememberUpdatedState(onSendPcPointerInput)
    val latestZoomPanChange by rememberUpdatedState(onZoomPanChange)

    val gestureModifier = if ((hasActiveVideo || viewingPcScreen) && isTrustedLive) {
        // Unified single pointerInput handler: prevents detectTapGestures and detectDragGestures
        // from consuming each other's down events and stops parent verticalScroll from stealing touches.
        Modifier.pointerInput(boxSize) {
            val touchSlop = viewConfiguration.touchSlop
            awaitEachGesture {
                val firstDown = awaitFirstDown(requireUnconsumed = false)
                firstDown.consume()
                val downPos = firstDown.position
                val downTimeMs = android.os.SystemClock.elapsedRealtime()
                var lastPos = downPos
                var inMultiTouch = false
                var movedBeyondSlop = false
                var dragStarted = false
                var longPressFired = false
                var lastMoveSentMs = 0L
                var scrollAccumY = 0f
                var currentZoom = latestZoom
                var currentPan = latestPan

                while (true) {
                    val event = awaitPointerEvent()
                    val pressedChanges = event.changes.filter { it.pressed }
                    if (pressedChanges.isEmpty()) {
                        // All fingers lifted
                        if (dragStarted) {
                            val (nx, ny) = mapPoint(lastPos, latestFrameW, latestFrameH)
                            latestSendPointer("mouse_up", nx, ny, null)
                        } else if (!inMultiTouch && !movedBeyondSlop && !longPressFired) {
                            val (nx, ny) = mapPoint(downPos, latestFrameW, latestFrameH)
                            val action = when (latestTouchMode) {
                                PcTouchMode.LEFT_CLICK -> "tap"
                                PcTouchMode.RIGHT_CLICK -> "right_click"
                                PcTouchMode.DOUBLE_CLICK -> "double_click"
                                PcTouchMode.DRAG, PcTouchMode.SCROLL -> "tap"
                            }
                            latestSendPointer(action, nx, ny, null)
                        }
                        break
                    }

                    if (pressedChanges.size >= 2) {
                        if (dragStarted) {
                            dragStarted = false
                            val (nx, ny) = mapPoint(lastPos, latestFrameW, latestFrameH)
                            latestSendPointer("mouse_up", nx, ny, null)
                        }
                        inMultiTouch = true
                        val zoomChange = event.calculateZoom()
                        val panChange = event.calculatePan()
                        val centroid = event.calculateCentroid(useCurrent = true)
                        if (zoomChange != 1f || panChange != Offset.Zero) {
                            val oldZoom = currentZoom
                            val newZoom = (oldZoom * zoomChange).coerceIn(1f, 4f)
                            val nextPan = if (newZoom <= 1.005f) {
                                Offset.Zero
                            } else {
                                val center = Offset(boxSize.width / 2f, boxSize.height / 2f)
                                val ratio = newZoom / oldZoom
                                val raw = currentPan * ratio + (centroid - center) * (1f - ratio) + panChange
                                val clamped = ScreenCoordinateMapper.clampPan(
                                    panX = raw.x,
                                    panY = raw.y,
                                    boxWidth = boxSize.width.toFloat(),
                                    boxHeight = boxSize.height.toFloat(),
                                    zoomScale = newZoom,
                                )
                                Offset(clamped.first, clamped.second)
                            }
                            currentZoom = if (newZoom <= 1.005f) 1f else newZoom
                            currentPan = nextPan
                            latestZoomPanChange(currentZoom, currentPan)
                        }
                        event.changes.forEach { it.consume() }
                    } else if (inMultiTouch) {
                        event.changes.forEach { it.consume() }
                    } else {
                        val change = pressedChanges.first()
                        val pos = change.position
                        val delta = pos - lastPos
                        lastPos = pos
                        val totalDist = (pos - downPos).getDistance()
                        val now = android.os.SystemClock.elapsedRealtime()

                        if (!movedBeyondSlop && totalDist > touchSlop) {
                            movedBeyondSlop = true
                            if (!longPressFired && latestTouchMode == PcTouchMode.DRAG) {
                                dragStarted = true
                                val (nx, ny) = mapPoint(downPos, latestFrameW, latestFrameH)
                                latestSendPointer("mouse_down", nx, ny, null)
                            }
                        }

                        if (!movedBeyondSlop && !longPressFired && (now - downTimeMs) >= 480L) {
                            longPressFired = true
                            haptic.performHapticFeedback(HapticFeedbackType.LongPress)
                            val (nx, ny) = mapPoint(downPos, latestFrameW, latestFrameH)
                            latestSendPointer("right_click", nx, ny, null)
                        }

                        if (movedBeyondSlop && !longPressFired) {
                            change.consume()
                            when (latestTouchMode) {
                                PcTouchMode.DRAG -> {
                                    if (now - lastMoveSentMs >= 24L) {
                                        lastMoveSentMs = now
                                        val (nx, ny) = mapPoint(pos, latestFrameW, latestFrameH)
                                        latestSendPointer("mouse_move", nx, ny, null)
                                    }
                                }
                                PcTouchMode.SCROLL -> {
                                    scrollAccumY += delta.y
                                    if (abs(scrollAccumY) >= 16f) {
                                        val (nx, ny) = mapPoint(pos, latestFrameW, latestFrameH)
                                        val scrollDelta = (scrollAccumY / 16f).coerceIn(-8f, 8f)
                                        scrollAccumY = 0f
                                        latestSendPointer("scroll", nx, ny, scrollDelta)
                                    }
                                }
                                else -> {
                                    if (now - lastMoveSentMs >= 24L) {
                                        lastMoveSentMs = now
                                        val (nx, ny) = mapPoint(pos, latestFrameW, latestFrameH)
                                        latestSendPointer("mouse_move", nx, ny, null)
                                    }
                                }
                            }
                        }
                    }
                }
            }
        }
    } else {
        Modifier
    }

    Box(
        modifier = modifier
            .clipToBounds()
            .onSizeChanged { boxSize = it }
            .then(gestureModifier),
        contentAlignment = Alignment.Center,
    ) {
        if (useH264Surface) {
            val containerAspect = if (boxSize.width > 0 && boxSize.height > 0) {
                boxSize.width.toFloat() / boxSize.height.toFloat()
            } else {
                frameAspect
            }
            val matchHeight = containerAspect > frameAspect
            val fitModifier = if (matchHeight) {
                Modifier
                    .fillMaxHeight()
                    .aspectRatio(frameAspect, matchHeightConstraintsFirst = true)
            } else {
                Modifier
                    .fillMaxWidth()
                    .aspectRatio(frameAspect, matchHeightConstraintsFirst = false)
            }
            AndroidView(
                factory = { ctx ->
                    TextureView(ctx).apply {
                        layoutParams = ViewGroup.LayoutParams(
                            ViewGroup.LayoutParams.MATCH_PARENT,
                            ViewGroup.LayoutParams.MATCH_PARENT,
                        )
                        isOpaque = true
                        surfaceTextureListener = object : TextureView.SurfaceTextureListener {
                            override fun onSurfaceTextureAvailable(
                                surfaceTexture: SurfaceTexture,
                                width: Int,
                                height: Int,
                            ) {
                                currentSurface?.let { previous ->
                                    latestDetach(previous)
                                    runCatching { previous.release() }
                                }
                                val surface = Surface(surfaceTexture)
                                currentSurface = surface
                                latestAttach(surface)
                                latestKeyframe()
                            }

                            override fun onSurfaceTextureSizeChanged(
                                surfaceTexture: SurfaceTexture,
                                width: Int,
                                height: Int,
                            ) {
                                latestKeyframe()
                            }

                            override fun onSurfaceTextureDestroyed(surfaceTexture: SurfaceTexture): Boolean {
                                val detached = currentSurface
                                currentSurface = null
                                if (detached != null) {
                                    latestDetach(detached)
                                    runCatching { detached.release() }
                                }
                                return true
                            }

                            override fun onSurfaceTextureUpdated(surfaceTexture: SurfaceTexture) = Unit
                        }
                    }
                },
                modifier = fitModifier
                    .graphicsLayer {
                        scaleX = zoomScale
                        scaleY = zoomScale
                        translationX = panOffset.x
                        translationY = panOffset.y
                    },
                onRelease = { tv ->
                    tv.surfaceTextureListener = null
                    val detached = currentSurface
                    currentSurface = null
                    if (detached != null) {
                        latestDetach(detached)
                        runCatching { detached.release() }
                    }
                },
            )
        } else if (imageBitmap != null) {
            Image(
                bitmap = imageBitmap,
                contentDescription = s("Canlı PC Ekranı", "Live PC Screen"),
                contentScale = ContentScale.Fit,
                modifier = Modifier
                    .fillMaxSize()
                    .graphicsLayer {
                        scaleX = zoomScale
                        scaleY = zoomScale
                        translationX = panOffset.x
                        translationY = panOffset.y
                    },
            )
        } else {
            Column(
                horizontalAlignment = Alignment.CenterHorizontally,
                verticalArrangement = Arrangement.spacedBy(8.dp),
                modifier = Modifier.padding(20.dp),
            ) {
                Icon(
                    imageVector = Icons.Outlined.ScreenshotMonitor,
                    contentDescription = null,
                    tint = Color(0xFFA1A1AA),
                    modifier = Modifier.size(34.dp),
                )
                Text(
                    text = if (viewingPcScreen) {
                        remoteScreenStatus?.message ?: s(
                            "Bilgisayardan ilk kare bekleniyor...",
                            "Waiting for first frame from PC...",
                        )
                    } else if (isTrustedLive) {
                        s(
                            "Bilgisayar ekranını canlı izlemek ve dokunarak yönetmek için başlatın.",
                            "Start to view and touch-control your PC screen live.",
                        )
                    } else {
                        s(
                            "Canlı ekran akışı için güvenli bağlantı gereklidir.",
                            "A secure connection is required for live screen streaming.",
                        )
                    },
                    style = MaterialTheme.typography.bodyMedium.copy(fontSize = 13.sp),
                    color = Color(0xFFD4D4D8),
                )
            }
        }
    }
}

private tailrec fun Context.findActivity(): Activity? = when (this) {
    is Activity -> this
    is ContextWrapper -> baseContext.findActivity()
    else -> null
}

private fun isRemoteControlAccessibilityEnabled(context: Context): Boolean {
    if (SenkronClipboardAccessibilityService.activeInstance() != null) return true
    val am = context.getSystemService(Context.ACCESSIBILITY_SERVICE) as? AccessibilityManager ?: return false
    val enabled = am.getEnabledAccessibilityServiceList(android.accessibilityservice.AccessibilityServiceInfo.FEEDBACK_ALL_MASK)
    return enabled.any { it.resolveInfo?.serviceInfo?.packageName == context.packageName }
}
