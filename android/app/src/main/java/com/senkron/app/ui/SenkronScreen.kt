package com.senkron.app.ui

import android.app.Activity
import android.content.ContextWrapper
import android.content.Intent
import android.net.Uri
import android.provider.Settings
import androidx.core.app.ActivityCompat
import androidx.activity.compose.BackHandler
import androidx.activity.compose.rememberLauncherForActivityResult
import androidx.activity.result.contract.ActivityResultContracts
import androidx.compose.animation.AnimatedVisibility
import androidx.compose.animation.animateColorAsState
import androidx.compose.animation.core.Spring
import androidx.compose.animation.core.spring
import androidx.compose.animation.core.tween
import androidx.compose.animation.fadeIn
import androidx.compose.animation.fadeOut
import androidx.compose.animation.slideInVertically
import androidx.compose.animation.slideOutVertically
import androidx.compose.foundation.BorderStroke
import androidx.compose.foundation.Canvas
import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.clickable
import androidx.compose.foundation.horizontalScroll
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.PaddingValues
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.WindowInsets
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
import androidx.compose.foundation.lazy.staggeredgrid.LazyVerticalStaggeredGrid
import androidx.compose.foundation.lazy.staggeredgrid.StaggeredGridCells
import androidx.compose.foundation.lazy.staggeredgrid.StaggeredGridItemSpan
import androidx.compose.foundation.lazy.staggeredgrid.items
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.foundation.text.BasicTextField
import androidx.compose.foundation.text.KeyboardActions
import androidx.compose.foundation.text.KeyboardOptions
import androidx.compose.foundation.verticalScroll
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.automirrored.rounded.ArrowBack
import androidx.compose.material.icons.outlined.DeleteOutline
import androidx.compose.material.icons.outlined.PushPin
import androidx.compose.material.icons.rounded.Add
import androidx.compose.material.icons.rounded.Bluetooth
import androidx.compose.material.icons.rounded.Check
import androidx.compose.material.icons.rounded.Close
import androidx.compose.material.icons.rounded.Computer
import androidx.compose.material.icons.rounded.Lan
import androidx.compose.material.icons.rounded.PushPin
import androidx.compose.material.icons.rounded.Search
import androidx.compose.material.icons.rounded.Smartphone
import androidx.compose.material3.AlertDialog
import androidx.compose.material3.Button
import androidx.compose.material3.ButtonDefaults
import androidx.compose.material3.ExperimentalMaterial3Api
import androidx.compose.material3.ExtendedFloatingActionButton
import androidx.compose.material3.FloatingActionButtonDefaults
import androidx.compose.material3.HorizontalDivider
import androidx.compose.material3.Icon
import androidx.compose.material3.IconButton
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.ModalBottomSheet
import androidx.compose.material3.OutlinedTextField
import androidx.compose.material3.OutlinedTextFieldDefaults
import androidx.compose.material3.Scaffold
import androidx.compose.material3.SnackbarHost
import androidx.compose.material3.SnackbarHostState
import androidx.compose.material3.Surface
import androidx.compose.material3.Text
import androidx.compose.material3.TextButton
import androidx.compose.material3.rememberModalBottomSheetState
import androidx.compose.runtime.Composable
import androidx.compose.runtime.DisposableEffect
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.collectAsState
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableIntStateOf
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberCoroutineScope
import androidx.compose.runtime.setValue
import kotlinx.coroutines.launch
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.focus.onFocusChanged
import androidx.compose.ui.geometry.CornerRadius
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.geometry.Size
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.SolidColor
import androidx.compose.ui.graphics.drawscope.Stroke
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.input.ImeAction
import androidx.compose.ui.text.style.TextAlign
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import androidx.lifecycle.Lifecycle
import androidx.lifecycle.LifecycleEventObserver
import androidx.lifecycle.compose.LocalLifecycleOwner
import com.senkron.app.model.ConnectionStatus
import com.senkron.app.model.DiscoveredPeer
import com.senkron.app.model.NoteCard
import com.senkron.app.model.NoteColor
import com.senkron.app.sync.BondedBtDevice
import com.senkron.app.sync.BtAvailability
import com.senkron.app.sync.ConnectionPath
import com.senkron.app.sync.PairedDevice
import com.senkron.app.ui.theme.SenkronColors
import com.senkron.app.ui.theme.SpaceGroteskFamily
import com.senkron.app.ui.theme.toPalette
import java.text.SimpleDateFormat
import java.util.Date
import java.util.Locale

@OptIn(ExperimentalMaterial3Api::class)
@Composable
fun SenkronAppScreen(viewModel: SenkronViewModel) {
    val currentRoute by viewModel.currentRoute.collectAsState()
    val notes by viewModel.filteredNotes.collectAsState()
    val allNotes by viewModel.allNotes.collectAsState()
    val clipboardItems by viewModel.clipboardItems.collectAsState()
    val autoClipboardSync by viewModel.autoClipboardSync.collectAsState()
    val fileTransfers by viewModel.fileTransfers.collectAsState()
    val autoAcceptFiles by viewModel.autoAcceptFiles.collectAsState()
    val customDownloadFolder by viewModel.customDownloadFolder.collectAsState()
    val searchQuery by viewModel.searchQuery.collectAsState()
    val pinnedOnly by viewModel.pinnedFilterOnly.collectAsState()
    val connectionStatus by viewModel.connectionStatus.collectAsState()
    val connectionPath by viewModel.connectionPath.collectAsState()
    val p2pConnecting by viewModel.p2pConnecting.collectAsState()
    val p2pStatusHint by viewModel.p2pStatusHint.collectAsState()
    val suitabilityResult by viewModel.suitabilityResult.collectAsState()
    val audioEnabled by viewModel.audioEnabled.collectAsState()
    val sessionTrusted by viewModel.sessionTrusted.collectAsState()
    val rttMs by viewModel.rttMs.collectAsState()
    val connectedPeerIp by viewModel.connectedPeerIp.collectAsState()
    val connectedPeerName by viewModel.connectedPeerName.collectAsState()
    val connectedPeerDeviceId by viewModel.connectedPeerDeviceId.collectAsState()
    val discoveredPeers by viewModel.discoveredPeers.collectAsState()
    val pairedDevices by viewModel.pairedDevices.collectAsState()
    val activePairChallenge by viewModel.activePairChallenge.collectAsState()
    val pairingNotice by viewModel.pairingNotice.collectAsState()
    val manualIp by viewModel.manualIp.collectAsState()
    val lastError by viewModel.lastError.collectAsState()
    val lastSyncAtMs by viewModel.lastSyncAtMs.collectAsState()
    val editorState by viewModel.editorState.collectAsState()
    val peerDialogOpen by viewModel.peerDialogOpen.collectAsState()
    val remoteDeletedNotice by viewModel.remoteDeletedNotice.collectAsState()
    val phoneScreenSharingActive by viewModel.phoneScreenSharingActive.collectAsState()
    val phoneScreenTelemetry by viewModel.phoneScreenTelemetry.collectAsState()
    val viewingPcScreen by viewModel.viewingPcScreen.collectAsState()
    val remoteScreenFrame by viewModel.remoteScreenFrame.collectAsState()
    val remoteScreenStatus by viewModel.remoteScreenStatus.collectAsState()
    val pendingPhoneScreenRequest by viewModel.pendingPhoneScreenRequest.collectAsState()
    val streamPreset by viewModel.streamPreset.collectAsState()
    val activePcCodec by viewModel.activePcCodec.collectAsState()
    val h264RxTelemetry by viewModel.h264RxTelemetry.collectAsState()
    val wifiLinkInfo by viewModel.wifiLinkInfo.collectAsState()
    val phoneDimmed by viewModel.phoneDimmed.collectAsState()
    val pcDimmed by viewModel.pcDimmed.collectAsState()
    val secondDisplayState by viewModel.secondDisplayState.collectAsState()
    val usbLinkState by viewModel.usbLinkState.collectAsState()
    val btConnecting by viewModel.btConnecting.collectAsState()
    val btConnectingAddress by viewModel.btConnectingAddress.collectAsState()

    val hasPendingPairChallenge = activePairChallenge != null
    var btPickerOpen by remember { mutableStateOf(false) }
    var btPickerTargetDevice by remember { mutableStateOf<PairedDevice?>(null) }

    val snackbarHostState = remember { SnackbarHostState() }
    val uiScope = rememberCoroutineScope()

    LaunchedEffect(remoteDeletedNotice) {
        val msg = remoteDeletedNotice ?: return@LaunchedEffect
        snackbarHostState.showSnackbar(msg)
        viewModel.dismissRemoteDeletedNotice()
    }

    LaunchedEffect(pairingNotice, currentRoute) {
        if (currentRoute != AppRoute.HOME) {
            val msg = pairingNotice ?: return@LaunchedEffect
            snackbarHostState.showSnackbar(msg)
            viewModel.dismissPairingNotice()
        }
    }

    BackHandler(enabled = editorState != null || currentRoute != AppRoute.HOME) {
        if (editorState != null) {
            viewModel.closeEditor()
        } else if (currentRoute != AppRoute.HOME) {
            viewModel.goHome()
        }
    }

    val pinnedNotes = remember(notes) { notes.filter { it.pinned } }
    val regularNotes = remember(notes) { notes.filter { !it.pinned } }

    val secondDisplay = secondDisplayState
    val secondDisplayActive = secondDisplay != null && secondDisplay.active

    Box(
        modifier = Modifier
            .fillMaxSize()
            .background(SenkronColors.WarmPaperCanvas),
    ) {
        if (!secondDisplayActive) {
        when (currentRoute) {
            AppRoute.HOME -> {
                SenkronHomeScreen(
                    deviceName = viewModel.deviceName,
                    noteCount = allNotes.size,
                    pinnedCount = allNotes.count { it.pinned },
                    activeTransfersCount = fileTransfers.count {
                        it.status == com.senkron.app.sync.TransferStatus.PREPARING ||
                            it.status == com.senkron.app.sync.TransferStatus.AWAITING_ACCEPTANCE ||
                            it.status == com.senkron.app.sync.TransferStatus.TRANSFERRING ||
                            it.status == com.senkron.app.sync.TransferStatus.VERIFYING
                    },
                    completedTransfersCount = fileTransfers.count {
                        it.status == com.senkron.app.sync.TransferStatus.COMPLETED
                    },
                    clipboardCount = clipboardItems.size,
                    screenSharingActive = phoneScreenSharingActive,
                    viewingPcScreen = viewingPcScreen,
                    lastSyncAtMs = lastSyncAtMs,
                    connectionStatus = connectionStatus,
                    connectionPath = connectionPath,
                    p2pConnecting = p2pConnecting,
                    p2pStatusHint = p2pStatusHint,
                    btConnecting = btConnecting,
                    hasPendingPairChallenge = hasPendingPairChallenge,
                    usbLinkState = usbLinkState,
                    lastError = lastError,
                    suitabilityResult = suitabilityResult,
                    sessionTrusted = sessionTrusted,
                    rttMs = rttMs,
                    connectedPeerIp = connectedPeerIp,
                    connectedPeerName = connectedPeerName,
                    connectedPeerDeviceId = connectedPeerDeviceId,
                    pairedDevices = pairedDevices,
                    discoveredPeers = discoveredPeers,
                    pairingNotice = pairingNotice,
                    onDismissNotice = viewModel::dismissPairingNotice,
                    onOpenNotes = viewModel::openNotesModule,
                    onOpenFiles = viewModel::openFilesModule,
                    onOpenClipboard = viewModel::openClipboardModule,
                    onOpenMedia = viewModel::openMediaModule,
                    onOpenPeerDialog = viewModel::openPeerDialog,
                    onConnectPairedDevice = viewModel::connectToPairedDevice,
                    onConnectRemoteP2p = viewModel::connectRemoteP2p,
                    onDisconnectRemoteP2p = viewModel::disconnectRemoteP2p,
                    onOpenUsbTetheringSettings = {
                        val opened = viewModel.openUsbTetheringSettings()
                        if (!opened) {
                            uiScope.launch {
                                snackbarHostState.showSnackbar(
                                    sNow("USB paylaşım ayarları açılamadı", "Could not open USB tethering settings"),
                                )
                            }
                        }
                    },
                    onOpenBluetoothPicker = { device ->
                        val savedBtAddress = device?.lastBtAddress?.trim().orEmpty()
                        val stillBonded = savedBtAddress.isNotEmpty() &&
                            viewModel.bluetoothAvailability() == BtAvailability.AVAILABLE &&
                            viewModel.listBondedBluetoothDevices().any {
                                it.address.equals(savedBtAddress, ignoreCase = true)
                            }
                        if (device != null && stillBonded) {
                            viewModel.connectBluetooth(device, savedBtAddress, device.deviceName)
                        } else {
                            btPickerTargetDevice = device
                            btPickerOpen = true
                        }
                    },
                    onDisconnectBluetooth = viewModel::disconnectBluetooth,
                    onRunSuitabilityTest = viewModel::runSuitabilityTest,
                    onUnpairDevice = viewModel::unpairDevice,
                )
            }

            AppRoute.MEDIA -> {
                MediaScreen(
                    connectionStatus = connectionStatus,
                    connectionPath = connectionPath,
                    p2pConnecting = p2pConnecting,
                    btConnecting = btConnecting,
                    hasPendingPairChallenge = hasPendingPairChallenge,
                    sessionTrusted = sessionTrusted,
                    rttMs = rttMs,
                    connectedPeerName = connectedPeerName,
                    viewingPcScreen = viewingPcScreen,
                    remoteScreenFrame = remoteScreenFrame,
                    remoteScreenStatus = remoteScreenStatus,
                    phoneScreenSharingActive = phoneScreenSharingActive,
                    phoneScreenTelemetry = phoneScreenTelemetry,
                    pendingPhoneScreenRequest = pendingPhoneScreenRequest,
                    streamPreset = streamPreset,
                    activePcCodec = activePcCodec,
                    h264RxTelemetry = h264RxTelemetry,
                    wifiLinkInfo = wifiLinkInfo,
                    phoneDimmed = phoneDimmed,
                    pcDimmed = pcDimmed,
                    audioEnabled = audioEnabled,
                    onToggleAudio = viewModel::toggleAudio,
                    onBackHome = viewModel::goHome,
                    onOpenPeerDialog = viewModel::openPeerDialog,
                    onStartPcScreen = viewModel::requestPcScreenStart,
                    onStopPcScreen = viewModel::requestPcScreenStop,
                    onAttachH264Surface = viewModel::attachPcH264Surface,
                    onDetachH264Surface = viewModel::detachPcH264Surface,
                    onRequestKeyframe = viewModel::requestRemoteKeyframe,
                    onSelectStreamPreset = viewModel::setStreamPreset,
                    onTogglePcDim = viewModel::togglePcDim,
                    onTogglePhoneDim = viewModel::togglePhoneDim,
                    onSendPcRemoteInput = viewModel::sendPcRemoteInput,
                    onStartPhoneScreenShare = viewModel::startPhoneScreenShare,
                    onStopPhoneScreenShare = viewModel::stopPhoneScreenShare,
                    onDismissPhoneRequest = { viewModel.dismissPhoneScreenRequest(rejectPeer = true) },
                    onShowMessage = { msg ->
                        uiScope.launch { snackbarHostState.showSnackbar(msg) }
                    },
                )
            }

            AppRoute.FILES -> {
                FilesScreen(
                    transfers = fileTransfers,
                    autoAccept = autoAcceptFiles,
                    customDownloadFolder = customDownloadFolder,
                    connectionStatus = connectionStatus,
                    connectionPath = connectionPath,
                    p2pConnecting = p2pConnecting,
                    btConnecting = btConnecting,
                    hasPendingPairChallenge = hasPendingPairChallenge,
                    sessionTrusted = sessionTrusted,
                    rttMs = rttMs,
                    connectedPeerName = connectedPeerName,
                    onBackHome = viewModel::goHome,
                    onOpenPeerDialog = viewModel::openPeerDialog,
                    onAutoAcceptChange = viewModel::setAutoAcceptFiles,
                    onSelectCustomFolder = viewModel::setCustomDownloadTree,
                    onResetCustomFolder = viewModel::resetCustomDownloadFolder,
                    onSendFiles = viewModel::sendFiles,
                    onAcceptTransfer = viewModel::acceptIncomingFile,
                    onRejectTransfer = viewModel::rejectIncomingFile,
                    onCancelTransfer = viewModel::cancelFileTransfer,
                    onClearCompleted = viewModel::clearCompletedFileTransfers,
                    onShowMessage = { msg ->
                        uiScope.launch { snackbarHostState.showSnackbar(msg) }
                    },
                )
            }

            AppRoute.CLIPBOARD -> {
                ClipboardScreen(
                    items = clipboardItems,
                    autoSync = autoClipboardSync,
                    connectionStatus = connectionStatus,
                    connectionPath = connectionPath,
                    p2pConnecting = p2pConnecting,
                    btConnecting = btConnecting,
                    hasPendingPairChallenge = hasPendingPairChallenge,
                    sessionTrusted = sessionTrusted,
                    rttMs = rttMs,
                    onBackHome = viewModel::goHome,
                    onOpenPeerDialog = viewModel::openPeerDialog,
                    onAutoSyncChange = viewModel::setAutoClipboardSync,
                    onReadSystemClipboard = viewModel::readSystemClipboardText,
                    onPushText = viewModel::pushClipboardText,
                    onPushImageUri = viewModel::pushClipboardImageUri,
                    onCopyItem = viewModel::copyClipboardItemToDevice,
                    onGetImageFile = viewModel::getClipboardImageFile,
                    onSaveImage = viewModel::saveClipboardImageToDownloads,
                    onTogglePin = viewModel::togglePinClipboardItem,
                    onDeleteItem = viewModel::deleteClipboardItem,
                    onShowMessage = { msg ->
                        uiScope.launch { snackbarHostState.showSnackbar(msg) }
                    },
                )
            }

            AppRoute.NOTES -> {
                Scaffold(
                    containerColor = SenkronColors.WarmPaperCanvas,
                    contentWindowInsets = WindowInsets(0, 0, 0, 0),
                    topBar = {
                        NotesModuleTopBar(
                            connectionStatus = connectionStatus,
                            connectionPath = connectionPath,
                            p2pConnecting = p2pConnecting,
                            btConnecting = btConnecting,
                            hasPendingPairChallenge = hasPendingPairChallenge,
                            sessionTrusted = sessionTrusted,
                            rttMs = rttMs,
                            onBackHome = viewModel::goHome,
                            onStatusClick = viewModel::openPeerDialog,
                            onConnectIpClick = viewModel::openPeerDialog,
                        )
                    },
                    floatingActionButton = {
                        if (editorState == null) {
                            ExtendedFloatingActionButton(
                                onClick = viewModel::openNewNote,
                                containerColor = SenkronColors.BurntTerracotta,
                                contentColor = SenkronColors.OnAccentWhite,
                                shape = RoundedCornerShape(16.dp),
                                elevation = FloatingActionButtonDefaults.elevation(
                                    defaultElevation = 2.dp,
                                    pressedElevation = 4.dp,
                                ),
                            ) {
                                Icon(
                                    imageVector = Icons.Rounded.Add,
                                    contentDescription = s("Yeni Not", "New Note"),
                                    modifier = Modifier.size(20.dp),
                                )
                                Spacer(modifier = Modifier.width(8.dp))
                                Text(
                                    text = s("Yeni Not", "New Note"),
                                    style = MaterialTheme.typography.labelLarge,
                                    fontWeight = FontWeight.SemiBold,
                                )
                            }
                        }
                    },
                ) { innerPadding ->
                    Column(
                        modifier = Modifier
                            .fillMaxSize()
                            .padding(innerPadding)
                            .navigationBarsPadding(),
                    ) {
                        SearchAndFilterHeader(
                            searchQuery = searchQuery,
                            onSearchChange = viewModel::setSearchQuery,
                            pinnedOnly = pinnedOnly,
                            onPinnedOnlyChange = viewModel::setPinnedFilterOnly,
                            totalCount = allNotes.size,
                            pinnedCount = allNotes.count { it.pinned },
                            connectedPeerName = if (sessionTrusted) connectedPeerName else null,
                            peerCount = discoveredPeers.size,
                            onPeerBadgeClick = viewModel::openPeerDialog,
                        )

                        if (notes.isEmpty()) {
                            EmptyNotesState(
                                isFiltered = searchQuery.isNotBlank() || pinnedOnly,
                                modifier = Modifier
                                    .fillMaxSize()
                                    .weight(1f),
                            )
                        } else {
                            LazyVerticalStaggeredGrid(
                                columns = StaggeredGridCells.Fixed(2),
                                modifier = Modifier
                                    .fillMaxSize()
                                    .weight(1f),
                                contentPadding = PaddingValues(
                                    start = 16.dp,
                                    end = 16.dp,
                                    top = 6.dp,
                                    bottom = 96.dp,
                                ),
                                horizontalArrangement = Arrangement.spacedBy(12.dp),
                                verticalItemSpacing = 12.dp,
                            ) {
                                if (pinnedNotes.isNotEmpty()) {
                                    item(span = StaggeredGridItemSpan.FullLine, key = "header_pinned") {
                                        SectionHeader(
                                            title = s(
                                                "SABİTLENENLER (${pinnedNotes.size})",
                                                "PINNED (${pinnedNotes.size})",
                                            ),
                                        )
                                    }
                                    items(pinnedNotes, key = { it.id }) { note ->
                                        NoteCardItem(
                                            note = note,
                                            selfDeviceId = viewModel.deviceId,
                                            peerName = connectedPeerName,
                                            onClick = { viewModel.openExistingNote(note) },
                                            onTogglePin = { viewModel.toggleCardPin(note) },
                                        )
                                    }
                                }

                                if (regularNotes.isNotEmpty()) {
                                    item(span = StaggeredGridItemSpan.FullLine, key = "header_regular") {
                                        SectionHeader(
                                            title = if (pinnedNotes.isNotEmpty()) {
                                                s(
                                                    "DİĞER NOTLAR (${regularNotes.size})",
                                                    "OTHER NOTES (${regularNotes.size})",
                                                )
                                            } else {
                                                s(
                                                    "NOTLAR (${regularNotes.size})",
                                                    "NOTES (${regularNotes.size})",
                                                )
                                            },
                                            modifier = if (pinnedNotes.isNotEmpty()) Modifier.padding(top = 6.dp) else Modifier,
                                        )
                                    }
                                    items(regularNotes, key = { it.id }) { note ->
                                        NoteCardItem(
                                            note = note,
                                            selfDeviceId = viewModel.deviceId,
                                            peerName = connectedPeerName,
                                            onClick = { viewModel.openExistingNote(note) },
                                            onTogglePin = { viewModel.toggleCardPin(note) },
                                        )
                                    }
                                }
                            }
                        }
                    }
                }
            }
        }
        }

        AnimatedVisibility(
            visible = editorState != null,
            enter = fadeIn(tween(150)) + slideInVertically(
                animationSpec = spring(stiffness = Spring.StiffnessMediumLow, dampingRatio = Spring.DampingRatioNoBouncy),
                initialOffsetY = { it / 6 },
            ),
            exit = fadeOut(tween(120)) + slideOutVertically(
                animationSpec = tween(140),
                targetOffsetY = { it / 6 },
            ),
        ) {
            editorState?.let { state ->
                NoteEditorOverlay(
                    state = state,
                    connectionStatus = connectionStatus,
                    sessionTrusted = sessionTrusted,
                    onTitleChange = viewModel::updateEditorTitle,
                    onBodyChange = viewModel::updateEditorBody,
                    onColorChange = viewModel::updateEditorColor,
                    onTogglePin = viewModel::toggleEditorPin,
                    onDelete = viewModel::deleteNoteFromEditor,
                    onClose = viewModel::closeEditor,
                )
            }
        }

        if (peerDialogOpen) {
            PeerConnectionSheet(
                deviceName = viewModel.deviceName,
                deviceId = viewModel.deviceId,
                connectionStatus = connectionStatus,
                connectionPath = connectionPath,
                p2pConnecting = p2pConnecting,
                btConnecting = btConnecting,
                sessionTrusted = sessionTrusted,
                connectedPeerIp = connectedPeerIp,
                connectedPeerName = connectedPeerName,
                rttMs = rttMs,
                manualIp = manualIp,
                lastError = lastError,
                peers = discoveredPeers,
                pairedDevices = pairedDevices,
                onDismiss = viewModel::closePeerDialog,
                onConnectPeer = viewModel::connectToPeer,
                onConnectManualIp = viewModel::connectManualIp,
                onOpenBluetoothPicker = {
                    viewModel.closePeerDialog()
                    btPickerTargetDevice = pairedDevices.firstOrNull()
                    btPickerOpen = true
                },
                onUnpairDevice = viewModel::unpairDevice,
            )
        }

        if (btPickerOpen) {
            BluetoothPickerSheet(
                checkAvailability = viewModel::bluetoothAvailability,
                listBondedDevices = viewModel::listBondedBluetoothDevices,
                requiredPermissions = viewModel.bluetoothRuntimePermissions(),
                pairedDevices = pairedDevices,
                targetPairedDevice = btPickerTargetDevice,
                btConnecting = btConnecting,
                btConnectingAddress = btConnectingAddress,
                onConnectBluetooth = { paired, btAddress, btName ->
                    viewModel.connectBluetooth(paired, btAddress, btName)
                    btPickerOpen = false
                },
                onDismiss = { btPickerOpen = false },
            )
        }

        activePairChallenge?.let { challenge ->
            PairingApprovalModal(
                challenge = challenge,
                peerIp = connectedPeerIp,
                connectionPath = connectionPath,
                btConnecting = btConnecting,
                onSelectNumber = viewModel::selectPairingNumber,
                onCancel = viewModel::cancelPairing,
            )
        }

        if (secondDisplayActive && secondDisplay != null) {
            SecondDisplayReceiverOverlay(
                isTrustedLive = connectionStatus == ConnectionStatus.CONNECTED && sessionTrusted,
                connectionPath = connectionPath,
                viewingPcScreen = viewingPcScreen,
                remoteScreenFrame = remoteScreenFrame,
                remoteScreenStatus = remoteScreenStatus,
                activePcCodec = activePcCodec,
                h264RxTelemetry = h264RxTelemetry,
                streamPreset = streamPreset,
                forceLandscape = secondDisplay.forceLandscape,
                keepScreenOn = secondDisplay.keepScreenOn,
                pcDimmed = pcDimmed,
                audioEnabled = audioEnabled,
                onToggleAudio = viewModel::toggleAudio,
                onAttachH264Surface = viewModel::attachPcH264Surface,
                onDetachH264Surface = viewModel::detachPcH264Surface,
                onRequestKeyframe = viewModel::requestRemoteKeyframe,
                onSelectStreamPreset = viewModel::setStreamPreset,
                onTogglePcDim = {
                    viewModel.togglePcDim()
                    uiScope.launch {
                        snackbarHostState.showSnackbar(
                            sNow("PC ekran karartma komutu gönderildi", "PC screen dim command sent"),
                        )
                    }
                },
                onSendPcRemoteInput = viewModel::sendPcRemoteInput,
                onExitSecondDisplay = viewModel::requestPcScreenStop,
            )
        }

        SnackbarHost(
            hostState = snackbarHostState,
            modifier = Modifier
                .align(Alignment.BottomCenter)
                .navigationBarsPadding(),
        )
    }
}

@Composable
private fun NotesModuleTopBar(
    connectionStatus: ConnectionStatus,
    connectionPath: ConnectionPath,
    p2pConnecting: Boolean,
    btConnecting: Boolean = false,
    hasPendingPairChallenge: Boolean = false,
    sessionTrusted: Boolean,
    rttMs: Long?,
    onBackHome: () -> Unit,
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
                    .padding(start = 8.dp, end = 14.dp, top = 10.dp, bottom = 10.dp),
                verticalAlignment = Alignment.CenterVertically,
                horizontalArrangement = Arrangement.SpaceBetween,
            ) {
                Row(
                    verticalAlignment = Alignment.CenterVertically,
                    horizontalArrangement = Arrangement.spacedBy(2.dp),
                    modifier = Modifier
                        .weight(1f)
                        .padding(end = 6.dp),
                ) {
                    Surface(
                        onClick = onBackHome,
                        color = SenkronColors.RecessedStone,
                        shape = RoundedCornerShape(9999.dp),
                        modifier = Modifier.heightIn(min = 44.dp),
                    ) {
                        Row(
                            modifier = Modifier.padding(horizontal = 12.dp, vertical = 10.dp),
                            verticalAlignment = Alignment.CenterVertically,
                            horizontalArrangement = Arrangement.spacedBy(4.dp),
                        ) {
                            Icon(
                                imageVector = Icons.AutoMirrored.Rounded.ArrowBack,
                                contentDescription = s("Ana Sayfa", "Home"),
                                tint = SenkronColors.CharcoalInk,
                                modifier = Modifier.size(16.dp),
                            )
                            Text(
                                text = s("Ana Sayfa", "Home"),
                                style = MaterialTheme.typography.labelLarge.copy(fontSize = 12.sp),
                                color = SenkronColors.CharcoalInk,
                                maxLines = 1,
                            )
                        }
                    }
                    Spacer(modifier = Modifier.width(6.dp))
                    Text(
                        text = s("Not Defteri", "Notes"),
                        style = MaterialTheme.typography.titleMedium.copy(fontSize = 16.sp),
                        color = SenkronColors.CharcoalInk,
                        maxLines = 1,
                        overflow = TextOverflow.Ellipsis,
                    )
                }

                Row(
                    verticalAlignment = Alignment.CenterVertically,
                    horizontalArrangement = Arrangement.spacedBy(6.dp),
                ) {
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
                        modifier = Modifier.heightIn(min = 44.dp),
                    ) {
                        Row(
                            modifier = Modifier.padding(horizontal = 11.dp, vertical = 10.dp),
                            verticalAlignment = Alignment.CenterVertically,
                            horizontalArrangement = Arrangement.spacedBy(4.dp),
                        ) {
                            Icon(
                                imageVector = Icons.Rounded.Lan,
                                contentDescription = s("IP ile Bağlan", "Connect via IP"),
                                tint = SenkronColors.CharcoalInk,
                                modifier = Modifier.size(14.dp),
                            )
                            Text(
                                text = "IP",
                                style = MaterialTheme.typography.labelLarge.copy(fontSize = 11.5.sp),
                                color = SenkronColors.CharcoalInk,
                                maxLines = 1,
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
private fun SearchAndFilterHeader(
    searchQuery: String,
    onSearchChange: (String) -> Unit,
    pinnedOnly: Boolean,
    onPinnedOnlyChange: (Boolean) -> Unit,
    totalCount: Int,
    pinnedCount: Int,
    connectedPeerName: String?,
    peerCount: Int,
    onPeerBadgeClick: () -> Unit,
) {
    var searchFocused by remember { mutableStateOf(false) }

    Column(
        modifier = Modifier
            .fillMaxWidth()
            .padding(horizontal = 16.dp, vertical = 12.dp),
        verticalArrangement = Arrangement.spacedBy(10.dp),
    ) {
        Surface(
            color = SenkronColors.RecessedStone,
            shape = RoundedCornerShape(9999.dp),
            border = BorderStroke(
                width = 1.dp,
                color = if (searchFocused) SenkronColors.BurntTerracotta else Color.Transparent,
            ),
            modifier = Modifier.fillMaxWidth(),
        ) {
            Row(
                modifier = Modifier
                    .fillMaxWidth()
                    .padding(horizontal = 14.dp, vertical = 10.dp),
                verticalAlignment = Alignment.CenterVertically,
                horizontalArrangement = Arrangement.spacedBy(8.dp),
            ) {
                Icon(
                    imageVector = Icons.Rounded.Search,
                    contentDescription = null,
                    tint = SenkronColors.MutedSteel,
                    modifier = Modifier.size(18.dp),
                )
                Box(modifier = Modifier.weight(1f)) {
                    if (searchQuery.isEmpty()) {
                        Text(
                            text = s("Notlarda ara...", "Search notes..."),
                            style = MaterialTheme.typography.bodyMedium,
                            color = SenkronColors.MutedSteel,
                        )
                    }
                    BasicTextField(
                        value = searchQuery,
                        onValueChange = onSearchChange,
                        singleLine = true,
                        textStyle = MaterialTheme.typography.bodyMedium.copy(
                            color = SenkronColors.CharcoalInk,
                        ),
                        cursorBrush = SolidColor(SenkronColors.BurntTerracotta),
                        modifier = Modifier
                            .fillMaxWidth()
                            .onFocusChanged { searchFocused = it.isFocused },
                    )
                }
                if (searchQuery.isNotEmpty()) {
                    Icon(
                        imageVector = Icons.Rounded.Close,
                        contentDescription = s("Temizle", "Clear"),
                        tint = SenkronColors.MutedSteel,
                        modifier = Modifier
                            .size(18.dp)
                            .clickable { onSearchChange("") },
                    )
                }
            }
        }

        Row(
            modifier = Modifier
                .fillMaxWidth()
                .horizontalScroll(rememberScrollState()),
            horizontalArrangement = Arrangement.spacedBy(8.dp),
            verticalAlignment = Alignment.CenterVertically,
        ) {
            FilterPill(
                label = s("Tüm Notlar ($totalCount)", "All Notes ($totalCount)"),
                selected = !pinnedOnly,
                onClick = { onPinnedOnlyChange(false) },
            )
            FilterPill(
                label = s("Sabitlenenler ($pinnedCount)", "Pinned ($pinnedCount)"),
                selected = pinnedOnly,
                onClick = { onPinnedOnlyChange(true) },
            )
            if (connectedPeerName != null || peerCount > 0) {
                Surface(
                    onClick = onPeerBadgeClick,
                    color = SenkronColors.PurePaperSurface,
                    shape = RoundedCornerShape(9999.dp),
                    border = BorderStroke(1.dp, SenkronColors.WhisperBorder),
                ) {
                    Row(
                        modifier = Modifier.padding(horizontal = 12.dp, vertical = 7.dp),
                        verticalAlignment = Alignment.CenterVertically,
                        horizontalArrangement = Arrangement.spacedBy(6.dp),
                    ) {
                        Icon(
                            imageVector = Icons.Rounded.Computer,
                            contentDescription = null,
                            tint = SenkronColors.MutedSteel,
                            modifier = Modifier.size(14.dp),
                        )
                        Text(
                            text = connectedPeerName ?: s("$peerCount cihaz", "$peerCount devices"),
                            style = MaterialTheme.typography.labelLarge.copy(fontSize = 12.sp),
                            color = SenkronColors.GraphiteBody,
                            maxLines = 1,
                        )
                    }
                }
            }
        }
    }
}

@Composable
private fun FilterPill(
    label: String,
    selected: Boolean,
    onClick: () -> Unit,
) {
    Surface(
        onClick = onClick,
        color = if (selected) SenkronColors.CharcoalInk else SenkronColors.RecessedStone,
        shape = RoundedCornerShape(9999.dp),
    ) {
        Text(
            text = label,
            style = MaterialTheme.typography.labelLarge,
            color = if (selected) SenkronColors.OnInvertedInk else SenkronColors.GraphiteBody,
            modifier = Modifier.padding(horizontal = 14.dp, vertical = 8.dp),
            maxLines = 1,
        )
    }
}

@Composable
private fun SectionHeader(
    title: String,
    modifier: Modifier = Modifier,
) {
    Text(
        text = title,
        style = MaterialTheme.typography.labelMedium,
        color = SenkronColors.MutedSteel,
        modifier = modifier.padding(bottom = 2.dp),
    )
}

@Composable
private fun NoteColor.localizedLabel(): String = when (this) {
    NoteColor.DEFAULT -> s("Varsayılan", "Default")
    NoteColor.SAND -> s("Kum", "Sand")
    NoteColor.SAGE -> s("Adaçayı", "Sage")
    NoteColor.SLATE -> s("Kayrak", "Slate")
    NoteColor.AMBER -> s("Kehribar", "Amber")
    NoteColor.ROSE -> s("Gül", "Rose")
}

@Composable
private fun NoteCardItem(
    note: NoteCard,
    selfDeviceId: String,
    peerName: String?,
    onClick: () -> Unit,
    onTogglePin: () -> Unit,
) {
    val palette = note.color.toPalette()
    val timeText = remember(note.updatedAt) {
        SimpleDateFormat("HH:mm", Locale.ROOT).format(Date(note.updatedAt))
    }

    Surface(
        onClick = onClick,
        color = palette.fill,
        shape = RoundedCornerShape(16.dp),
        border = BorderStroke(1.dp, palette.border),
        shadowElevation = 1.dp,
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
                Row(
                    verticalAlignment = Alignment.CenterVertically,
                    horizontalArrangement = Arrangement.spacedBy(6.dp),
                ) {
                    Box(
                        modifier = Modifier
                            .size(8.dp)
                            .clip(CircleShape)
                            .background(palette.swatch)
                            .border(1.dp, palette.swatchRing, CircleShape),
                    )
                    Text(
                        text = note.color.localizedLabel(),
                        style = MaterialTheme.typography.labelSmall.copy(fontSize = 10.5.sp),
                        color = SenkronColors.MutedSteel,
                    )
                }
                Box(
                    modifier = Modifier
                        .size(28.dp)
                        .clip(CircleShape)
                        .clickable(onClick = onTogglePin),
                    contentAlignment = Alignment.Center,
                ) {
                    Icon(
                        imageVector = if (note.pinned) Icons.Rounded.PushPin else Icons.Outlined.PushPin,
                        contentDescription = if (note.pinned) {
                            s("Sabitlemeyi kaldır", "Unpin")
                        } else {
                            s("Sabitle", "Pin")
                        },
                        tint = if (note.pinned) SenkronColors.BurntTerracotta else SenkronColors.MutedSteel.copy(alpha = 0.55f),
                        modifier = Modifier.size(15.dp),
                    )
                }
            }

            if (note.title.isNotBlank()) {
                Text(
                    text = note.title,
                    style = MaterialTheme.typography.titleMedium,
                    color = SenkronColors.CharcoalInk,
                    maxLines = 2,
                    overflow = TextOverflow.Ellipsis,
                )
            }

            if (note.body.isNotBlank()) {
                Text(
                    text = note.body,
                    style = MaterialTheme.typography.bodyMedium.copy(fontSize = 13.5.sp),
                    color = SenkronColors.GraphiteBody,
                    maxLines = 6,
                    overflow = TextOverflow.Ellipsis,
                )
            } else if (note.title.isBlank()) {
                Text(
                    text = s("Boş not", "Empty note"),
                    style = MaterialTheme.typography.bodyMedium.copy(fontSize = 13.5.sp),
                    color = SenkronColors.MutedSteel,
                )
            }

            Row(
                modifier = Modifier
                    .fillMaxWidth()
                    .padding(top = 2.dp),
                horizontalArrangement = Arrangement.SpaceBetween,
                verticalAlignment = Alignment.CenterVertically,
            ) {
                Text(
                    text = timeText,
                    style = MaterialTheme.typography.labelSmall,
                    color = SenkronColors.MutedSteel,
                )
                val isLocal = note.updatedBy == selfDeviceId
                Surface(
                    color = SenkronColors.RecessedStone.copy(alpha = 0.75f),
                    shape = RoundedCornerShape(6.dp),
                ) {
                    Row(
                        modifier = Modifier.padding(horizontal = 6.dp, vertical = 2.dp),
                        verticalAlignment = Alignment.CenterVertically,
                        horizontalArrangement = Arrangement.spacedBy(3.dp),
                    ) {
                        Icon(
                            imageVector = if (isLocal) Icons.Rounded.Smartphone else Icons.Rounded.Computer,
                            contentDescription = null,
                            tint = SenkronColors.MutedSteel,
                            modifier = Modifier.size(10.dp),
                        )
                        Text(
                            text = if (isLocal) s("Yerel", "Local") else (peerName ?: s("Masaüstü", "Desktop")),
                            style = MaterialTheme.typography.labelSmall.copy(fontSize = 10.sp),
                            color = SenkronColors.GraphiteBody,
                            maxLines = 1,
                            overflow = TextOverflow.Ellipsis,
                        )
                    }
                }
            }
        }
    }
}

@Composable
private fun EmptyNotesState(
    isFiltered: Boolean,
    modifier: Modifier = Modifier,
) {
    val focusedBorderColor = SenkronColors.FocusedStoneBorder
    val accentLineColor = SenkronColors.BurntTerracotta.copy(alpha = 0.7f)
    Column(
        modifier = modifier.padding(horizontal = 36.dp),
        horizontalAlignment = Alignment.CenterHorizontally,
        verticalArrangement = Arrangement.Center,
    ) {
        Canvas(modifier = Modifier.size(64.dp)) {
            val w = size.width
            val h = size.height
            drawRoundRect(
                color = focusedBorderColor,
                topLeft = Offset(w * 0.16f, h * 0.12f),
                size = Size(w * 0.68f, h * 0.76f),
                cornerRadius = CornerRadius(w * 0.12f, w * 0.12f),
                style = Stroke(width = 3f),
            )
            drawLine(
                color = accentLineColor,
                start = Offset(w * 0.30f, h * 0.34f),
                end = Offset(w * 0.70f, h * 0.34f),
                strokeWidth = 3f,
            )
            drawLine(
                color = focusedBorderColor,
                start = Offset(w * 0.30f, h * 0.50f),
                end = Offset(w * 0.66f, h * 0.50f),
                strokeWidth = 3f,
            )
            drawLine(
                color = focusedBorderColor,
                start = Offset(w * 0.30f, h * 0.66f),
                end = Offset(w * 0.54f, h * 0.66f),
                strokeWidth = 3f,
            )
        }
        Spacer(modifier = Modifier.height(16.dp))
        Text(
            text = if (isFiltered) {
                s("Eşleşen not bulunamadı", "No matching notes found")
            } else {
                s("Henüz not yok", "No notes yet")
            },
            style = MaterialTheme.typography.titleMedium.copy(fontSize = 17.sp),
            color = SenkronColors.CharcoalInk,
            textAlign = TextAlign.Center,
        )
        Spacer(modifier = Modifier.height(6.dp))
        Text(
            text = if (isFiltered) {
                s(
                    "Arama terimini temizleyin veya farklı bir filtre seçin.",
                    "Clear the search term or choose a different filter.",
                )
            } else {
                s(
                    "İlk notunuzu oluşturun, bağlı cihazlarınıza anında yansısın.",
                    "Create your first note and it will sync instantly to your connected devices.",
                )
            },
            style = MaterialTheme.typography.bodyMedium,
            color = SenkronColors.MutedSteel,
            textAlign = TextAlign.Center,
        )
    }
}

@Composable
private fun NoteEditorOverlay(
    state: EditorState,
    connectionStatus: ConnectionStatus,
    sessionTrusted: Boolean,
    onTitleChange: (String) -> Unit,
    onBodyChange: (String) -> Unit,
    onColorChange: (NoteColor) -> Unit,
    onTogglePin: () -> Unit,
    onDelete: () -> Unit,
    onClose: () -> Unit,
) {
    val palette = state.color.toPalette()
    val animatedBg by animateColorAsState(targetValue = palette.fill, label = "editor_bg")
    var confirmDelete by remember { mutableStateOf(false) }

    Surface(
        color = animatedBg,
        modifier = Modifier
            .fillMaxSize()
            .statusBarsPadding()
            .navigationBarsPadding()
            .imePadding(),
    ) {
        Column(modifier = Modifier.fillMaxSize()) {
            Row(
                modifier = Modifier
                    .fillMaxWidth()
                    .padding(horizontal = 8.dp, vertical = 8.dp),
                verticalAlignment = Alignment.CenterVertically,
                horizontalArrangement = Arrangement.SpaceBetween,
            ) {
                IconButton(onClick = onClose) {
                    Icon(
                        imageVector = Icons.AutoMirrored.Rounded.ArrowBack,
                        contentDescription = s("Geri", "Back"),
                        tint = SenkronColors.CharcoalInk,
                    )
                }

                val syncedLive = connectionStatus == ConnectionStatus.CONNECTED && sessionTrusted && !state.isNewUnsaved
                Surface(
                    color = if (syncedLive) SenkronColors.SyncEmeraldWash else SenkronColors.RecessedStone,
                    shape = RoundedCornerShape(9999.dp),
                ) {
                    Row(
                        modifier = Modifier.padding(horizontal = 10.dp, vertical = 5.dp),
                        verticalAlignment = Alignment.CenterVertically,
                        horizontalArrangement = Arrangement.spacedBy(5.dp),
                    ) {
                        Box(
                            modifier = Modifier
                                .size(6.dp)
                                .clip(CircleShape)
                                .background(
                                    if (syncedLive) SenkronColors.SyncEmerald else SenkronColors.MutedSteel,
                                ),
                        )
                        Text(
                            text = if (syncedLive) {
                                s("Anlık Eşitlendi", "Synced Live")
                            } else {
                                s("Yerel Kayıt", "Saved Locally")
                            },
                            style = MaterialTheme.typography.labelLarge.copy(fontSize = 11.5.sp),
                            color = if (syncedLive) SenkronColors.SyncEmerald else SenkronColors.MutedSteel,
                        )
                    }
                }

                Row(verticalAlignment = Alignment.CenterVertically) {
                    IconButton(onClick = onTogglePin) {
                        Icon(
                            imageVector = if (state.pinned) Icons.Rounded.PushPin else Icons.Outlined.PushPin,
                            contentDescription = if (state.pinned) {
                                s("Sabitlemeyi kaldır", "Unpin")
                            } else {
                                s("Sabitle", "Pin")
                            },
                            tint = if (state.pinned) SenkronColors.BurntTerracotta else SenkronColors.GraphiteBody,
                        )
                    }
                    IconButton(onClick = { confirmDelete = true }) {
                        Icon(
                            imageVector = Icons.Outlined.DeleteOutline,
                            contentDescription = s("Notu Sil", "Delete Note"),
                            tint = SenkronColors.CrimsonDelete,
                        )
                    }
                }
            }

            HorizontalDivider(thickness = 1.dp, color = palette.border)

            Column(
                modifier = Modifier
                    .weight(1f)
                    .verticalScroll(rememberScrollState())
                    .padding(horizontal = 20.dp, vertical = 18.dp),
                verticalArrangement = Arrangement.spacedBy(12.dp),
            ) {
                Box(modifier = Modifier.fillMaxWidth()) {
                    if (state.title.isEmpty()) {
                        Text(
                            text = s("Başlık...", "Title..."),
                            style = MaterialTheme.typography.titleLarge,
                            color = SenkronColors.MutedSteel.copy(alpha = 0.65f),
                        )
                    }
                    BasicTextField(
                        value = state.title,
                        onValueChange = onTitleChange,
                        textStyle = MaterialTheme.typography.titleLarge.copy(
                            color = SenkronColors.CharcoalInk,
                        ),
                        cursorBrush = SolidColor(SenkronColors.BurntTerracotta),
                        modifier = Modifier.fillMaxWidth(),
                    )
                }

                Box(
                    modifier = Modifier
                        .fillMaxWidth()
                        .height(380.dp),
                ) {
                    if (state.body.isEmpty()) {
                        Text(
                            text = s("Notunuzu yazmaya başlayın...", "Start typing your note..."),
                            style = MaterialTheme.typography.bodyLarge,
                            color = SenkronColors.MutedSteel.copy(alpha = 0.65f),
                        )
                    }
                    BasicTextField(
                        value = state.body,
                        onValueChange = onBodyChange,
                        textStyle = MaterialTheme.typography.bodyLarge.copy(
                            color = SenkronColors.GraphiteBody,
                        ),
                        cursorBrush = SolidColor(SenkronColors.BurntTerracotta),
                        modifier = Modifier.fillMaxSize(),
                    )
                }
            }

            HorizontalDivider(thickness = 1.dp, color = palette.border)

            Row(
                modifier = Modifier
                    .fillMaxWidth()
                    .background(animatedBg)
                    .padding(horizontal = 16.dp, vertical = 10.dp),
                horizontalArrangement = Arrangement.SpaceBetween,
                verticalAlignment = Alignment.CenterVertically,
            ) {
                Row(
                    horizontalArrangement = Arrangement.spacedBy(8.dp),
                    verticalAlignment = Alignment.CenterVertically,
                ) {
                    NoteColor.entries.forEach { colorOption ->
                        val optionPalette = colorOption.toPalette()
                        val selected = state.color == colorOption
                        Box(
                            modifier = Modifier
                                .size(38.dp)
                                .clip(CircleShape)
                                .border(
                                    width = if (selected) 2.dp else 1.dp,
                                    color = if (selected) SenkronColors.BurntTerracotta else optionPalette.swatchRing,
                                    shape = CircleShape,
                                )
                                .padding(3.dp)
                                .clip(CircleShape)
                                .background(optionPalette.swatch)
                                .clickable { onColorChange(colorOption) },
                            contentAlignment = Alignment.Center,
                        ) {
                            if (selected) {
                                Icon(
                                    imageVector = Icons.Rounded.Check,
                                    contentDescription = colorOption.localizedLabel(),
                                    tint = SenkronColors.BurntTerracotta,
                                    modifier = Modifier.size(16.dp),
                                )
                            }
                        }
                    }
                }

                Text(
                    text = state.color.localizedLabel(),
                    style = MaterialTheme.typography.labelSmall,
                    color = SenkronColors.MutedSteel,
                )
            }
        }
    }

    if (confirmDelete) {
        AlertDialog(
            onDismissRequest = { confirmDelete = false },
            containerColor = SenkronColors.PurePaperSurface,
            title = {
                Text(
                    text = s("Notu Sil", "Delete Note"),
                    style = MaterialTheme.typography.titleMedium.copy(fontSize = 18.sp),
                    color = SenkronColors.CharcoalInk,
                )
            },
            text = {
                Text(
                    text = s(
                        "Bu not tüm bağlı cihazlardan kalıcı olarak kaldırılacak.",
                        "This note will be permanently removed from all connected devices.",
                    ),
                    style = MaterialTheme.typography.bodyMedium,
                    color = SenkronColors.GraphiteBody,
                )
            },
            confirmButton = {
                Button(
                    onClick = {
                        confirmDelete = false
                        onDelete()
                    },
                    colors = ButtonDefaults.buttonColors(
                        containerColor = SenkronColors.CrimsonDelete,
                        contentColor = SenkronColors.OnAccentWhite,
                    ),
                ) {
                    Text(s("Notu Sil", "Delete Note"))
                }
            },
            dismissButton = {
                TextButton(onClick = { confirmDelete = false }) {
                    Text(s("Vazgeç", "Cancel"), color = SenkronColors.GraphiteBody)
                }
            },
        )
    }
}

@OptIn(ExperimentalMaterial3Api::class)
@Composable
private fun PeerConnectionSheet(
    deviceName: String,
    deviceId: String,
    connectionStatus: ConnectionStatus,
    connectionPath: ConnectionPath = ConnectionPath.SEARCHING,
    p2pConnecting: Boolean = false,
    btConnecting: Boolean = false,
    sessionTrusted: Boolean,
    connectedPeerIp: String?,
    connectedPeerName: String?,
    rttMs: Long?,
    manualIp: String?,
    lastError: String?,
    peers: List<DiscoveredPeer>,
    pairedDevices: List<PairedDevice>,
    onDismiss: () -> Unit,
    onConnectPeer: (DiscoveredPeer) -> Unit,
    onConnectManualIp: (String) -> Unit,
    onOpenBluetoothPicker: () -> Unit = {},
    onUnpairDevice: (String) -> Unit,
) {
    val sheetState = rememberModalBottomSheetState(skipPartiallyExpanded = true)
    var ipInput by remember(manualIp) { mutableStateOf(manualIp ?: "") }
    val activePathLabel = when (connectionPath) {
        ConnectionPath.USB -> s("USB Kablolu", "USB Wired")
        ConnectionPath.LAN -> s("Ev Wi-Fi", "Home Wi-Fi")
        ConnectionPath.P2P -> s("Uzaktan P2P", "Remote P2P")
        ConnectionPath.BLUETOOTH -> "Bluetooth"
        ConnectionPath.SEARCHING -> s("Bağlantı", "Connection")
    }

    ModalBottomSheet(
        onDismissRequest = onDismiss,
        sheetState = sheetState,
        containerColor = SenkronColors.PurePaperSurface,
    ) {
        Column(
            modifier = Modifier
                .fillMaxWidth()
                .verticalScroll(rememberScrollState())
                .padding(horizontal = 20.dp)
                .padding(bottom = 28.dp),
            verticalArrangement = Arrangement.spacedBy(14.dp),
        ) {
            Text(
                text = s("Bağlantı ve Eşleştirme", "Connection & Pairing"),
                style = MaterialTheme.typography.titleLarge.copy(fontSize = 19.sp),
                color = SenkronColors.CharcoalInk,
            )

            Surface(
                color = SenkronColors.RecessedStone,
                shape = RoundedCornerShape(12.dp),
                modifier = Modifier.fillMaxWidth(),
            ) {
                Column(
                    modifier = Modifier.padding(12.dp),
                    verticalArrangement = Arrangement.spacedBy(4.dp),
                ) {
                    Text(
                        text = s("Bu Cihaz: $deviceName", "This Device: $deviceName"),
                        style = MaterialTheme.typography.labelLarge,
                        color = SenkronColors.CharcoalInk,
                    )
                    Text(
                        text = when {
                            connectionStatus == ConnectionStatus.CONNECTED && sessionTrusted -> {
                                val rttPart = if (rttMs != null) " · $rttMs ms" else ""
                                val peerLabel = connectedPeerName ?: s("Masaüstü", "Desktop")
                                s(
                                    "Bağlı ($activePathLabel): $peerLabel$rttPart",
                                    "Connected ($activePathLabel): $peerLabel$rttPart",
                                )
                            }
                            btConnecting -> s("Bluetooth bağlantısı kuruluyor...", "Connecting via Bluetooth...")
                            p2pConnecting -> s("Uzaktan P2P bağlantısı kuruluyor...", "Connecting via Remote P2P...")
                            connectionStatus == ConnectionStatus.CONNECTING ->
                                s("Onay/Bağlantı bekleniyor...", "Waiting for approval/connection...")
                            else ->
                                s(
                                    "USB, Ev Wi-Fi veya Bluetooth üzerinden bilgisayarınız aranıyor",
                                    "Searching for your computer over USB, Home Wi-Fi, or Bluetooth",
                                )
                        },
                        style = MaterialTheme.typography.bodyMedium.copy(fontSize = 12.5.sp),
                        color = SenkronColors.GraphiteBody,
                    )
                    Text(
                        text = s("Kimlik: ${deviceId.take(8)}", "ID: ${deviceId.take(8)}"),
                        style = MaterialTheme.typography.labelSmall,
                        color = SenkronColors.MutedSteel,
                    )
                }
            }

            if (!lastError.isNullOrBlank() && connectionStatus != ConnectionStatus.CONNECTED) {
                Text(
                    text = s("Son durum: $lastError", "Last status: $lastError"),
                    style = MaterialTheme.typography.bodyMedium.copy(fontSize = 12.5.sp),
                    color = SenkronColors.CrimsonDelete,
                )
            }

            if (pairedDevices.isNotEmpty()) {
                Text(
                    text = s("EŞLEŞMİŞ CİHAZLAR", "PAIRED DEVICES"),
                    style = MaterialTheme.typography.labelMedium,
                    color = SenkronColors.MutedSteel,
                )
                Column(verticalArrangement = Arrangement.spacedBy(8.dp)) {
                    pairedDevices.forEach { dev ->
                        Surface(
                            color = SenkronColors.WarmPaperCanvas,
                            shape = RoundedCornerShape(12.dp),
                            border = BorderStroke(1.dp, SenkronColors.WhisperBorder),
                            modifier = Modifier.fillMaxWidth(),
                        ) {
                            Row(
                                modifier = Modifier.padding(12.dp),
                                verticalAlignment = Alignment.CenterVertically,
                                horizontalArrangement = Arrangement.SpaceBetween,
                            ) {
                                Column(modifier = Modifier.weight(1f)) {
                                    Text(
                                        text = dev.deviceName,
                                        style = MaterialTheme.typography.labelLarge,
                                        color = SenkronColors.CharcoalInk,
                                    )
                                    Text(
                                        text = if (dev.lastIp.isNotBlank()) dev.lastIp else s("Güvenilir cihaz", "Trusted device"),
                                        style = MaterialTheme.typography.labelSmall,
                                        color = SenkronColors.MutedSteel,
                                    )
                                }
                                TextButton(onClick = { onUnpairDevice(dev.deviceId) }) {
                                    Text(
                                        text = s("Eşleşmeyi Kaldır", "Unpair"),
                                        style = MaterialTheme.typography.labelLarge,
                                        color = SenkronColors.CrimsonDelete,
                                    )
                                }
                            }
                        }
                    }
                }
            }

            Text(
                text = s("AĞDA BULUNAN CİHAZLAR", "DISCOVERED ON NETWORK"),
                style = MaterialTheme.typography.labelMedium,
                color = SenkronColors.MutedSteel,
            )

            if (peers.isEmpty()) {
                Surface(
                    color = SenkronColors.WarmPaperCanvas,
                    shape = RoundedCornerShape(12.dp),
                    border = BorderStroke(1.dp, SenkronColors.WhisperBorder),
                    modifier = Modifier.fillMaxWidth(),
                ) {
                    Text(
                        text = s(
                            "Henüz otomatik cihaz bulunamadı. Aşağıdan masaüstü IP adresini doğrudan girebilirsiniz.",
                            "No devices found automatically yet. You can enter your desktop IP address directly below.",
                        ),
                        style = MaterialTheme.typography.bodyMedium.copy(fontSize = 13.sp),
                        color = SenkronColors.MutedSteel,
                        modifier = Modifier.padding(14.dp),
                    )
                }
            } else {
                Column(verticalArrangement = Arrangement.spacedBy(8.dp)) {
                    peers.forEach { peer ->
                        Surface(
                            onClick = { onConnectPeer(peer) },
                            color = SenkronColors.WarmPaperCanvas,
                            shape = RoundedCornerShape(12.dp),
                            border = BorderStroke(1.dp, SenkronColors.WhisperBorder),
                            modifier = Modifier.fillMaxWidth(),
                        ) {
                            Row(
                                modifier = Modifier.padding(12.dp),
                                verticalAlignment = Alignment.CenterVertically,
                                horizontalArrangement = Arrangement.SpaceBetween,
                            ) {
                                Row(
                                    verticalAlignment = Alignment.CenterVertically,
                                    horizontalArrangement = Arrangement.spacedBy(10.dp),
                                ) {
                                    Icon(
                                        imageVector = if (peer.platform == "windows") {
                                            Icons.Rounded.Computer
                                        } else {
                                            Icons.Rounded.Smartphone
                                        },
                                        contentDescription = null,
                                        tint = SenkronColors.CharcoalInk,
                                        modifier = Modifier.size(20.dp),
                                    )
                                    Column {
                                        Text(
                                            text = peer.deviceName,
                                            style = MaterialTheme.typography.labelLarge,
                                            color = SenkronColors.CharcoalInk,
                                        )
                                        Text(
                                            text = s(
                                                "${peer.ip}:${peer.wsPort} · ${peer.noteCount} not",
                                                "${peer.ip}:${peer.wsPort} · ${peer.noteCount} notes",
                                            ),
                                            style = MaterialTheme.typography.labelSmall,
                                            color = SenkronColors.MutedSteel,
                                        )
                                    }
                                }
                                Text(
                                    text = s("Bağlan", "Connect"),
                                    style = MaterialTheme.typography.labelLarge,
                                    color = SenkronColors.BurntTerracotta,
                                )
                            }
                        }
                    }
                }
            }

            Surface(
                onClick = onOpenBluetoothPicker,
                color = SenkronColors.SlateWash,
                shape = RoundedCornerShape(12.dp),
                border = BorderStroke(1.dp, SenkronColors.SlateBorder),
                modifier = Modifier
                    .fillMaxWidth()
                    .heightIn(min = 52.dp),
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
                        horizontalArrangement = Arrangement.spacedBy(10.dp),
                        modifier = Modifier.weight(1f),
                    ) {
                        Icon(
                            imageVector = Icons.Rounded.Bluetooth,
                            contentDescription = null,
                            tint = SenkronColors.SlateInk,
                            modifier = Modifier.size(20.dp),
                        )
                        Column(verticalArrangement = Arrangement.spacedBy(2.dp)) {
                            Text(
                                text = s("Bluetooth ile Bağlan", "Connect via Bluetooth"),
                                style = MaterialTheme.typography.labelLarge,
                                color = SenkronColors.SlateInk,
                            )
                            Text(
                                text = s(
                                    "Wi-Fi veya internet olmadan eşli bilgisayara bağlan",
                                    "Connect to your paired computer without Wi-Fi or internet",
                                ),
                                style = MaterialTheme.typography.bodyMedium.copy(fontSize = 12.sp),
                                color = SenkronColors.GraphiteBody,
                            )
                        }
                    }
                    Text(
                        text = s("Seç", "Select"),
                        style = MaterialTheme.typography.labelLarge.copy(fontSize = 12.5.sp),
                        color = SenkronColors.SlateInk,
                    )
                }
            }

            Text(
                text = s("IP İLE BAĞLAN", "CONNECT BY IP"),
                style = MaterialTheme.typography.labelMedium,
                color = SenkronColors.MutedSteel,
            )

            Row(
                modifier = Modifier.fillMaxWidth(),
                verticalAlignment = Alignment.CenterVertically,
                horizontalArrangement = Arrangement.spacedBy(8.dp),
            ) {
                OutlinedTextField(
                    value = ipInput,
                    onValueChange = { ipInput = it },
                    placeholder = {
                        Text(
                            text = s("Örn: 192.168.1.110", "e.g. 192.168.1.110"),
                            style = MaterialTheme.typography.bodyMedium,
                            color = SenkronColors.MutedSteel,
                        )
                    },
                    singleLine = true,
                    textStyle = MaterialTheme.typography.labelSmall.copy(
                        fontSize = 14.sp,
                        color = SenkronColors.CharcoalInk,
                    ),
                    keyboardOptions = KeyboardOptions(imeAction = ImeAction.Done),
                    keyboardActions = KeyboardActions(
                        onDone = {
                            if (ipInput.isNotBlank()) onConnectManualIp(ipInput)
                        },
                    ),
                    colors = OutlinedTextFieldDefaults.colors(
                        focusedBorderColor = SenkronColors.BurntTerracotta,
                        unfocusedBorderColor = SenkronColors.WhisperBorder,
                        focusedContainerColor = SenkronColors.WarmPaperCanvas,
                        unfocusedContainerColor = SenkronColors.WarmPaperCanvas,
                    ),
                    shape = RoundedCornerShape(10.dp),
                    modifier = Modifier.weight(1f),
                )

                Button(
                    onClick = { onConnectManualIp(ipInput) },
                    enabled = ipInput.isNotBlank(),
                    colors = ButtonDefaults.buttonColors(
                        containerColor = SenkronColors.BurntTerracotta,
                        contentColor = SenkronColors.OnAccentWhite,
                    ),
                    shape = RoundedCornerShape(10.dp),
                    modifier = Modifier.height(52.dp),
                ) {
                    Text(
                        text = s("Bağlan", "Connect"),
                        style = MaterialTheme.typography.labelLarge,
                    )
                }
            }
        }
    }
}

@OptIn(ExperimentalMaterial3Api::class)
@Composable
private fun BluetoothPickerSheet(
    checkAvailability: () -> BtAvailability,
    listBondedDevices: () -> List<BondedBtDevice>,
    requiredPermissions: Array<String>,
    pairedDevices: List<PairedDevice>,
    targetPairedDevice: PairedDevice?,
    btConnecting: Boolean,
    btConnectingAddress: String?,
    onConnectBluetooth: (PairedDevice?, String, String) -> Unit,
    onDismiss: () -> Unit,
) {
    val context = LocalContext.current
    val lifecycleOwner = LocalLifecycleOwner.current
    val sheetState = rememberModalBottomSheetState(skipPartiallyExpanded = true)
    var refreshTick by remember { mutableIntStateOf(0) }
    var showOtherDevices by remember { mutableStateOf(false) }
    var permissionRequestedOnce by remember { mutableStateOf(false) }

    val hostActivity = remember(context) {
        var current = context
        while (current is ContextWrapper) {
            if (current is Activity) break
            current = current.baseContext
        }
        current as? Activity
    }

    DisposableEffect(lifecycleOwner) {
        val observer = LifecycleEventObserver { _, event ->
            if (event == Lifecycle.Event.ON_RESUME) {
                refreshTick++
            }
        }
        lifecycleOwner.lifecycle.addObserver(observer)
        onDispose { lifecycleOwner.lifecycle.removeObserver(observer) }
    }

    val permLauncher = rememberLauncherForActivityResult(
        contract = ActivityResultContracts.RequestMultiplePermissions(),
    ) {
        permissionRequestedOnce = true
        refreshTick++
    }

    val availability = remember(refreshTick) { checkAvailability() }
    val rationaleBlocked = remember(refreshTick, permissionRequestedOnce, availability) {
        availability == BtAvailability.PERMISSION_MISSING &&
            permissionRequestedOnce &&
            hostActivity != null &&
            requiredPermissions.isNotEmpty() &&
            requiredPermissions.none { perm ->
                ActivityCompat.shouldShowRequestPermissionRationale(hostActivity, perm)
            }
    }
    val openAppSettings: () -> Unit = {
        runCatching {
            context.startActivity(
                Intent(
                    Settings.ACTION_APPLICATION_DETAILS_SETTINGS,
                    Uri.fromParts("package", context.packageName, null),
                ),
            )
        }
    }
    val bondedDevices = remember(refreshTick, availability) {
        if (availability == BtAvailability.AVAILABLE) listBondedDevices() else emptyList()
    }

    val savedAddressSet = remember(pairedDevices) {
        pairedDevices.mapNotNull { it.lastBtAddress.trim().uppercase().takeIf { addr -> addr.isNotEmpty() } }.toSet()
    }
    val preferredAddress = remember(targetPairedDevice) {
        targetPairedDevice?.lastBtAddress?.trim()?.uppercase()?.takeIf { addr -> addr.isNotEmpty() }
    }

    val computers = remember(bondedDevices, savedAddressSet, preferredAddress) {
        bondedDevices
            .filter { it.isComputer || savedAddressSet.contains(it.address.uppercase()) }
            .sortedWith(
                compareByDescending<BondedBtDevice> { preferredAddress != null && it.address.equals(preferredAddress, ignoreCase = true) }
                    .thenByDescending { savedAddressSet.contains(it.address.uppercase()) }
                    .thenBy { it.name.lowercase() },
            )
    }
    val otherDevices = remember(bondedDevices, savedAddressSet) {
        bondedDevices
            .filterNot { it.isComputer || savedAddressSet.contains(it.address.uppercase()) }
            .sortedBy { it.name.lowercase() }
    }

    ModalBottomSheet(
        onDismissRequest = onDismiss,
        sheetState = sheetState,
        containerColor = SenkronColors.PurePaperSurface,
        shape = RoundedCornerShape(topStart = 24.dp, topEnd = 24.dp),
    ) {
        Column(
            modifier = Modifier
                .fillMaxWidth()
                .verticalScroll(rememberScrollState())
                .padding(horizontal = 20.dp)
                .padding(bottom = 28.dp),
            verticalArrangement = Arrangement.spacedBy(14.dp),
        ) {
            Column(verticalArrangement = Arrangement.spacedBy(4.dp)) {
                Text(
                    text = s("Bluetooth ile Bağlan", "Connect via Bluetooth"),
                    fontFamily = SpaceGroteskFamily,
                    fontWeight = FontWeight.Bold,
                    fontSize = 18.sp,
                    color = SenkronColors.CharcoalInk,
                )
                Text(
                    text = s(
                        "Eşli bilgisayarınızı seçin. İnternet veya Wi-Fi gerekmez.",
                        "Select your paired computer. No internet or Wi-Fi required.",
                    ),
                    style = MaterialTheme.typography.bodyMedium.copy(fontSize = 13.sp),
                    color = SenkronColors.MutedSteel,
                )
            }

            when (availability) {
                BtAvailability.PERMISSION_MISSING -> {
                    Surface(
                        color = SenkronColors.TerracottaWash,
                        shape = RoundedCornerShape(14.dp),
                        border = BorderStroke(1.dp, SenkronColors.BurntTerracotta.copy(alpha = 0.25f)),
                        modifier = Modifier.fillMaxWidth(),
                    ) {
                        Column(
                            modifier = Modifier.padding(14.dp),
                            verticalArrangement = Arrangement.spacedBy(10.dp),
                        ) {
                            Text(
                                text = if (rationaleBlocked) {
                                    s(
                                        "Bluetooth izni sistem tarafından engellendi. Devam etmek için uygulama ayarlarından izin verin.",
                                        "Bluetooth permission is blocked by the system. Grant it in app settings to continue.",
                                    )
                                } else {
                                    s(
                                        "Yakındaki eşli bilgisayarları görmek için Bluetooth izni gereklidir.",
                                        "Bluetooth permission is required to view nearby paired computers.",
                                    )
                                },
                                style = MaterialTheme.typography.bodyMedium.copy(fontSize = 13.sp),
                                color = SenkronColors.GraphiteBody,
                            )
                            if (rationaleBlocked) {
                                Button(
                                    onClick = openAppSettings,
                                    colors = ButtonDefaults.buttonColors(
                                        containerColor = SenkronColors.BurntTerracotta,
                                        contentColor = SenkronColors.OnAccentWhite,
                                    ),
                                    shape = RoundedCornerShape(10.dp),
                                    modifier = Modifier
                                        .fillMaxWidth()
                                        .heightIn(min = 44.dp),
                                ) {
                                    Text(
                                        text = s("Uygulama Ayarlarını Aç", "Open App Settings"),
                                        style = MaterialTheme.typography.labelLarge,
                                    )
                                }
                            } else {
                                Button(
                                    onClick = {
                                        permissionRequestedOnce = true
                                        if (requiredPermissions.isNotEmpty()) {
                                            permLauncher.launch(requiredPermissions)
                                        }
                                    },
                                    colors = ButtonDefaults.buttonColors(
                                        containerColor = SenkronColors.BurntTerracotta,
                                        contentColor = SenkronColors.OnAccentWhite,
                                    ),
                                    shape = RoundedCornerShape(10.dp),
                                    modifier = Modifier
                                        .fillMaxWidth()
                                        .heightIn(min = 44.dp),
                                ) {
                                    Text(
                                        text = s("Bluetooth İzni Ver", "Grant Bluetooth Permission"),
                                        style = MaterialTheme.typography.labelLarge,
                                    )
                                }
                                if (permissionRequestedOnce) {
                                    Surface(
                                        onClick = openAppSettings,
                                        color = SenkronColors.PurePaperSurface,
                                        shape = RoundedCornerShape(10.dp),
                                        border = BorderStroke(1.dp, SenkronColors.BurntTerracotta.copy(alpha = 0.35f)),
                                        modifier = Modifier
                                            .fillMaxWidth()
                                            .heightIn(min = 44.dp),
                                    ) {
                                        Box(contentAlignment = Alignment.Center) {
                                            Text(
                                                text = s("Uygulama Ayarlarını Aç", "Open App Settings"),
                                                style = MaterialTheme.typography.labelLarge,
                                                color = SenkronColors.BurntTerracotta,
                                            )
                                        }
                                    }
                                }
                            }
                        }
                    }
                }

                BtAvailability.ADAPTER_OFF -> {
                    Surface(
                        color = SenkronColors.SearchingAmberWash,
                        shape = RoundedCornerShape(14.dp),
                        border = BorderStroke(1.dp, SenkronColors.SearchingAmber.copy(alpha = 0.25f)),
                        modifier = Modifier.fillMaxWidth(),
                    ) {
                        Text(
                            text = s(
                                "Bluetooth kapalı. Devam etmek için ayarlardan açın.",
                                "Bluetooth is off. Turn it on in settings to continue.",
                            ),
                            style = MaterialTheme.typography.bodyMedium.copy(
                                fontSize = 13.sp,
                                fontWeight = FontWeight.Medium,
                            ),
                            color = SenkronColors.SearchingAmber,
                            modifier = Modifier.padding(14.dp),
                        )
                    }
                }

                BtAvailability.NO_ADAPTER -> {
                    Surface(
                        color = SenkronColors.SearchingAmberWash,
                        shape = RoundedCornerShape(14.dp),
                        border = BorderStroke(1.dp, SenkronColors.SearchingAmber.copy(alpha = 0.25f)),
                        modifier = Modifier.fillMaxWidth(),
                    ) {
                        Text(
                            text = s(
                                "Bu cihazda Bluetooth adaptörü bulunamadı.",
                                "No Bluetooth adapter found on this device.",
                            ),
                            style = MaterialTheme.typography.bodyMedium.copy(
                                fontSize = 13.sp,
                                fontWeight = FontWeight.Medium,
                            ),
                            color = SenkronColors.SearchingAmber,
                            modifier = Modifier.padding(14.dp),
                        )
                    }
                }

                BtAvailability.AVAILABLE -> {
                    Text(
                        text = s("EŞLİ BİLGİSAYARLAR", "PAIRED COMPUTERS"),
                        style = MaterialTheme.typography.labelMedium,
                        color = SenkronColors.MutedSteel,
                    )

                    if (computers.isEmpty()) {
                        Surface(
                            color = SenkronColors.SubtlePaperSurface,
                            shape = RoundedCornerShape(12.dp),
                            border = BorderStroke(1.dp, SenkronColors.WhisperBorder),
                            modifier = Modifier.fillMaxWidth(),
                        ) {
                            Text(
                                text = s(
                                    "Sistemde eşli bilgisayar bulunamadı. Önce telefonunuzun Bluetooth ayarlarından bilgisayarınızı eşleyin.",
                                    "No paired computer found on this device. Pair your computer in your phone's Bluetooth settings first.",
                                ),
                                style = MaterialTheme.typography.bodyMedium.copy(fontSize = 13.sp),
                                color = SenkronColors.MutedSteel,
                                modifier = Modifier.padding(14.dp),
                            )
                        }
                    } else {
                        Column(verticalArrangement = Arrangement.spacedBy(8.dp)) {
                            computers.forEach { btDev ->
                                val isSaved = savedAddressSet.contains(btDev.address.uppercase())
                                val matchedPaired = pairedDevices.firstOrNull {
                                    it.lastBtAddress.equals(btDev.address, ignoreCase = true)
                                } ?: targetPairedDevice
                                val isConnectingThis = btConnecting &&
                                    btConnectingAddress.equals(btDev.address, ignoreCase = true)

                                BluetoothDeviceRow(
                                    name = btDev.name,
                                    subtitle = s("Bilgisayar · Bluetooth", "Computer · Bluetooth"),
                                    isSaved = isSaved,
                                    isConnecting = isConnectingThis,
                                    enabled = !btConnecting,
                                    onClick = { onConnectBluetooth(matchedPaired, btDev.address, btDev.name) },
                                )
                            }
                        }
                    }

                    if (otherDevices.isNotEmpty()) {
                        Surface(
                            onClick = { showOtherDevices = !showOtherDevices },
                            color = Color.Transparent,
                            shape = RoundedCornerShape(10.dp),
                            modifier = Modifier
                                .fillMaxWidth()
                                .heightIn(min = 44.dp),
                        ) {
                            Row(
                                modifier = Modifier
                                    .fillMaxWidth()
                                    .padding(vertical = 8.dp),
                                verticalAlignment = Alignment.CenterVertically,
                            ) {
                                Text(
                                    text = if (showOtherDevices) {
                                        s(
                                            "v Diğer Eşli Cihazlar (${otherDevices.size})",
                                            "v Other Paired Devices (${otherDevices.size})",
                                        )
                                    } else {
                                        s(
                                            "> Diğer Eşli Cihazlar (${otherDevices.size})",
                                            "> Other Paired Devices (${otherDevices.size})",
                                        )
                                    },
                                    style = MaterialTheme.typography.labelLarge.copy(fontSize = 12.5.sp),
                                    color = SenkronColors.MutedSteel,
                                )
                            }
                        }

                        if (showOtherDevices) {
                            Column(verticalArrangement = Arrangement.spacedBy(8.dp)) {
                                otherDevices.forEach { btDev ->
                                    val isConnectingThis = btConnecting &&
                                        btConnectingAddress.equals(btDev.address, ignoreCase = true)
                                    BluetoothDeviceRow(
                                        name = btDev.name,
                                        subtitle = s("Bluetooth Cihazı", "Bluetooth Device"),
                                        isSaved = false,
                                        isConnecting = isConnectingThis,
                                        enabled = !btConnecting,
                                        onClick = {
                                            onConnectBluetooth(targetPairedDevice, btDev.address, btDev.name)
                                        },
                                    )
                                }
                            }
                        }
                    }
                }
            }

            Surface(
                onClick = {
                    runCatching {
                        context.startActivity(Intent(Settings.ACTION_BLUETOOTH_SETTINGS))
                    }
                },
                color = SenkronColors.RecessedStone,
                shape = RoundedCornerShape(12.dp),
                border = BorderStroke(1.dp, SenkronColors.WhisperBorder),
                modifier = Modifier
                    .fillMaxWidth()
                    .height(48.dp),
            ) {
                Box(contentAlignment = Alignment.Center) {
                    Text(
                        text = s("Bluetooth Ayarlarını Aç", "Open Bluetooth Settings"),
                        style = MaterialTheme.typography.labelLarge.copy(fontSize = 13.sp),
                        color = SenkronColors.CharcoalInk,
                    )
                }
            }
        }
    }
}

@Composable
private fun BluetoothDeviceRow(
    name: String,
    subtitle: String,
    isSaved: Boolean,
    isConnecting: Boolean,
    enabled: Boolean,
    onClick: () -> Unit,
) {
    Surface(
        onClick = onClick,
        enabled = enabled,
        color = SenkronColors.WarmPaperCanvas,
        shape = RoundedCornerShape(12.dp),
        border = BorderStroke(1.dp, SenkronColors.WhisperBorder),
        modifier = Modifier
            .fillMaxWidth()
            .heightIn(min = 56.dp),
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
                    color = SenkronColors.SlateWash,
                    shape = RoundedCornerShape(10.dp),
                ) {
                    Box(
                        modifier = Modifier.size(36.dp),
                        contentAlignment = Alignment.Center,
                    ) {
                        Icon(
                            imageVector = Icons.Rounded.Computer,
                            contentDescription = null,
                            tint = SenkronColors.SlateInk,
                            modifier = Modifier.size(18.dp),
                        )
                    }
                }
                Column(verticalArrangement = Arrangement.spacedBy(2.dp)) {
                    Row(
                        verticalAlignment = Alignment.CenterVertically,
                        horizontalArrangement = Arrangement.spacedBy(6.dp),
                    ) {
                        Text(
                            text = name,
                            style = MaterialTheme.typography.labelLarge.copy(fontSize = 14.sp),
                            color = SenkronColors.CharcoalInk,
                            maxLines = 1,
                            overflow = TextOverflow.Ellipsis,
                            modifier = Modifier.weight(1f, fill = false),
                        )
                        if (isSaved) {
                            Surface(
                                color = SenkronColors.SyncEmeraldWash,
                                shape = RoundedCornerShape(9999.dp),
                            ) {
                                Text(
                                    text = s("Kayıtlı", "Saved"),
                                    style = MaterialTheme.typography.labelSmall.copy(fontSize = 10.5.sp),
                                    color = SenkronColors.SyncEmerald,
                                    modifier = Modifier.padding(horizontal = 7.dp, vertical = 2.dp),
                                )
                            }
                        }
                    }
                    Text(
                        text = subtitle,
                        style = MaterialTheme.typography.bodyMedium.copy(fontSize = 12.sp),
                        color = SenkronColors.MutedSteel,
                        maxLines = 1,
                        overflow = TextOverflow.Ellipsis,
                    )
                }
            }
            Text(
                text = if (isConnecting) s("Bağlanıyor...", "Connecting...") else s("Bağlan", "Connect"),
                style = MaterialTheme.typography.labelLarge.copy(fontSize = 13.sp),
                color = if (isConnecting) SenkronColors.SearchingAmber else SenkronColors.SlateInk,
            )
        }
    }
}
