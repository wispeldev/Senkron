package com.senkron.app.ui

import android.app.Application
import android.content.Intent
import android.net.Uri
import android.view.Surface
import androidx.lifecycle.AndroidViewModel
import androidx.lifecycle.viewModelScope
import com.senkron.app.SenkronApplication
import com.senkron.app.model.ConnectionStatus
import com.senkron.app.model.DiscoveredPeer
import com.senkron.app.model.NoteCard
import com.senkron.app.model.NoteColor
import com.senkron.app.protocol.ScreenStreamPreset
import com.senkron.app.sync.ActivePairChallenge
import com.senkron.app.sync.BluetoothSupport
import com.senkron.app.sync.BondedBtDevice
import com.senkron.app.sync.BtAvailability
import com.senkron.app.sync.ClipboardItem
import com.senkron.app.sync.ConnectionPath
import com.senkron.app.sync.FileTransferEntry
import com.senkron.app.sync.LanSyncEngine
import com.senkron.app.sync.PairedDevice
import com.senkron.app.sync.PendingPhoneScreenRequest
import com.senkron.app.sync.RemoteScreenFrame
import com.senkron.app.sync.RemoteScreenStatus
import com.senkron.app.sync.SecondDisplayState
import com.senkron.app.sync.SenkronForegroundService
import com.senkron.app.sync.SuitabilityResult
import com.senkron.app.sync.UsbLinkMonitor
import com.senkron.app.sync.UsbLinkState
import com.senkron.app.sync.WifiLinkInfo
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.flow.MutableStateFlow
import kotlinx.coroutines.flow.SharingStarted
import kotlinx.coroutines.flow.StateFlow
import kotlinx.coroutines.flow.asStateFlow
import kotlinx.coroutines.flow.combine
import kotlinx.coroutines.flow.stateIn
import kotlinx.coroutines.launch
import java.io.File
import java.util.UUID

enum class AppRoute {
    HOME,
    NOTES,
    FILES,
    CLIPBOARD,
    MEDIA,
}

data class EditorState(
    val noteId: String,
    val title: String,
    val body: String,
    val color: NoteColor,
    val pinned: Boolean,
    val updatedAt: Long,
    val updatedBy: String,
    val isNewUnsaved: Boolean,
    val hasPendingDraft: Boolean = false,
)

class SenkronViewModel(application: Application) : AndroidViewModel(application) {

    private val engine: LanSyncEngine = (application as SenkronApplication).syncEngine

    val deviceId: String get() = engine.identity.deviceId
    val deviceName: String get() = engine.identity.deviceName

    val allNotes: StateFlow<List<NoteCard>> = engine.notes
    val clipboardItems: StateFlow<List<ClipboardItem>> = engine.clipboardItems
    val autoClipboardSync: StateFlow<Boolean> = engine.autoClipboardSync
    val fileTransfers: StateFlow<List<FileTransferEntry>> = engine.fileTransferManager.transfers
    val autoAcceptFiles: StateFlow<Boolean> = engine.fileTransferManager.autoAccept
    val customDownloadFolder = engine.fileTransferManager.customDownloadFolder

    val connectionStatus: StateFlow<ConnectionStatus> = engine.connectionStatus
    val connectionPath: StateFlow<ConnectionPath> = engine.connectionPath
    val p2pConnecting: StateFlow<Boolean> = engine.p2pConnecting
    val p2pStatusHint: StateFlow<String?> = engine.p2pStatusHint
    val suitabilityResult: StateFlow<SuitabilityResult> = engine.suitabilityResult
    val audioEnabled: StateFlow<Boolean> = engine.audioEnabled
    val sessionTrusted: StateFlow<Boolean> = engine.sessionTrusted
    val connectedPeerIp: StateFlow<String?> = engine.connectedPeerIp
    val connectedPeerName: StateFlow<String?> = engine.connectedPeerName
    val connectedPeerDeviceId: StateFlow<String?> = engine.connectedPeerDeviceId
    val rttMs: StateFlow<Long?> = engine.rttMs
    val discoveredPeers: StateFlow<List<DiscoveredPeer>> = engine.discoveredPeers
    val pairedDevices: StateFlow<List<PairedDevice>> = engine.pairedDevices
    val activePairChallenge: StateFlow<ActivePairChallenge?> = engine.activePairChallenge
    val pairingNotice: StateFlow<String?> = engine.pairingNotice
    val manualIp: StateFlow<String?> = engine.manualIp
    val lastError: StateFlow<String?> = engine.lastError
    val lastSyncAtMs: StateFlow<Long?> = engine.lastSyncAtMs
    val phoneScreenSharingActive: StateFlow<Boolean> = engine.phoneScreenSharingActive
    val phoneScreenTelemetry: StateFlow<RemoteScreenStatus?> = engine.phoneScreenTelemetry
    val viewingPcScreen: StateFlow<Boolean> = engine.viewingPcScreen
    val remoteScreenFrame: StateFlow<RemoteScreenFrame?> = engine.remoteScreenFrame
    val remoteScreenStatus: StateFlow<RemoteScreenStatus?> = engine.remoteScreenStatus
    val pendingPhoneScreenRequest: StateFlow<PendingPhoneScreenRequest?> = engine.pendingPhoneScreenRequest
    val secondDisplayState: StateFlow<SecondDisplayState?> = engine.secondDisplayState
    val streamPreset: StateFlow<ScreenStreamPreset> = engine.streamPreset
    val activePcCodec: StateFlow<String> = engine.activePcCodec
    val h264RxTelemetry: StateFlow<RemoteScreenStatus?> = engine.h264RxTelemetry
    val wifiLinkInfo: StateFlow<WifiLinkInfo> = engine.wifiLinkInfo
    val phoneDimmed: StateFlow<Boolean> = engine.phoneDimmed
    val pcDimmed: StateFlow<Boolean> = engine.pcDimmed

    // Multi-transport (USB / Bluetooth) state — DESIGN.md §16
    val usbLinkState: StateFlow<UsbLinkState> = engine.usbLinkState
    val btConnecting: StateFlow<Boolean> = engine.btConnecting
    val btConnectingAddress: StateFlow<String?> = engine.btConnectingAddress

    private val _currentRoute = MutableStateFlow(AppRoute.HOME)
    val currentRoute: StateFlow<AppRoute> = _currentRoute.asStateFlow()

    private val _searchQuery = MutableStateFlow("")
    val searchQuery: StateFlow<String> = _searchQuery.asStateFlow()

    private val _pinnedFilterOnly = MutableStateFlow(false)
    val pinnedFilterOnly: StateFlow<Boolean> = _pinnedFilterOnly.asStateFlow()

    private val _editorState = MutableStateFlow<EditorState?>(null)
    val editorState: StateFlow<EditorState?> = _editorState.asStateFlow()

    private val _peerDialogOpen = MutableStateFlow(false)
    val peerDialogOpen: StateFlow<Boolean> = _peerDialogOpen.asStateFlow()

    private val _remoteDeletedNotice = MutableStateFlow<String?>(null)
    val remoteDeletedNotice: StateFlow<String?> = _remoteDeletedNotice.asStateFlow()

    val filteredNotes: StateFlow<List<NoteCard>> = combine(
        engine.notes,
        _searchQuery,
        _pinnedFilterOnly,
    ) { list, query, pinnedOnly ->
        val q = query.trim().lowercase()
        list.filter { note ->
            val matchesPin = !pinnedOnly || note.pinned
            val matchesQuery = q.isEmpty() ||
                note.title.lowercase().contains(q) ||
                note.body.lowercase().contains(q)
            matchesPin && matchesQuery
        }
    }.stateIn(viewModelScope, SharingStarted.WhileSubscribed(5000), emptyList())

    init {
        viewModelScope.launch {
            engine.remoteNoteApplied.collect { remoteNote ->
                val current = _editorState.value ?: return@collect
                if (remoteNote.id == current.noteId && remoteNote.updatedBy != deviceId) {
                    if (remoteNote.deleted) {
                        _editorState.value = null
                        _remoteDeletedNotice.value = "Açık not diğer cihazdan silindi"
                    } else {
                        _editorState.value = current.copy(
                            title = remoteNote.title,
                            body = remoteNote.body,
                            color = remoteNote.color,
                            pinned = remoteNote.pinned,
                            updatedAt = remoteNote.updatedAt,
                            updatedBy = remoteNote.updatedBy,
                            isNewUnsaved = false,
                            hasPendingDraft = false,
                        )
                    }
                }
            }
        }
    }

    fun onAppStart() {
        engine.start()
        engine.onWindowFocusGained()
    }

    fun onWindowFocusGained() {
        engine.onWindowFocusGained()
    }

    fun onAppStop() {
        flushEditorIfPending()
        // Keep LanSyncEngine running inside SenkronForegroundService for background sync
    }

    override fun onCleared() {
        super.onCleared()
        flushEditorIfPending()
    }

    fun openNotesModule() {
        _currentRoute.value = AppRoute.NOTES
    }

    fun openFilesModule() {
        _currentRoute.value = AppRoute.FILES
    }

    fun openClipboardModule() {
        _currentRoute.value = AppRoute.CLIPBOARD
    }

    fun openMediaModule() {
        _currentRoute.value = AppRoute.MEDIA
    }

    // Media & Screen module actions
    fun startPhoneScreenShare(resultCode: Int, data: Intent) {
        val pending = engine.pendingPhoneScreenRequest.value
        val preset = streamPreset.value
        SenkronForegroundService.startMediaProjection(
            context = getApplication(),
            resultCode = resultCode,
            data = data,
            fps = pending?.fps ?: preset.fps,
            maxWidth = pending?.maxWidth ?: engine.resolvedPhoneShareMaxWidth(preset),
            quality = pending?.quality ?: preset.quality,
            codec = pending?.codec ?: "h264",
            bitrateKbps = pending?.bitrateKbps ?: engine.resolvedPhoneShareBitrateKbps(preset),
        )
    }

    fun attachPcH264Surface(surface: Surface) {
        engine.attachPcH264Surface(surface)
    }

    fun detachPcH264Surface(surface: Surface?) {
        engine.detachPcH264Surface(surface)
    }

    fun requestRemoteKeyframe() {
        engine.requestRemoteKeyframe()
    }

    fun setStreamPreset(preset: ScreenStreamPreset) {
        engine.setStreamPreset(preset)
    }

    fun togglePhoneDim(): Boolean = engine.togglePhoneDim()

    fun togglePcDim() {
        engine.togglePcDim()
    }

    fun stopPhoneScreenShare() {
        engine.stopPhoneScreenShare()
    }

    fun dismissPhoneScreenRequest(rejectPeer: Boolean = true) {
        engine.dismissPhoneScreenRequest(rejectPeer = rejectPeer)
    }

    fun requestPcScreenStart() {
        engine.requestPcScreenStart()
    }

    fun requestPcScreenStop() {
        engine.requestPcScreenStop()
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
        engine.sendPcRemoteInput(
            action = action,
            x = x,
            y = y,
            x2 = x2,
            y2 = y2,
            durationMs = durationMs,
            deltaY = deltaY,
            text = text,
        )
    }

    fun goHome() {
        flushEditorIfPending()
        _editorState.value = null
        _currentRoute.value = AppRoute.HOME
    }

    // Clipboard module actions
    fun setAutoClipboardSync(enabled: Boolean) {
        engine.setAutoClipboardSync(enabled)
    }

    fun readSystemClipboardText(): String? = engine.readSystemClipboardText()

    fun pushClipboardText(content: String): Boolean {
        return engine.pushClipboardText(content) != null
    }

    fun copyClipboardItemToDevice(item: ClipboardItem) {
        engine.writeSystemClipboardItem(item, markAsRemoteEchoGuard = true)
    }

    fun getClipboardImageFile(item: ClipboardItem): File? {
        return engine.clipboardStore.getImageFile(item.id, item.mimeType)
    }

    fun saveClipboardImageToDownloads(item: ClipboardItem): String? {
        return engine.saveClipboardImageToDownloads(item)
    }

    fun pushClipboardImageUri(uri: Uri) {
        viewModelScope.launch(Dispatchers.IO) {
            engine.pushClipboardImageUri(uri, label = "Paylaşılan görsel")
        }
    }

    fun togglePinClipboardItem(id: String) {
        engine.togglePinClipboardItem(id)
    }

    fun deleteClipboardItem(id: String) {
        engine.deleteClipboardItem(id)
    }

    // File transfer module actions
    fun setAutoAcceptFiles(enabled: Boolean) {
        engine.fileTransferManager.setAutoAccept(enabled)
    }

    fun setCustomDownloadTree(uri: Uri) {
        engine.fileTransferManager.setCustomDownloadTree(uri)
    }

    fun resetCustomDownloadFolder() {
        engine.fileTransferManager.resetCustomDownloadFolder()
    }

    fun sendFiles(uris: List<Uri>) {
        engine.sendFiles(uris)
    }

    fun acceptIncomingFile(transferId: String) {
        engine.fileTransferManager.acceptIncomingTransfer(transferId)
    }

    fun rejectIncomingFile(transferId: String) {
        engine.fileTransferManager.rejectIncomingTransfer(transferId)
    }

    fun cancelFileTransfer(transferId: String) {
        engine.fileTransferManager.cancelTransfer(transferId)
    }

    fun clearCompletedFileTransfers() {
        engine.fileTransferManager.clearCompletedHistory()
    }

    // Notes & search & pairing actions
    fun setSearchQuery(query: String) {
        _searchQuery.value = query
    }

    fun setPinnedFilterOnly(pinnedOnly: Boolean) {
        _pinnedFilterOnly.value = pinnedOnly
    }

    fun openPeerDialog() {
        _peerDialogOpen.value = true
    }

    fun closePeerDialog() {
        _peerDialogOpen.value = false
    }

    fun dismissRemoteDeletedNotice() {
        _remoteDeletedNotice.value = null
    }

    fun dismissPairingNotice() {
        engine.dismissPairingNotice()
    }

    fun connectManualIp(ip: String) {
        engine.connectManualIp(ip)
        _peerDialogOpen.value = false
    }

    fun connectToPeer(peer: DiscoveredPeer) {
        engine.connectToPeer(peer)
        _peerDialogOpen.value = false
    }

    fun connectToPairedDevice(device: PairedDevice) {
        engine.connectToPairedDevice(device)
        _peerDialogOpen.value = false
    }

    fun connectRemoteP2p(device: PairedDevice) {
        engine.connectRemoteP2p(device)
        _peerDialogOpen.value = false
    }

    fun disconnectRemoteP2p() {
        engine.disconnectRemoteP2p()
    }

    /** Opens system tethering settings so the user can enable USB tethering in one tap. */
    fun openUsbTetheringSettings(): Boolean = UsbLinkMonitor.openUsbTetheringSettings(getApplication())

    /** Current Bluetooth availability (adapter missing / off / permission missing / available). */
    fun bluetoothAvailability(): BtAvailability = BluetoothSupport.availability(getApplication())

    /** OS-bonded devices, computers first (empty if permission missing or adapter off). */
    fun listBondedBluetoothDevices(): List<BondedBtDevice> =
        BluetoothSupport.listBondedBluetoothDevices(getApplication())

    /** Runtime permissions to request before listing/connecting (empty below API 31). */
    fun bluetoothRuntimePermissions(): Array<String> = BluetoothSupport.requiredRuntimePermissions()

    /**
     * Connects over Bluetooth RFCOMM. [device] is the matching Senkron paired PC if known
     * (its pair token is used for instant SKEN trust); [btAddress] is the OS-bonded MAC.
     */
    fun connectBluetooth(device: PairedDevice?, btAddress: String, btName: String) {
        engine.connectBluetooth(device, btAddress, btName)
        _peerDialogOpen.value = false
    }

    fun disconnectBluetooth() {
        engine.disconnectBluetooth()
    }

    fun runSuitabilityTest() {
        engine.runSuitabilityTest()
    }

    fun toggleAudio() {
        engine.toggleAudio()
    }

    fun unpairDevice(deviceId: String) {
        engine.unpairDevice(deviceId)
    }

    fun selectPairingNumber(number: Int) {
        engine.selectPairingNumber(number)
    }

    fun cancelPairing() {
        engine.cancelPairing()
    }

    fun openNewNote() {
        _currentRoute.value = AppRoute.NOTES
        _editorState.value = EditorState(
            noteId = UUID.randomUUID().toString(),
            title = "",
            body = "",
            color = NoteColor.DEFAULT,
            pinned = false,
            updatedAt = System.currentTimeMillis(),
            updatedBy = deviceId,
            isNewUnsaved = true,
            hasPendingDraft = false,
        )
    }

    fun openExistingNote(note: NoteCard) {
        _currentRoute.value = AppRoute.NOTES
        _editorState.value = EditorState(
            noteId = note.id,
            title = note.title,
            body = note.body,
            color = note.color,
            pinned = note.pinned,
            updatedAt = note.updatedAt,
            updatedBy = note.updatedBy,
            isNewUnsaved = false,
            hasPendingDraft = false,
        )
    }

    fun updateEditorTitle(newTitle: String) {
        val current = _editorState.value ?: return
        val updated = current.copy(
            title = newTitle,
            updatedAt = System.currentTimeMillis(),
            updatedBy = deviceId,
            isNewUnsaved = false,
            hasPendingDraft = true,
        )
        _editorState.value = updated
        engine.scheduleDebouncedUpsert(
            id = updated.noteId,
            title = updated.title,
            body = updated.body,
            color = updated.color,
            pinned = updated.pinned,
        )
    }

    fun updateEditorBody(newBody: String) {
        val current = _editorState.value ?: return
        val updated = current.copy(
            body = newBody,
            updatedAt = System.currentTimeMillis(),
            updatedBy = deviceId,
            isNewUnsaved = false,
            hasPendingDraft = true,
        )
        _editorState.value = updated
        engine.scheduleDebouncedUpsert(
            id = updated.noteId,
            title = updated.title,
            body = updated.body,
            color = updated.color,
            pinned = updated.pinned,
        )
    }

    fun updateEditorColor(color: NoteColor) {
        val current = _editorState.value ?: return
        val shouldPersist = !current.isNewUnsaved || current.title.isNotBlank() || current.body.isNotBlank() || color != NoteColor.DEFAULT
        val updated = current.copy(
            color = color,
            updatedAt = System.currentTimeMillis(),
            updatedBy = deviceId,
            isNewUnsaved = !shouldPersist,
            hasPendingDraft = false,
        )
        _editorState.value = updated
        if (shouldPersist) {
            engine.createOrUpdateImmediate(
                id = updated.noteId,
                title = updated.title,
                body = updated.body,
                color = updated.color,
                pinned = updated.pinned,
            )
        }
    }

    fun toggleEditorPin() {
        val current = _editorState.value ?: return
        val nextPinned = !current.pinned
        val shouldPersist = !current.isNewUnsaved || current.title.isNotBlank() || current.body.isNotBlank() || nextPinned
        val updated = current.copy(
            pinned = nextPinned,
            updatedAt = System.currentTimeMillis(),
            updatedBy = deviceId,
            isNewUnsaved = !shouldPersist,
            hasPendingDraft = false,
        )
        _editorState.value = updated
        if (shouldPersist) {
            engine.createOrUpdateImmediate(
                id = updated.noteId,
                title = updated.title,
                body = updated.body,
                color = updated.color,
                pinned = updated.pinned,
            )
        }
    }

    fun toggleCardPin(note: NoteCard) {
        engine.createOrUpdateImmediate(
            id = note.id,
            title = note.title,
            body = note.body,
            color = note.color,
            pinned = !note.pinned,
        )
    }

    fun deleteNoteFromEditor() {
        val current = _editorState.value ?: return
        if (!current.isNewUnsaved) {
            engine.deleteNote(current.noteId)
        }
        _editorState.value = null
    }

    fun closeEditor() {
        flushEditorIfPending()
        _editorState.value = null
    }

    private fun flushEditorIfPending() {
        val current = _editorState.value ?: return
        if (current.isNewUnsaved && current.title.isBlank() && current.body.isBlank()) {
            return
        }
        if (current.hasPendingDraft) {
            engine.createOrUpdateImmediate(
                id = current.noteId,
                title = current.title,
                body = current.body,
                color = current.color,
                pinned = current.pinned,
            )
            _editorState.value = current.copy(hasPendingDraft = false)
        }
    }
}
