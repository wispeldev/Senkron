package com.senkron.app.ui

import android.Manifest
import android.app.Activity
import android.content.Context
import android.content.ContextWrapper
import android.content.Intent
import android.content.pm.PackageManager
import android.net.Uri
import android.os.Build
import android.os.PowerManager
import android.provider.Settings
import android.view.accessibility.AccessibilityManager
import androidx.activity.compose.rememberLauncherForActivityResult
import androidx.activity.result.contract.ActivityResultContracts
import androidx.compose.foundation.BorderStroke
import androidx.compose.foundation.Canvas
import androidx.compose.foundation.background
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.PaddingValues
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.navigationBarsPadding
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.statusBarsPadding
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.foundation.verticalScroll
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.outlined.ContentPaste
import androidx.compose.material.icons.outlined.Description
import androidx.compose.material.icons.outlined.FolderOpen
import androidx.compose.material.icons.outlined.ScreenshotMonitor
import androidx.compose.material.icons.rounded.Close
import androidx.compose.material.icons.rounded.Computer
import androidx.compose.material.icons.rounded.DarkMode
import androidx.compose.material.icons.rounded.Lan
import androidx.compose.material.icons.rounded.LightMode
import androidx.compose.material3.Button
import androidx.compose.material3.ButtonDefaults
import androidx.compose.material3.HorizontalDivider
import androidx.compose.material3.Icon
import androidx.compose.material3.IconButton
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Surface
import androidx.compose.material3.Text
import androidx.compose.material3.TextButton
import androidx.compose.runtime.Composable
import androidx.compose.runtime.DisposableEffect
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableIntStateOf
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.saveable.rememberSaveable
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.geometry.CornerRadius
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.geometry.Size
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.Path
import androidx.compose.ui.graphics.StrokeCap
import androidx.compose.ui.graphics.StrokeJoin
import androidx.compose.ui.graphics.drawscope.Stroke
import androidx.compose.ui.graphics.vector.ImageVector
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import androidx.core.app.ActivityCompat
import androidx.core.content.ContextCompat
import androidx.lifecycle.Lifecycle
import androidx.lifecycle.LifecycleEventObserver
import androidx.lifecycle.compose.LocalLifecycleOwner
import com.senkron.app.model.ConnectionStatus
import com.senkron.app.model.DiscoveredPeer
import com.senkron.app.sync.ConnectionPath
import com.senkron.app.sync.PairedDevice
import com.senkron.app.sync.SuitabilityResult
import com.senkron.app.sync.SuitabilityStatus
import com.senkron.app.sync.UsbLinkState
import com.senkron.app.ui.theme.AppTheme
import com.senkron.app.ui.theme.JetBrainsMonoFamily
import com.senkron.app.ui.theme.LocalSenkronPalette
import com.senkron.app.ui.theme.PlusJakartaSansFamily
import com.senkron.app.ui.theme.SenkronColors
import com.senkron.app.ui.theme.SpaceGroteskFamily
import java.text.SimpleDateFormat
import java.util.Date
import java.util.Locale

@Composable
fun SenkronHomeScreen(
    deviceName: String,
    noteCount: Int,
    pinnedCount: Int,
    activeTransfersCount: Int,
    completedTransfersCount: Int,
    clipboardCount: Int,
    screenSharingActive: Boolean,
    viewingPcScreen: Boolean,
    lastSyncAtMs: Long?,
    connectionStatus: ConnectionStatus,
    connectionPath: ConnectionPath = ConnectionPath.SEARCHING,
    p2pConnecting: Boolean = false,
    p2pStatusHint: String? = null,
    btConnecting: Boolean = false,
    hasPendingPairChallenge: Boolean = false,
    usbLinkState: UsbLinkState = UsbLinkState(),
    lastError: String? = null,
    suitabilityResult: SuitabilityResult = SuitabilityResult(),
    sessionTrusted: Boolean,
    rttMs: Long?,
    connectedPeerIp: String?,
    connectedPeerName: String?,
    connectedPeerDeviceId: String? = null,
    pairedDevices: List<PairedDevice>,
    discoveredPeers: List<DiscoveredPeer>,
    pairingNotice: String?,
    onDismissNotice: () -> Unit,
    onOpenNotes: () -> Unit,
    onOpenFiles: () -> Unit,
    onOpenClipboard: () -> Unit,
    onOpenMedia: () -> Unit,
    onOpenPeerDialog: () -> Unit,
    onConnectPairedDevice: (PairedDevice) -> Unit,
    onConnectRemoteP2p: (PairedDevice) -> Unit = {},
    onDisconnectRemoteP2p: () -> Unit = {},
    onOpenUsbTetheringSettings: () -> Unit = {},
    onOpenBluetoothPicker: (PairedDevice?) -> Unit = {},
    onDisconnectBluetooth: () -> Unit = {},
    onRunSuitabilityTest: () -> Unit = {},
    onUnpairDevice: (String) -> Unit,
) {
    var usbPromptDismissed by rememberSaveable { mutableStateOf(false) }

    LaunchedEffect(usbLinkState.cableAttached) {
        if (!usbLinkState.cableAttached) {
            usbPromptDismissed = false
        }
    }

    val isBtLive = connectionStatus == ConnectionStatus.CONNECTED &&
        sessionTrusted &&
        connectionPath == ConnectionPath.BLUETOOTH

    Column(
        modifier = Modifier
            .fillMaxSize()
            .background(SenkronColors.WarmPaperCanvas),
    ) {
        HomeTopBar(
            deviceName = deviceName,
            connectionStatus = connectionStatus,
            connectionPath = connectionPath,
            p2pConnecting = p2pConnecting,
            btConnecting = btConnecting,
            hasPendingPairChallenge = hasPendingPairChallenge,
            sessionTrusted = sessionTrusted,
            rttMs = rttMs,
            onStatusClick = onOpenPeerDialog,
            onConnectIpClick = onOpenPeerDialog,
        )

        Column(
            modifier = Modifier
                .fillMaxSize()
                .verticalScroll(rememberScrollState())
                .navigationBarsPadding()
                .padding(horizontal = 16.dp, vertical = 14.dp),
            verticalArrangement = Arrangement.spacedBy(12.dp),
        ) {
            if (!pairingNotice.isNullOrBlank()) {
                PairingNoticeBanner(
                    message = pairingNotice,
                    isSuccess = pairingNotice.contains("kuruldu", ignoreCase = true) ||
                        pairingNotice.contains("geçildi", ignoreCase = true) ||
                        pairingNotice.contains("connected", ignoreCase = true) ||
                        pairingNotice.contains("switched", ignoreCase = true) ||
                        pairingNotice.contains("established", ignoreCase = true),
                    onDismiss = onDismissNotice,
                )
            }

            // 1. Contextual Paired Computer Card at TOP (single-glance, DESIGN.md §16.4 B)
            if (pairedDevices.isEmpty()) {
                Surface(
                    color = SenkronColors.PurePaperSurface,
                    shape = RoundedCornerShape(16.dp),
                    border = BorderStroke(1.dp, SenkronColors.WhisperBorder),
                    modifier = Modifier.fillMaxWidth(),
                ) {
                    Column(
                        modifier = Modifier.padding(horizontal = 16.dp, vertical = 14.dp),
                        verticalArrangement = Arrangement.spacedBy(10.dp),
                    ) {
                        Text(
                            text = s(
                                "Henüz eşleşmiş bilgisayar yok. İlk bağlantıda 3 sayılı güvenlik onayı istenecektir.",
                                "No paired computer yet. A 3-number security confirmation will be requested on first connection.",
                            ),
                            style = MaterialTheme.typography.bodyMedium.copy(fontSize = 13.sp),
                            color = SenkronColors.MutedSteel,
                        )
                        if (usbLinkState.cableAttached && !usbPromptDismissed && !(sessionTrusted && connectionPath == ConnectionPath.USB)) {
                            HorizontalDivider(thickness = 1.dp, color = SenkronColors.WhisperBorder)
                            UsbCableReadyStrip(
                                onOpenUsbTetheringSettings = onOpenUsbTetheringSettings,
                                onDismiss = { usbPromptDismissed = true },
                            )
                        }
                    }
                }
            } else {
                val isAnyUsbConnected = sessionTrusted &&
                    connectionStatus == ConnectionStatus.CONNECTED &&
                    connectionPath == ConnectionPath.USB
                val usbBannerActiveOnFirstCard = usbLinkState.cableAttached &&
                    !usbPromptDismissed &&
                    !isAnyUsbConnected
                val hasAnyConnectedPaired = sessionTrusted &&
                    connectionStatus == ConnectionStatus.CONNECTED &&
                    pairedDevices.any { dev ->
                        (!connectedPeerDeviceId.isNullOrBlank() && connectedPeerDeviceId == dev.deviceId) ||
                            (dev.lastIp.isNotBlank() && connectedPeerIp?.substringBefore(':') == dev.lastIp) ||
                            (dev.lastBtAddress.isNotBlank() && connectedPeerIp.equals(dev.lastBtAddress, ignoreCase = true)) ||
                            connectedPeerName == dev.deviceName
                    }
                Column(verticalArrangement = Arrangement.spacedBy(10.dp)) {
                    pairedDevices.forEachIndexed { index, device ->
                        val isCurrentlyOnline = sessionTrusted &&
                            connectionStatus == ConnectionStatus.CONNECTED &&
                            (
                                (!connectedPeerDeviceId.isNullOrBlank() && connectedPeerDeviceId == device.deviceId) ||
                                    (device.lastIp.isNotBlank() && connectedPeerIp?.substringBefore(':') == device.lastIp) ||
                                    (device.lastBtAddress.isNotBlank() && connectedPeerIp.equals(device.lastBtAddress, ignoreCase = true)) ||
                                    connectedPeerName == device.deviceName
                                )
                        val discoveredMatch = discoveredPeers.firstOrNull { it.deviceId == device.deviceId }
                        PairedDeviceCard(
                            device = device,
                            isOnline = isCurrentlyOnline || discoveredMatch != null,
                            isConnectedSession = isCurrentlyOnline,
                            connectionPath = connectionPath,
                            connectedPeerIp = connectedPeerIp,
                            p2pConnecting = p2pConnecting,
                            p2pStatusHint = p2pStatusHint,
                            btConnecting = btConnecting,
                            usbLinkState = usbLinkState,
                            showUsbPrompt = index == 0 && usbBannerActiveOnFirstCard,
                            compactOffline = hasAnyConnectedPaired || (index > 0 && usbBannerActiveOnFirstCard),
                            canConnectLan = device.lastIp.isNotBlank() || discoveredMatch != null,
                            onDismissUsbPrompt = { usbPromptDismissed = true },
                            onOpenUsbTetheringSettings = onOpenUsbTetheringSettings,
                            lastError = lastError,
                            rttMs = if (isCurrentlyOnline) rttMs else null,
                            onConnect = {
                                val target = if (device.lastIp.isBlank() && discoveredMatch != null) {
                                    device.copy(lastIp = discoveredMatch.ip)
                                } else {
                                    device
                                }
                                onConnectPairedDevice(target)
                            },
                            onConnectRemoteP2p = { onConnectRemoteP2p(device) },
                            onDisconnectRemoteP2p = onDisconnectRemoteP2p,
                            onConnectBluetooth = { onOpenBluetoothPicker(device) },
                            onDisconnectBluetooth = onDisconnectBluetooth,
                            onUnpair = { onUnpairDevice(device.deviceId) },
                        )
                    }
                }
            }

            // 2. Four Compact Active Modules
            ActiveNotesModuleCard(
                noteCount = noteCount,
                pinnedCount = pinnedCount,
                lastSyncAtMs = lastSyncAtMs,
                connectedPeerName = if (sessionTrusted) connectedPeerName else null,
                onOpenNotes = onOpenNotes,
            )

            Row(
                modifier = Modifier.fillMaxWidth(),
                horizontalArrangement = Arrangement.spacedBy(10.dp),
            ) {
                ActiveCompactModuleCard(
                    title = s("Dosya Transferi", "File Transfer"),
                    subtitle = s(
                        "$activeTransfersCount Aktif · $completedTransfersCount Biten",
                        "$activeTransfersCount Active · $completedTransfersCount Done",
                    ),
                    ctaLabel = s("Aç", "Open"),
                    icon = Icons.Outlined.FolderOpen,
                    onClick = onOpenFiles,
                    modifier = Modifier.weight(1f),
                )
                ActiveCompactModuleCard(
                    title = s("Ortak Pano", "Shared Clipboard"),
                    subtitle = s("$clipboardCount Pano Öğesi", "$clipboardCount Clipboard Items"),
                    ctaLabel = s("Aç", "Open"),
                    icon = Icons.Outlined.ContentPaste,
                    onClick = onOpenClipboard,
                    modifier = Modifier.weight(1f),
                )
            }

            MediaHorizontalModuleCard(
                screenSharingActive = screenSharingActive,
                viewingPcScreen = viewingPcScreen,
                isBtLive = isBtLive,
                onClick = onOpenMedia,
            )

            // 3. Secondary Section (Below the Fold)
            BackgroundAndPermissionsCard()

            ConnectionSuitabilityCard(
                result = suitabilityResult,
                onRunTest = onRunSuitabilityTest,
            )

            Spacer(modifier = Modifier.height(12.dp))
        }
    }
}

@Composable
private fun MediaHorizontalModuleCard(
    screenSharingActive: Boolean,
    viewingPcScreen: Boolean,
    isBtLive: Boolean,
    onClick: () -> Unit,
) {
    val subtitleText = when {
        screenSharingActive -> s("Telefon yansıtılıyor", "Mirroring phone")
        viewingPcScreen -> s("PC ekranı izleniyor", "Viewing PC screen")
        isBtLive -> s("Bluetooth · Önizleme", "Bluetooth · Preview")
        else -> s("İki yönlü ekran yansıtma ve uzaktan kontrol", "Two-way screen mirroring and remote control")
    }
    Surface(
        onClick = onClick,
        color = SenkronColors.PurePaperSurface,
        shape = RoundedCornerShape(16.dp),
        border = BorderStroke(1.dp, SenkronColors.WhisperBorder),
        shadowElevation = 1.dp,
        modifier = Modifier
            .fillMaxWidth()
            .heightIn(min = 72.dp),
    ) {
        Row(
            modifier = Modifier
                .fillMaxWidth()
                .padding(horizontal = 14.dp, vertical = 12.dp),
            verticalAlignment = Alignment.CenterVertically,
            horizontalArrangement = Arrangement.SpaceBetween,
        ) {
            Row(
                verticalAlignment = Alignment.CenterVertically,
                horizontalArrangement = Arrangement.spacedBy(12.dp),
                modifier = Modifier
                    .weight(1f)
                    .padding(end = 10.dp),
            ) {
                Surface(
                    color = if (isBtLive) SenkronColors.SlateWash else SenkronColors.TerracottaWash,
                    shape = RoundedCornerShape(10.dp),
                ) {
                    Box(
                        modifier = Modifier.size(38.dp),
                        contentAlignment = Alignment.Center,
                    ) {
                        Icon(
                            imageVector = Icons.Outlined.ScreenshotMonitor,
                            contentDescription = null,
                            tint = if (isBtLive) SenkronColors.SlateInk else SenkronColors.BurntTerracotta,
                            modifier = Modifier.size(20.dp),
                        )
                    }
                }
                Column(verticalArrangement = Arrangement.spacedBy(2.dp)) {
                    Text(
                        text = s("Medya & Ekran", "Media & Screen"),
                        style = MaterialTheme.typography.titleMedium,
                        color = SenkronColors.CharcoalInk,
                        maxLines = 1,
                        overflow = TextOverflow.Ellipsis,
                    )
                    Text(
                        text = subtitleText,
                        style = MaterialTheme.typography.labelSmall,
                        color = if (isBtLive && !screenSharingActive && !viewingPcScreen) {
                            SenkronColors.SlateInk
                        } else {
                            SenkronColors.MutedSteel
                        },
                        maxLines = 1,
                        overflow = TextOverflow.Ellipsis,
                    )
                }
            }

            Surface(
                color = SenkronColors.RecessedStone,
                shape = RoundedCornerShape(9999.dp),
                border = BorderStroke(1.dp, SenkronColors.WhisperBorder),
            ) {
                Text(
                    text = s("Aç", "Open"),
                    style = MaterialTheme.typography.labelLarge.copy(fontSize = 12.sp),
                    color = SenkronColors.CharcoalInk,
                    modifier = Modifier.padding(horizontal = 14.dp, vertical = 8.dp),
                )
            }
        }
    }
}

@Composable
private fun ActiveCompactModuleCard(
    title: String,
    subtitle: String,
    ctaLabel: String,
    icon: ImageVector,
    onClick: () -> Unit,
    modifier: Modifier = Modifier,
) {
    Surface(
        onClick = onClick,
        color = SenkronColors.PurePaperSurface,
        shape = RoundedCornerShape(16.dp),
        border = BorderStroke(1.dp, SenkronColors.WhisperBorder),
        shadowElevation = 1.dp,
        modifier = modifier,
    ) {
        Column(
            modifier = Modifier.padding(14.dp),
            verticalArrangement = Arrangement.spacedBy(10.dp),
        ) {
            Row(
                modifier = Modifier.fillMaxWidth(),
                horizontalArrangement = Arrangement.SpaceBetween,
                verticalAlignment = Alignment.CenterVertically,
            ) {
                Surface(
                    color = SenkronColors.TerracottaWash,
                    shape = RoundedCornerShape(10.dp),
                ) {
                    Box(
                        modifier = Modifier.size(34.dp),
                        contentAlignment = Alignment.Center,
                    ) {
                        Icon(
                            imageVector = icon,
                            contentDescription = null,
                            tint = SenkronColors.BurntTerracotta,
                            modifier = Modifier.size(18.dp),
                        )
                    }
                }
                Surface(
                    color = SenkronColors.SyncEmeraldWash,
                    shape = RoundedCornerShape(9999.dp),
                ) {
                    Text(
                        text = s("Aktif", "Active"),
                        style = MaterialTheme.typography.labelSmall.copy(
                            fontFamily = PlusJakartaSansFamily,
                            fontSize = 10.sp,
                        ),
                        color = SenkronColors.SyncEmerald,
                        modifier = Modifier.padding(horizontal = 8.dp, vertical = 3.dp),
                    )
                }
            }
            Column(verticalArrangement = Arrangement.spacedBy(2.dp)) {
                Text(
                    text = title,
                    style = MaterialTheme.typography.titleMedium,
                    color = SenkronColors.CharcoalInk,
                    maxLines = 1,
                    overflow = TextOverflow.Ellipsis,
                )
                Text(
                    text = subtitle,
                    style = MaterialTheme.typography.labelSmall,
                    color = SenkronColors.MutedSteel,
                    maxLines = 1,
                    overflow = TextOverflow.Ellipsis,
                )
            }
            Surface(
                color = SenkronColors.RecessedStone,
                shape = RoundedCornerShape(8.dp),
                modifier = Modifier.fillMaxWidth(),
            ) {
                Text(
                    text = ctaLabel,
                    style = MaterialTheme.typography.labelLarge.copy(fontSize = 12.sp),
                    color = SenkronColors.CharcoalInk,
                    modifier = Modifier.padding(horizontal = 10.dp, vertical = 7.dp),
                )
            }
        }
    }
}

@Composable
private fun HomeTopBar(
    deviceName: String,
    connectionStatus: ConnectionStatus,
    connectionPath: ConnectionPath,
    p2pConnecting: Boolean,
    btConnecting: Boolean,
    hasPendingPairChallenge: Boolean,
    sessionTrusted: Boolean,
    rttMs: Long?,
    onStatusClick: () -> Unit,
    onConnectIpClick: () -> Unit,
) {
    Surface(
        color = SenkronColors.PurePaperSurface,
        modifier = Modifier.fillMaxWidth(),
    ) {
        Column(modifier = Modifier.statusBarsPadding()) {
            Row(
                modifier = Modifier
                    .fillMaxWidth()
                    .padding(horizontal = 12.dp, vertical = 10.dp),
                verticalAlignment = Alignment.CenterVertically,
                horizontalArrangement = Arrangement.spacedBy(8.dp),
            ) {
                Row(
                    verticalAlignment = Alignment.CenterVertically,
                    horizontalArrangement = Arrangement.spacedBy(8.dp),
                    modifier = Modifier.weight(1f),
                ) {
                    HomeSenkronMark(modifier = Modifier.size(24.dp))
                    Column {
                        Text(
                            text = "Senkron",
                            style = MaterialTheme.typography.headlineSmall.copy(fontSize = 18.sp),
                            color = SenkronColors.CharcoalInk,
                            maxLines = 1,
                            softWrap = false,
                        )
                        Text(
                            text = deviceName,
                            style = MaterialTheme.typography.labelSmall.copy(
                                fontFamily = PlusJakartaSansFamily,
                                fontSize = 10.5.sp,
                            ),
                            color = SenkronColors.MutedSteel,
                            maxLines = 1,
                            overflow = TextOverflow.Ellipsis,
                        )
                    }
                }

                Row(
                    verticalAlignment = Alignment.CenterVertically,
                    horizontalArrangement = Arrangement.spacedBy(4.dp),
                ) {
                    val context = LocalContext.current
                    val currentLang = LocalAppLang.current
                    val isDark = LocalSenkronPalette.current.isDark
                    val langToggleDesc = s("Dil değiştir", "Switch language")
                    val themeToggleDesc = if (isDark) {
                        s("Açık temaya geç", "Switch to Light theme")
                    } else {
                        s("Koyu temaya geç", "Switch to Dark theme")
                    }
                    ConnectionPathStatusPill(
                        connectionStatus = connectionStatus,
                        connectionPath = connectionPath,
                        p2pConnecting = p2pConnecting,
                        btConnecting = btConnecting,
                        hasPendingPairChallenge = hasPendingPairChallenge,
                        sessionTrusted = sessionTrusted,
                        rttMs = rttMs,
                        onClick = onStatusClick,
                    )
                    Surface(
                        onClick = onConnectIpClick,
                        color = SenkronColors.RecessedStone,
                        shape = RoundedCornerShape(9999.dp),
                        border = BorderStroke(1.dp, SenkronColors.WhisperBorder),
                        modifier = Modifier.heightIn(min = 36.dp),
                    ) {
                        Row(
                            modifier = Modifier.padding(horizontal = 8.dp, vertical = 6.dp),
                            verticalAlignment = Alignment.CenterVertically,
                            horizontalArrangement = Arrangement.spacedBy(3.dp),
                        ) {
                            Icon(
                                imageVector = Icons.Rounded.Lan,
                                contentDescription = s("IP ile Bağlan", "Connect via IP"),
                                tint = SenkronColors.CharcoalInk,
                                modifier = Modifier.size(13.dp),
                            )
                            Text(
                                text = "IP",
                                style = MaterialTheme.typography.labelLarge.copy(fontSize = 11.sp),
                                color = SenkronColors.CharcoalInk,
                                maxLines = 1,
                                softWrap = false,
                            )
                        }
                    }
                    Surface(
                        onClick = { AppI18n.toggle(context) },
                        color = SenkronColors.RecessedStone,
                        shape = RoundedCornerShape(9999.dp),
                        border = BorderStroke(1.dp, SenkronColors.WhisperBorder),
                        modifier = Modifier
                            .heightIn(min = 36.dp)
                            .semantics { contentDescription = langToggleDesc },
                    ) {
                        Box(
                            contentAlignment = Alignment.Center,
                            modifier = Modifier.padding(horizontal = 8.dp, vertical = 6.dp),
                        ) {
                            Text(
                                text = currentLang.shortLabel,
                                style = MaterialTheme.typography.labelLarge.copy(fontSize = 11.sp),
                                color = SenkronColors.CharcoalInk,
                                maxLines = 1,
                                softWrap = false,
                            )
                        }
                    }
                    Surface(
                        onClick = { AppTheme.toggle(context) },
                        color = SenkronColors.RecessedStone,
                        shape = RoundedCornerShape(9999.dp),
                        border = BorderStroke(1.dp, SenkronColors.WhisperBorder),
                        modifier = Modifier
                            .size(36.dp)
                            .semantics { contentDescription = themeToggleDesc },
                    ) {
                        Box(contentAlignment = Alignment.Center) {
                            Icon(
                                imageVector = if (isDark) Icons.Rounded.LightMode else Icons.Rounded.DarkMode,
                                contentDescription = null,
                                tint = SenkronColors.CharcoalInk,
                                modifier = Modifier.size(16.dp),
                            )
                        }
                    }
                }
            }
            HorizontalDivider(thickness = 1.dp, color = SenkronColors.WhisperBorder)
        }
    }
}

@Composable
private fun HomeSenkronMark(modifier: Modifier = Modifier) {
    val palette = LocalSenkronPalette.current
    val markBg = if (palette.isDark) Color(0xFF222228) else palette.charcoalInk
    val markBorder = if (palette.isDark) palette.whisperBorder else Color.Transparent
    val backCardColor = if (palette.isDark) Color(0xFFF4F3EF) else palette.warmPaperCanvas
    val linePrimaryColor = palette.mutedSteel
    val lineSecondaryColor = palette.focusedStoneBorder
    val accentCardColor = palette.burntTerracotta
    Canvas(modifier = modifier) {
        val s = minOf(size.width, size.height) / 108f
        drawRoundRect(
            color = markBg,
            topLeft = Offset(4f * s, 4f * s),
            size = Size(100f * s, 100f * s),
            cornerRadius = CornerRadius(24f * s, 24f * s),
        )
        if (markBorder != Color.Transparent) {
            drawRoundRect(
                color = markBorder,
                topLeft = Offset(4f * s, 4f * s),
                size = Size(100f * s, 100f * s),
                cornerRadius = CornerRadius(24f * s, 24f * s),
                style = Stroke(width = 2.5f * s),
            )
        }
        // Back Warm Paper card
        drawRoundRect(
            color = backCardColor,
            topLeft = Offset(26f * s, 25f * s),
            size = Size(36f * s, 44f * s),
            cornerRadius = CornerRadius(7f * s, 7f * s),
        )
        drawRoundRect(
            color = linePrimaryColor,
            topLeft = Offset(32f * s, 34f * s),
            size = Size(20f * s, 3.5f * s),
            cornerRadius = CornerRadius(1.75f * s, 1.75f * s),
        )
        drawRoundRect(
            color = lineSecondaryColor,
            topLeft = Offset(32f * s, 42f * s),
            size = Size(14f * s, 3.5f * s),
            cornerRadius = CornerRadius(1.75f * s, 1.75f * s),
        )
        // Front Burnt Terracotta card
        drawRoundRect(
            color = accentCardColor,
            topLeft = Offset(46f * s, 39f * s),
            size = Size(36f * s, 44f * s),
            cornerRadius = CornerRadius(7f * s, 7f * s),
        )
        val stroke = Stroke(width = 4f * s, cap = StrokeCap.Round, join = StrokeJoin.Round)
        val rightArrow = Path().apply {
            moveTo(55f * s, 56f * s)
            lineTo(71f * s, 56f * s)
            moveTo(67f * s, 51.5f * s)
            lineTo(71.5f * s, 56f * s)
            lineTo(67f * s, 60.5f * s)
        }
        drawPath(rightArrow, color = Color.White, style = stroke)
        val leftArrow = Path().apply {
            moveTo(73f * s, 68f * s)
            lineTo(57f * s, 68f * s)
            moveTo(61f * s, 63.5f * s)
            lineTo(56.5f * s, 68f * s)
            lineTo(61f * s, 72.5f * s)
        }
        drawPath(leftArrow, color = Color(0xFFFBF6EC), style = stroke)
    }
}

@Composable
private fun PairingNoticeBanner(
    message: String,
    isSuccess: Boolean,
    onDismiss: () -> Unit,
) {
    val bg = if (isSuccess) SenkronColors.SyncEmeraldWash else SenkronColors.TerracottaWash
    val fg = if (isSuccess) SenkronColors.SyncEmerald else SenkronColors.BurntTerracotta
    val border = if (isSuccess) SenkronColors.SyncEmeraldBorder else SenkronColors.TerracottaBorder

    Surface(
        color = bg,
        shape = RoundedCornerShape(14.dp),
        border = BorderStroke(1.dp, border),
        modifier = Modifier.fillMaxWidth(),
    ) {
        Row(
            modifier = Modifier
                .fillMaxWidth()
                .padding(start = 14.dp, end = 4.dp, top = 6.dp, bottom = 6.dp),
            verticalAlignment = Alignment.CenterVertically,
            horizontalArrangement = Arrangement.SpaceBetween,
        ) {
            Text(
                text = message,
                style = MaterialTheme.typography.bodyMedium.copy(
                    fontSize = 13.sp,
                    fontWeight = FontWeight.Medium,
                ),
                color = fg,
                modifier = Modifier.weight(1f),
            )
            IconButton(onClick = onDismiss) {
                Icon(
                    imageVector = Icons.Rounded.Close,
                    contentDescription = s("Kapat", "Close"),
                    tint = fg,
                    modifier = Modifier.size(18.dp),
                )
            }
        }
    }
}

@Composable
private fun ActiveNotesModuleCard(
    noteCount: Int,
    pinnedCount: Int,
    lastSyncAtMs: Long?,
    connectedPeerName: String?,
    onOpenNotes: () -> Unit,
) {
    val lang = LocalAppLang.current
    val syncLabel = remember(lastSyncAtMs, connectedPeerName, lang) {
        if (lastSyncAtMs != null) {
            val formatted = SimpleDateFormat("HH:mm", Locale.ROOT).format(Date(lastSyncAtMs))
            s(lang, "Son eşitlenme: $formatted", "Last synced: $formatted")
        } else if (connectedPeerName != null) {
            s(lang, "$connectedPeerName ile eşitleniyor", "Syncing with $connectedPeerName")
        } else {
            s(lang, "Yerel depolama hazır", "Local storage ready")
        }
    }

    Surface(
        onClick = onOpenNotes,
        color = SenkronColors.PurePaperSurface,
        shape = RoundedCornerShape(20.dp),
        border = BorderStroke(1.5.dp, SenkronColors.WhisperBorder),
        shadowElevation = 2.dp,
        modifier = Modifier.fillMaxWidth(),
    ) {
        Column(
            modifier = Modifier.padding(16.dp),
            verticalArrangement = Arrangement.spacedBy(10.dp),
        ) {
            Row(
                modifier = Modifier.fillMaxWidth(),
                horizontalArrangement = Arrangement.SpaceBetween,
                verticalAlignment = Alignment.Top,
            ) {
                Row(
                    verticalAlignment = Alignment.CenterVertically,
                    horizontalArrangement = Arrangement.spacedBy(12.dp),
                ) {
                    Surface(
                        color = SenkronColors.TerracottaWash,
                        shape = RoundedCornerShape(12.dp),
                    ) {
                        Box(
                            modifier = Modifier.size(42.dp),
                            contentAlignment = Alignment.Center,
                        ) {
                            Icon(
                                imageVector = Icons.Outlined.Description,
                                contentDescription = null,
                                tint = SenkronColors.BurntTerracotta,
                                modifier = Modifier.size(22.dp),
                            )
                        }
                    }
                    Column(verticalArrangement = Arrangement.spacedBy(2.dp)) {
                        Text(
                            text = s("Not Defteri", "Notes"),
                            style = MaterialTheme.typography.titleLarge.copy(
                                fontSize = 19.sp,
                                fontWeight = FontWeight.Bold,
                            ),
                            color = SenkronColors.CharcoalInk,
                        )
                        Text(
                            text = s("$noteCount Not · $pinnedCount Sabitlenen", "$noteCount Notes · $pinnedCount Pinned"),
                            style = MaterialTheme.typography.labelSmall.copy(fontSize = 12.sp),
                            color = SenkronColors.MutedSteel,
                        )
                    }
                }

                Surface(
                    color = SenkronColors.SyncEmeraldWash,
                    shape = RoundedCornerShape(9999.dp),
                ) {
                    Text(
                        text = s("Aktif Modül", "Active Module"),
                        style = MaterialTheme.typography.labelLarge.copy(fontSize = 11.sp),
                        color = SenkronColors.SyncEmerald,
                        modifier = Modifier.padding(horizontal = 10.dp, vertical = 5.dp),
                    )
                }
            }

            Text(
                text = s(
                    "Bağlı cihazlarınızla anlık paylaşılan not kartları.",
                    "Note cards synced instantly with your connected devices.",
                ),
                style = MaterialTheme.typography.bodyMedium,
                color = SenkronColors.GraphiteBody,
            )

            HorizontalDivider(thickness = 1.dp, color = SenkronColors.WhisperBorder)

            Row(
                modifier = Modifier.fillMaxWidth(),
                horizontalArrangement = Arrangement.SpaceBetween,
                verticalAlignment = Alignment.CenterVertically,
            ) {
                Text(
                    text = syncLabel,
                    style = MaterialTheme.typography.labelSmall,
                    color = SenkronColors.MutedSteel,
                )
                Button(
                    onClick = onOpenNotes,
                    colors = ButtonDefaults.buttonColors(
                        containerColor = SenkronColors.BurntTerracotta,
                        contentColor = SenkronColors.OnAccentWhite,
                    ),
                    shape = RoundedCornerShape(10.dp),
                    contentPadding = PaddingValues(horizontal = 16.dp, vertical = 10.dp),
                ) {
                    Text(
                        text = s("Not Defterini Aç", "Open Notes"),
                        style = MaterialTheme.typography.labelLarge,
                    )
                }
            }
        }
    }
}

@Composable
private fun UsbCableReadyStrip(
    onOpenUsbTetheringSettings: () -> Unit,
    onDismiss: () -> Unit,
) {
    Surface(
        color = SenkronColors.RecessedStone,
        shape = RoundedCornerShape(12.dp),
        border = BorderStroke(1.dp, SenkronColors.FocusedStoneBorder),
        modifier = Modifier.fillMaxWidth(),
    ) {
        Column(
            modifier = Modifier.padding(start = 12.dp, end = 12.dp, top = 4.dp, bottom = 12.dp),
            verticalArrangement = Arrangement.spacedBy(8.dp),
        ) {
            Row(
                modifier = Modifier.fillMaxWidth(),
                horizontalArrangement = Arrangement.SpaceBetween,
                verticalAlignment = Alignment.CenterVertically,
            ) {
                Text(
                    text = s("Kablolu Bağlantı Hazır", "Wired Connection Ready"),
                    fontFamily = SpaceGroteskFamily,
                    fontWeight = FontWeight.SemiBold,
                    fontSize = 13.sp,
                    color = SenkronColors.CharcoalInk,
                    modifier = Modifier.weight(1f),
                )
                IconButton(
                    onClick = onDismiss,
                    modifier = Modifier.size(44.dp),
                ) {
                    Icon(
                        imageVector = Icons.Rounded.Close,
                        contentDescription = s("Kapat", "Close"),
                        tint = SenkronColors.MutedSteel,
                        modifier = Modifier.size(18.dp),
                    )
                }
            }
            Text(
                text = s(
                    "Sıfır gecikme için USB paylaşımını açın — Wi-Fi kapalıyken de çalışır.",
                    "Enable USB tethering for zero latency — works even with Wi-Fi off.",
                ),
                style = MaterialTheme.typography.bodyMedium.copy(fontSize = 12.sp, lineHeight = 17.sp),
                color = SenkronColors.GraphiteBody,
            )
            Button(
                onClick = onOpenUsbTetheringSettings,
                colors = ButtonDefaults.buttonColors(
                    containerColor = SenkronColors.BurntTerracotta,
                    contentColor = SenkronColors.OnAccentWhite,
                ),
                shape = RoundedCornerShape(10.dp),
                contentPadding = PaddingValues(horizontal = 14.dp, vertical = 10.dp),
                modifier = Modifier
                    .fillMaxWidth()
                    .heightIn(min = 44.dp),
            ) {
                Text(
                    text = s("USB Paylaşımını Aç", "Enable USB Tethering"),
                    style = MaterialTheme.typography.labelLarge.copy(fontSize = 12.5.sp),
                )
            }
        }
    }
}

@Composable
private fun PairedDeviceCard(
    device: PairedDevice,
    isOnline: Boolean,
    isConnectedSession: Boolean,
    connectionPath: ConnectionPath,
    connectedPeerIp: String?,
    p2pConnecting: Boolean,
    p2pStatusHint: String?,
    btConnecting: Boolean,
    usbLinkState: UsbLinkState,
    showUsbPrompt: Boolean,
    compactOffline: Boolean = false,
    canConnectLan: Boolean = device.lastIp.isNotBlank(),
    onDismissUsbPrompt: () -> Unit,
    onOpenUsbTetheringSettings: () -> Unit,
    lastError: String?,
    rttMs: Long?,
    onConnect: () -> Unit,
    onConnectRemoteP2p: () -> Unit,
    onDisconnectRemoteP2p: () -> Unit,
    onConnectBluetooth: () -> Unit,
    onDisconnectBluetooth: () -> Unit,
    onUnpair: () -> Unit,
) {
    val isUsbConnected = isConnectedSession && connectionPath == ConnectionPath.USB
    val isP2pConnected = isConnectedSession && connectionPath == ConnectionPath.P2P
    val isBtConnected = isConnectedSession && connectionPath == ConnectionPath.BLUETOOTH

    val dotColor = when {
        isUsbConnected -> SenkronColors.SyncEmerald
        isP2pConnected -> SenkronColors.BurntTerracotta
        isBtConnected -> SenkronColors.SlateInk
        isOnline -> SenkronColors.SyncEmerald
        else -> SenkronColors.MutedSteel
    }

    val subtitleColor = when {
        isP2pConnected -> SenkronColors.BurntTerracotta
        isBtConnected -> SenkronColors.SlateInk
        else -> SenkronColors.MutedSteel
    }

    val usbWiredLabel = s("USB Kablolu", "USB Wired")
    val remoteP2pLabel = s("Uzaktan P2P", "Remote P2P")
    val homeWifiLabel = s("Ev Wi-Fi", "Home Wi-Fi")
    val offlineLabel = s("Çevrimdışı", "Offline")

    val subtitleText = buildString {
        append("Windows")
        when {
            isUsbConnected -> append(" · $usbWiredLabel")
            isP2pConnected -> append(" · $remoteP2pLabel")
            isBtConnected -> append(" · Bluetooth")
            isConnectedSession -> {
                val lanIp = connectedPeerIp?.substringBefore(':')?.takeIf { it.isNotBlank() }
                    ?: device.lastIp.takeIf { it.isNotBlank() }
                append(" · ")
                append(lanIp ?: homeWifiLabel)
            }
            isOnline -> {
                if (device.lastIp.isNotBlank()) {
                    append(" · ")
                    append(device.lastIp)
                } else {
                    append(" · $homeWifiLabel")
                }
            }
            else -> append(" · $offlineLabel")
        }
        if (isConnectedSession && rttMs != null) {
            append(" · ")
            append(rttMs)
            append(" ms")
        }
    }

    // Contextual single bottom strip — strictly at most ONE strip rendered (DESIGN.md §16.4 B)
    val showUsbStrip = showUsbPrompt && usbLinkState.cableAttached && !isUsbConnected
    val showOfflineStrip = !showUsbStrip && !isOnline && !isConnectedSession && !compactOffline
    val showBtConnectedStrip = !showUsbStrip && isBtConnected

    Surface(
        color = SenkronColors.PurePaperSurface,
        shape = RoundedCornerShape(16.dp),
        border = BorderStroke(1.dp, SenkronColors.WhisperBorder),
        modifier = Modifier.fillMaxWidth(),
    ) {
        Column(
            modifier = Modifier
                .fillMaxWidth()
                .padding(horizontal = 16.dp, vertical = 14.dp),
            verticalArrangement = Arrangement.spacedBy(10.dp),
        ) {
            Row(
                modifier = Modifier.fillMaxWidth(),
                verticalAlignment = Alignment.CenterVertically,
                horizontalArrangement = Arrangement.SpaceBetween,
            ) {
                Row(
                    verticalAlignment = Alignment.CenterVertically,
                    horizontalArrangement = Arrangement.spacedBy(10.dp),
                    modifier = Modifier
                        .weight(1f)
                        .padding(end = 6.dp),
                ) {
                    Surface(
                        color = SenkronColors.RecessedStone,
                        shape = RoundedCornerShape(10.dp),
                    ) {
                        Box(
                            modifier = Modifier.size(36.dp),
                            contentAlignment = Alignment.Center,
                        ) {
                            Icon(
                                imageVector = Icons.Rounded.Computer,
                                contentDescription = null,
                                tint = SenkronColors.CharcoalInk,
                                modifier = Modifier.size(18.dp),
                            )
                        }
                    }
                    Column(verticalArrangement = Arrangement.spacedBy(2.dp)) {
                        Row(
                            verticalAlignment = Alignment.CenterVertically,
                            horizontalArrangement = Arrangement.spacedBy(6.dp),
                        ) {
                            Box(
                                modifier = Modifier
                                    .size(7.dp)
                                    .clip(CircleShape)
                                    .background(dotColor),
                            )
                            Text(
                                text = device.deviceName,
                                style = MaterialTheme.typography.labelLarge.copy(fontSize = 13.5.sp),
                                color = SenkronColors.CharcoalInk,
                                maxLines = 1,
                                overflow = TextOverflow.Ellipsis,
                            )
                        }
                        Text(
                            text = subtitleText,
                            style = MaterialTheme.typography.labelSmall,
                            color = subtitleColor,
                            maxLines = 1,
                            overflow = TextOverflow.Ellipsis,
                        )
                    }
                }

                Row(
                    verticalAlignment = Alignment.CenterVertically,
                    horizontalArrangement = Arrangement.spacedBy(2.dp),
                ) {
                    val unpairContentDesc = s("Eşleşmeyi Kaldır", "Unpair")
                    if (!isConnectedSession && isOnline && canConnectLan) {
                        TextButton(
                            onClick = onConnect,
                            contentPadding = PaddingValues(horizontal = 6.dp, vertical = 4.dp),
                        ) {
                            Text(
                                text = s("Bağlan", "Connect"),
                                style = MaterialTheme.typography.labelLarge.copy(fontSize = 11.5.sp),
                                color = SenkronColors.BurntTerracotta,
                                maxLines = 1,
                            )
                        }
                    }
                    TextButton(
                        onClick = onUnpair,
                        contentPadding = PaddingValues(horizontal = 6.dp, vertical = 4.dp),
                        modifier = Modifier.semantics { contentDescription = unpairContentDesc },
                    ) {
                        Text(
                            text = s("Kaldır", "Remove"),
                            style = MaterialTheme.typography.labelLarge.copy(fontSize = 11.5.sp),
                            color = SenkronColors.CrimsonDelete,
                            maxLines = 1,
                        )
                    }
                }
            }

            if (isP2pConnected || isBtConnected) {
                Row(
                    modifier = Modifier.fillMaxWidth(),
                    horizontalArrangement = Arrangement.SpaceBetween,
                    verticalAlignment = Alignment.CenterVertically,
                ) {
                    Text(
                        text = if (isBtConnected) {
                            s("Bluetooth bağlantısı aktif", "Bluetooth connection active")
                        } else {
                            s("Uzaktan P2P bağlantısı aktif", "Remote P2P connection active")
                        },
                        style = MaterialTheme.typography.bodyMedium.copy(fontSize = 12.sp),
                        color = if (isBtConnected) SenkronColors.SlateInk else SenkronColors.BurntTerracotta,
                        maxLines = 1,
                        overflow = TextOverflow.Ellipsis,
                        modifier = Modifier
                            .weight(1f)
                            .padding(end = 8.dp),
                    )
                    Surface(
                        onClick = if (isBtConnected) onDisconnectBluetooth else onDisconnectRemoteP2p,
                        color = SenkronColors.RecessedStone,
                        shape = RoundedCornerShape(8.dp),
                        border = BorderStroke(1.dp, SenkronColors.WhisperBorder),
                        modifier = Modifier.heightIn(min = 36.dp),
                    ) {
                        Box(
                            contentAlignment = Alignment.Center,
                            modifier = Modifier.padding(horizontal = 12.dp, vertical = 7.dp),
                        ) {
                            Text(
                                text = s("Bağlantıyı Kes", "Disconnect"),
                                style = MaterialTheme.typography.labelLarge.copy(fontSize = 11.5.sp),
                                color = SenkronColors.CharcoalInk,
                                maxLines = 1,
                            )
                        }
                    }
                }
            }

            if (showUsbStrip) {
                HorizontalDivider(thickness = 1.dp, color = SenkronColors.WhisperBorder)
                UsbCableReadyStrip(
                    onOpenUsbTetheringSettings = onOpenUsbTetheringSettings,
                    onDismiss = onDismissUsbPrompt,
                )
            } else if (showOfflineStrip) {
                HorizontalDivider(thickness = 1.dp, color = SenkronColors.WhisperBorder)
                Column(verticalArrangement = Arrangement.spacedBy(8.dp)) {
                    Text(
                        text = s(
                            "Farklı ağdasınız — doğrudan bağlanın",
                            "On a different network — connect directly",
                        ),
                        style = MaterialTheme.typography.bodyMedium.copy(fontSize = 12.5.sp),
                        color = SenkronColors.MutedSteel,
                    )
                    if (p2pConnecting && !p2pStatusHint.isNullOrBlank()) {
                        Surface(
                            color = SenkronColors.SearchingAmberWash,
                            shape = RoundedCornerShape(10.dp),
                            border = BorderStroke(1.dp, SenkronColors.SearchingAmber.copy(alpha = 0.25f)),
                            modifier = Modifier.fillMaxWidth(),
                        ) {
                            Text(
                                text = p2pStatusHint,
                                style = MaterialTheme.typography.labelLarge.copy(fontSize = 12.sp),
                                color = SenkronColors.SearchingAmber,
                                modifier = Modifier.padding(horizontal = 12.dp, vertical = 8.dp),
                            )
                        }
                    } else if (btConnecting) {
                        Surface(
                            color = SenkronColors.SlateWash,
                            shape = RoundedCornerShape(10.dp),
                            border = BorderStroke(1.dp, SenkronColors.SlateBorder),
                            modifier = Modifier.fillMaxWidth(),
                        ) {
                            Text(
                                text = s("Bluetooth bağlantısı kuruluyor...", "Connecting via Bluetooth..."),
                                style = MaterialTheme.typography.labelLarge.copy(fontSize = 12.sp),
                                color = SenkronColors.SlateInk,
                                modifier = Modifier.padding(horizontal = 12.dp, vertical = 8.dp),
                            )
                        }
                    } else if (!p2pConnecting && !btConnecting && !lastError.isNullOrBlank()) {
                        Surface(
                            color = SenkronColors.CrimsonWash,
                            shape = RoundedCornerShape(10.dp),
                            border = BorderStroke(1.dp, SenkronColors.CrimsonDelete.copy(alpha = 0.25f)),
                            modifier = Modifier.fillMaxWidth(),
                        ) {
                            Text(
                                text = lastError,
                                style = MaterialTheme.typography.bodyMedium.copy(fontSize = 12.5.sp),
                                color = SenkronColors.CrimsonDelete,
                                modifier = Modifier.padding(horizontal = 12.dp, vertical = 8.dp),
                            )
                        }
                    }
                    Row(
                        modifier = Modifier.fillMaxWidth(),
                        horizontalArrangement = Arrangement.spacedBy(8.dp),
                    ) {
                        Button(
                            onClick = onConnectRemoteP2p,
                            enabled = !p2pConnecting && !btConnecting,
                            colors = ButtonDefaults.buttonColors(
                                containerColor = SenkronColors.BurntTerracotta,
                                contentColor = SenkronColors.OnAccentWhite,
                                disabledContainerColor = SenkronColors.RecessedStone,
                                disabledContentColor = SenkronColors.MutedSteel,
                            ),
                            shape = RoundedCornerShape(10.dp),
                            contentPadding = PaddingValues(horizontal = 10.dp, vertical = 10.dp),
                            modifier = Modifier
                                .weight(1f)
                                .heightIn(min = 44.dp),
                        ) {
                            Text(
                                text = if (p2pConnecting) {
                                    s("Bağlanıyor...", "Connecting...")
                                } else {
                                    s("Uzaktan Bağlan", "Connect Remotely")
                                },
                                style = MaterialTheme.typography.labelLarge.copy(fontSize = 12.5.sp),
                                maxLines = 1,
                                overflow = TextOverflow.Ellipsis,
                            )
                        }
                        Surface(
                            onClick = onConnectBluetooth,
                            enabled = !btConnecting && !p2pConnecting,
                            color = SenkronColors.SlateWash,
                            shape = RoundedCornerShape(10.dp),
                            border = BorderStroke(1.dp, SenkronColors.SlateBorder),
                            modifier = Modifier
                                .weight(1f)
                                .heightIn(min = 44.dp),
                        ) {
                            Box(
                                contentAlignment = Alignment.Center,
                                modifier = Modifier.padding(horizontal = 10.dp, vertical = 10.dp),
                            ) {
                                Text(
                                    text = if (btConnecting) {
                                        s("Bağlanıyor...", "Connecting...")
                                    } else {
                                        s("Bluetooth ile Bağlan", "Connect via Bluetooth")
                                    },
                                    style = MaterialTheme.typography.labelLarge.copy(fontSize = 12.5.sp),
                                    color = SenkronColors.SlateInk,
                                    maxLines = 1,
                                    overflow = TextOverflow.Ellipsis,
                                )
                            }
                        }
                    }
                }
            } else if (showBtConnectedStrip) {
                HorizontalDivider(thickness = 1.dp, color = SenkronColors.WhisperBorder)
                Surface(
                    color = SenkronColors.SlateWash,
                    shape = RoundedCornerShape(10.dp),
                    modifier = Modifier.fillMaxWidth(),
                ) {
                    Row(
                        modifier = Modifier
                            .fillMaxWidth()
                            .padding(horizontal = 12.dp, vertical = 9.dp),
                        verticalAlignment = Alignment.CenterVertically,
                        horizontalArrangement = Arrangement.spacedBy(8.dp),
                    ) {
                        Box(
                            modifier = Modifier
                                .size(6.dp)
                                .clip(CircleShape)
                                .background(SenkronColors.SlateInk),
                        )
                        Text(
                            text = s(
                                "Ev Wi-Fi veya USB algılandığında bağlantı otomatik yükseltilir.",
                                "Connection upgrades automatically when Home Wi-Fi or USB is detected.",
                            ),
                            style = MaterialTheme.typography.bodyMedium.copy(
                                fontSize = 12.sp,
                                lineHeight = 16.sp,
                            ),
                            color = SenkronColors.SlateInk,
                            modifier = Modifier.weight(1f),
                        )
                    }
                }
            }
        }
    }
}

@Composable
private fun ConnectionSuitabilityCard(
    result: SuitabilityResult,
    onRunTest: () -> Unit,
) {
    Surface(
        color = SenkronColors.SubtlePaperSurface,
        shape = RoundedCornerShape(14.dp),
        border = BorderStroke(1.dp, SenkronColors.WhisperBorder),
        modifier = Modifier.fillMaxWidth(),
    ) {
        Column(
            modifier = Modifier.padding(16.dp),
            verticalArrangement = Arrangement.spacedBy(10.dp),
        ) {
            Row(
                modifier = Modifier.fillMaxWidth(),
                horizontalArrangement = Arrangement.SpaceBetween,
                verticalAlignment = Alignment.CenterVertically,
            ) {
                Text(
                    text = s("Bağlantı Uygunluğu", "Connection Suitability"),
                    style = MaterialTheme.typography.titleMedium.copy(
                        fontSize = 14.sp,
                        fontWeight = FontWeight.SemiBold,
                    ),
                    color = SenkronColors.CharcoalInk,
                )
                Surface(
                    onClick = { if (!result.isTesting) onRunTest() },
                    color = if (result.isTesting) SenkronColors.SearchingAmberWash else SenkronColors.RecessedStone,
                    shape = RoundedCornerShape(10.dp),
                    border = BorderStroke(1.dp, SenkronColors.WhisperBorder),
                    modifier = Modifier.heightIn(min = 40.dp),
                ) {
                    Box(
                        contentAlignment = Alignment.Center,
                        modifier = Modifier.padding(horizontal = 12.dp, vertical = 8.dp),
                    ) {
                        Text(
                            text = if (result.isTesting) {
                                s("Test Ediliyor...", "Testing...")
                            } else {
                                s("Bağlantı Uygunluğunu Test Et", "Test Connection Suitability")
                            },
                            style = MaterialTheme.typography.labelLarge.copy(fontSize = 12.sp),
                            color = if (result.isTesting) SenkronColors.SearchingAmber else SenkronColors.CharcoalInk,
                        )
                    }
                }
            }

            result.status?.let { status ->
                val (bg, fg, title, subtitle) = when (status) {
                    SuitabilityStatus.DIRECT_READY -> listOf(
                        SenkronColors.SyncEmeraldWash,
                        SenkronColors.SyncEmerald,
                        s("Doğrudan Bağlantıya Uygun", "Ready for Direct Connection"),
                        s("Aracısız hızlı uzaktan erişim hazır", "Fast peer-to-peer remote access is ready"),
                    )
                    SuitabilityStatus.RESTRICTED -> listOf(
                        SenkronColors.SearchingAmberWash,
                        SenkronColors.SearchingAmber,
                        s("Kısıtlı Ağ", "Restricted Network"),
                        s("Karşı cihaz uygunsa çalışır", "Works if the peer device allows direct connections"),
                    )
                    SuitabilityStatus.BLOCKED -> listOf(
                        SenkronColors.CrimsonWash,
                        SenkronColors.CrimsonDelete,
                        s("Engelli / İnternet Yok", "Blocked / No Internet"),
                        s(
                            "Ağ erişimi veya doğrudan bağlantı desteklenmiyor",
                            "Network access or direct connection is not supported",
                        ),
                    )
                }
                val bgColor = bg as Color
                val fgColor = fg as Color
                Surface(
                    color = bgColor,
                    shape = RoundedCornerShape(12.dp),
                    border = BorderStroke(1.dp, fgColor.copy(alpha = 0.25f)),
                    modifier = Modifier.fillMaxWidth(),
                ) {
                    Column(
                        modifier = Modifier.padding(12.dp),
                        verticalArrangement = Arrangement.spacedBy(2.dp),
                    ) {
                        Text(
                            text = title as String,
                            style = MaterialTheme.typography.labelLarge.copy(fontSize = 13.sp),
                            color = fgColor,
                        )
                        Text(
                            text = subtitle as String,
                            style = MaterialTheme.typography.bodyMedium.copy(fontSize = 12.5.sp),
                            color = SenkronColors.GraphiteBody,
                        )
                    }
                }
                if (!result.natLabel.isNullOrBlank()) {
                    Text(
                        text = result.natLabel,
                        fontFamily = JetBrainsMonoFamily,
                        fontSize = 11.sp,
                        color = SenkronColors.MutedSteel,
                    )
                }
            }
        }
    }
}

@Composable
private fun BackgroundAndPermissionsCard() {
    val context = LocalContext.current
    val lifecycleOwner = LocalLifecycleOwner.current
    var refreshTick by remember { mutableIntStateOf(0) }

    DisposableEffect(lifecycleOwner) {
        val obs = LifecycleEventObserver { _, event ->
            if (event == Lifecycle.Event.ON_RESUME) {
                refreshTick++
            }
        }
        lifecycleOwner.lifecycle.addObserver(obs)
        onDispose { lifecycleOwner.lifecycle.removeObserver(obs) }
    }

    val notifLauncher = rememberLauncherForActivityResult(
        contract = ActivityResultContracts.RequestPermission(),
    ) { refreshTick++ }

    val mediaLauncher = rememberLauncherForActivityResult(
        contract = ActivityResultContracts.RequestPermission(),
    ) { refreshTick++ }

    val btPermLauncher = rememberLauncherForActivityResult(
        contract = ActivityResultContracts.RequestMultiplePermissions(),
    ) { refreshTick++ }

    var notifRequestedOnce by rememberSaveable { mutableStateOf(false) }
    var mediaRequestedOnce by rememberSaveable { mutableStateOf(false) }
    var btRequestedOnce by rememberSaveable { mutableStateOf(false) }

    val hostActivity = remember(context) {
        var ctx: Context = context
        while (ctx is ContextWrapper) {
            if (ctx is Activity) break
            ctx = ctx.baseContext
        }
        ctx as? Activity
    }
    fun openAppDetailsSettings() {
        runCatching {
            val intent = Intent(
                Settings.ACTION_APPLICATION_DETAILS_SETTINGS,
                Uri.fromParts("package", context.packageName, null),
            )
            context.startActivity(intent)
        }
    }

    val hasNotifications = remember(refreshTick) {
        if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.TIRAMISU) {
            ContextCompat.checkSelfPermission(context, Manifest.permission.POST_NOTIFICATIONS) ==
                PackageManager.PERMISSION_GRANTED
        } else {
            true
        }
    }

    val hasMediaPermission = remember(refreshTick) {
        val perm = if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.TIRAMISU) {
            Manifest.permission.READ_MEDIA_IMAGES
        } else {
            Manifest.permission.READ_EXTERNAL_STORAGE
        }
        ContextCompat.checkSelfPermission(context, perm) == PackageManager.PERMISSION_GRANTED
    }

    val isBatteryUnrestricted = remember(refreshTick) {
        val pm = context.getSystemService(Context.POWER_SERVICE) as? PowerManager
        pm?.isIgnoringBatteryOptimizations(context.packageName) ?: true
    }

    val isAccessibilityEnabled = remember(refreshTick) {
        val am = context.getSystemService(Context.ACCESSIBILITY_SERVICE) as? AccessibilityManager
        val list = am?.getEnabledAccessibilityServiceList(
            android.accessibilityservice.AccessibilityServiceInfo.FEEDBACK_ALL_MASK,
        ).orEmpty()
        list.any { it.resolveInfo?.serviceInfo?.packageName == context.packageName }
    }

    val canDrawOverlays = remember(refreshTick) {
        Settings.canDrawOverlays(context)
    }

    val canWriteSettings = remember(refreshTick) {
        Settings.System.canWrite(context)
    }

    val requiresBtRuntimePermission = Build.VERSION.SDK_INT >= Build.VERSION_CODES.S
    val hasBluetoothPermission = remember(refreshTick) {
        if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.S) {
            ContextCompat.checkSelfPermission(context, Manifest.permission.BLUETOOTH_CONNECT) ==
                PackageManager.PERMISSION_GRANTED &&
                ContextCompat.checkSelfPermission(context, Manifest.permission.BLUETOOTH_SCAN) ==
                PackageManager.PERMISSION_GRANTED
        } else {
            true
        }
    }

    val totalPerms = if (requiresBtRuntimePermission) 7 else 6
    val allPermissionsGranted = hasNotifications &&
        isBatteryUnrestricted &&
        hasMediaPermission &&
        canDrawOverlays &&
        isAccessibilityEnabled &&
        canWriteSettings &&
        hasBluetoothPermission

    var expandedWhenReady by remember { mutableStateOf(false) }

    Column(verticalArrangement = Arrangement.spacedBy(8.dp)) {
        Text(
            text = s("ARKA PLAN VE İZİNLER", "BACKGROUND & PERMISSIONS"),
            style = MaterialTheme.typography.labelMedium,
            color = SenkronColors.MutedSteel,
        )

        if (allPermissionsGranted && !expandedWhenReady) {
            Surface(
                onClick = { expandedWhenReady = true },
                color = SenkronColors.PurePaperSurface,
                shape = RoundedCornerShape(14.dp),
                border = BorderStroke(1.dp, SenkronColors.WhisperBorder),
                modifier = Modifier
                    .fillMaxWidth()
                    .heightIn(min = 48.dp),
            ) {
                Row(
                    modifier = Modifier
                        .fillMaxWidth()
                        .padding(horizontal = 14.dp, vertical = 12.dp),
                    verticalAlignment = Alignment.CenterVertically,
                    horizontalArrangement = Arrangement.SpaceBetween,
                ) {
                    Text(
                        text = s("Arka Plan İzinleri Hazır", "Background Permissions Ready"),
                        style = MaterialTheme.typography.labelLarge,
                        color = SenkronColors.CharcoalInk,
                    )
                    Surface(
                        color = SenkronColors.SyncEmeraldWash,
                        shape = RoundedCornerShape(9999.dp),
                    ) {
                        Text(
                            text = s("$totalPerms/$totalPerms Aktif · Detay", "$totalPerms/$totalPerms Active · Details"),
                            style = MaterialTheme.typography.labelSmall.copy(fontSize = 11.sp),
                            color = SenkronColors.SyncEmerald,
                            modifier = Modifier.padding(horizontal = 10.dp, vertical = 5.dp),
                        )
                    }
                }
            }
            return@Column
        }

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
                if (allPermissionsGranted) {
                    Surface(
                        onClick = { expandedWhenReady = false },
                        color = SenkronColors.RecessedStone,
                        shape = RoundedCornerShape(10.dp),
                        modifier = Modifier
                            .fillMaxWidth()
                            .heightIn(min = 44.dp),
                    ) {
                        Box(
                            contentAlignment = Alignment.Center,
                            modifier = Modifier.padding(horizontal = 12.dp, vertical = 8.dp),
                        ) {
                            Text(
                                text = s("Arka Plan İzinleri Hazır · Daralt", "Background Permissions Ready · Collapse"),
                                style = MaterialTheme.typography.labelLarge.copy(fontSize = 12.sp),
                                color = SenkronColors.CharcoalInk,
                            )
                        }
                    }
                }
                val notifPermanentlyDenied = Build.VERSION.SDK_INT >= Build.VERSION_CODES.TIRAMISU &&
                    !hasNotifications &&
                    notifRequestedOnce &&
                    hostActivity != null &&
                    !ActivityCompat.shouldShowRequestPermissionRationale(
                        hostActivity,
                        Manifest.permission.POST_NOTIFICATIONS,
                    )
                PermissionActionRow(
                    title = s("Bildirim ve Arka Plan Servisi", "Notifications & Background Service"),
                    subtitle = s(
                        "Bağlantı eşitlemeyi ve tek dokunuş pano butonunu açık tutar",
                        "Keeps sync active and the one-tap clipboard action available",
                    ),
                    granted = hasNotifications,
                    buttonLabel = if (notifPermanentlyDenied) s("Ayarlar", "Settings") else s("İzin Ver", "Allow"),
                    onClick = {
                        if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.TIRAMISU) {
                            if (notifPermanentlyDenied) {
                                openAppDetailsSettings()
                            } else {
                                notifRequestedOnce = true
                                notifLauncher.launch(Manifest.permission.POST_NOTIFICATIONS)
                            }
                        }
                    },
                )
                HorizontalDivider(thickness = 1.dp, color = SenkronColors.WhisperBorder)
                PermissionActionRow(
                    title = s("Pil Optimizasyonu Kapat", "Disable Battery Optimization"),
                    subtitle = s(
                        "Sistemin Senkron'u arka planda durdurmasını önler",
                        "Prevents the system from stopping Senkron in the background",
                    ),
                    granted = isBatteryUnrestricted,
                    buttonLabel = s("Ayarla", "Configure"),
                    onClick = {
                        runCatching {
                            val intent = Intent(Settings.ACTION_REQUEST_IGNORE_BATTERY_OPTIMIZATIONS).apply {
                                data = Uri.parse("package:${context.packageName}")
                            }
                            context.startActivity(intent)
                        }
                    },
                )
                HorizontalDivider(thickness = 1.dp, color = SenkronColors.WhisperBorder)
                val mediaPerm = if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.TIRAMISU) {
                    Manifest.permission.READ_MEDIA_IMAGES
                } else {
                    Manifest.permission.READ_EXTERNAL_STORAGE
                }
                val mediaPermanentlyDenied = !hasMediaPermission &&
                    mediaRequestedOnce &&
                    hostActivity != null &&
                    !ActivityCompat.shouldShowRequestPermissionRationale(hostActivity, mediaPerm)
                PermissionActionRow(
                    title = s("Ekran Görüntüsü Algılama", "Screenshot Detection"),
                    subtitle = s(
                        "Yeni ekran görüntülerini otomatik PC panosuna gönderir",
                        "Automatically sends new screenshots to your PC clipboard",
                    ),
                    granted = hasMediaPermission,
                    buttonLabel = if (mediaPermanentlyDenied) s("Ayarlar", "Settings") else s("İzin Ver", "Allow"),
                    onClick = {
                        if (mediaPermanentlyDenied) {
                            openAppDetailsSettings()
                        } else {
                            mediaRequestedOnce = true
                            mediaLauncher.launch(mediaPerm)
                        }
                    },
                )
                HorizontalDivider(thickness = 1.dp, color = SenkronColors.WhisperBorder)
                PermissionActionRow(
                    title = s("Arka Plan Otomatik Pano (Üstte Gösterme)", "Background Auto Clipboard (Overlay)"),
                    subtitle = s(
                        "Başka uygulamalardayken kopyalananların anında PC'ye gitmesini sağlar",
                        "Sends copied items to your PC immediately while using other apps",
                    ),
                    granted = canDrawOverlays,
                    buttonLabel = s("İzin Ver", "Allow"),
                    onClick = {
                        runCatching {
                            val intent = Intent(
                                Settings.ACTION_MANAGE_OVERLAY_PERMISSION,
                                Uri.parse("package:${context.packageName}"),
                            )
                            context.startActivity(intent)
                        }
                    },
                )
                HorizontalDivider(thickness = 1.dp, color = SenkronColors.WhisperBorder)
                PermissionActionRow(
                    title = s("Otomatik Arka Plan Pano (Erişilebilirlik)", "Auto Background Clipboard (Accessibility)"),
                    subtitle = s(
                        "Kopyalama olaylarını yakalayıp arka planda PC'ye iletir",
                        "Captures copy events and relays them to your PC in the background",
                    ),
                    granted = isAccessibilityEnabled,
                    buttonLabel = s("Ayarlar", "Settings"),
                    onClick = {
                        runCatching {
                            context.startActivity(Intent(Settings.ACTION_ACCESSIBILITY_SETTINGS))
                        }
                    },
                )
                HorizontalDivider(thickness = 1.dp, color = SenkronColors.WhisperBorder)
                PermissionActionRow(
                    title = s("Sistem Parlaklığı İzni", "System Brightness Permission"),
                    subtitle = s(
                        "Tek tuşla ekranı %5 donanım parlaklığına indirirken yayını parlak tutar",
                        "Dims the screen to 5% hardware brightness with one tap while keeping the stream bright",
                    ),
                    granted = canWriteSettings,
                    buttonLabel = s("İzin Ver", "Allow"),
                    onClick = {
                        runCatching {
                            val intent = Intent(
                                Settings.ACTION_MANAGE_WRITE_SETTINGS,
                                Uri.parse("package:${context.packageName}"),
                            )
                            context.startActivity(intent)
                        }
                    },
                )
                if (requiresBtRuntimePermission) {
                    val btPermanentlyDenied = Build.VERSION.SDK_INT >= Build.VERSION_CODES.S &&
                        !hasBluetoothPermission &&
                        btRequestedOnce &&
                        hostActivity != null &&
                        !ActivityCompat.shouldShowRequestPermissionRationale(
                            hostActivity,
                            Manifest.permission.BLUETOOTH_CONNECT,
                        )
                    HorizontalDivider(thickness = 1.dp, color = SenkronColors.WhisperBorder)
                    PermissionActionRow(
                        title = s("Bluetooth Cihaz Erişimi", "Bluetooth Device Access"),
                        subtitle = s(
                            "Wi-Fi olmadığında eşli bilgisayarınıza doğrudan Bluetooth ile bağlanır",
                            "Connects directly to your paired computer over Bluetooth when Wi-Fi is unavailable",
                        ),
                        granted = hasBluetoothPermission,
                        buttonLabel = if (btPermanentlyDenied) s("Ayarlar", "Settings") else s("İzin Ver", "Allow"),
                        onClick = {
                            if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.S) {
                                if (btPermanentlyDenied) {
                                    openAppDetailsSettings()
                                } else {
                                    btRequestedOnce = true
                                    btPermLauncher.launch(
                                        arrayOf(
                                            Manifest.permission.BLUETOOTH_CONNECT,
                                            Manifest.permission.BLUETOOTH_SCAN,
                                        ),
                                    )
                                }
                            }
                        },
                    )
                }
            }
        }
    }
}

@Composable
private fun PermissionActionRow(
    title: String,
    subtitle: String,
    granted: Boolean,
    buttonLabel: String,
    onClick: () -> Unit,
) {
    Row(
        modifier = Modifier.fillMaxWidth(),
        verticalAlignment = Alignment.CenterVertically,
        horizontalArrangement = Arrangement.SpaceBetween,
    ) {
        Column(
            modifier = Modifier
                .weight(1f)
                .padding(end = 10.dp),
            verticalArrangement = Arrangement.spacedBy(2.dp),
        ) {
            Text(
                text = title,
                style = MaterialTheme.typography.labelLarge,
                color = SenkronColors.CharcoalInk,
            )
            Text(
                text = subtitle,
                style = MaterialTheme.typography.bodyMedium.copy(fontSize = 12.sp, lineHeight = 16.sp),
                color = SenkronColors.MutedSteel,
            )
        }
        if (granted) {
            Surface(
                color = SenkronColors.SyncEmeraldWash,
                shape = RoundedCornerShape(9999.dp),
            ) {
                Text(
                    text = s("Aktif", "Active"),
                    style = MaterialTheme.typography.labelSmall.copy(fontSize = 11.sp),
                    color = SenkronColors.SyncEmerald,
                    modifier = Modifier.padding(horizontal = 10.dp, vertical = 5.dp),
                )
            }
        } else {
            Surface(
                onClick = onClick,
                color = SenkronColors.TerracottaWash,
                shape = RoundedCornerShape(8.dp),
                modifier = Modifier.heightIn(min = 44.dp),
            ) {
                Box(
                    contentAlignment = Alignment.Center,
                    modifier = Modifier.padding(horizontal = 12.dp, vertical = 10.dp),
                ) {
                    Text(
                        text = buttonLabel,
                        style = MaterialTheme.typography.labelLarge.copy(fontSize = 12.sp),
                        color = SenkronColors.BurntTerracotta,
                    )
                }
            }
        }
    }
}
