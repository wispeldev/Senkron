package com.senkron.app.sync

import android.content.ContentValues
import android.content.Context
import android.net.Uri
import android.os.Build
import android.os.Environment
import android.os.SystemClock
import android.provider.MediaStore
import android.provider.OpenableColumns
import com.senkron.app.protocol.BinaryFileChunk
import com.senkron.app.protocol.BinaryFileCodec
import com.senkron.app.protocol.ProtocolCodec
import com.senkron.app.protocol.WsFrame
import kotlinx.coroutines.CancellationException
import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.Job
import kotlinx.coroutines.delay
import kotlinx.coroutines.flow.MutableStateFlow
import kotlinx.coroutines.flow.StateFlow
import kotlinx.coroutines.flow.asStateFlow
import kotlinx.coroutines.isActive
import kotlinx.coroutines.launch
import okio.ByteString
import org.json.JSONArray
import org.json.JSONObject
import java.io.File
import java.io.FileInputStream
import java.io.FileOutputStream
import java.nio.file.Files
import java.nio.file.StandardCopyOption
import java.security.MessageDigest
import java.util.UUID
import java.util.concurrent.ConcurrentHashMap

class FileTransferManager(
    private val context: Context,
    private val scope: CoroutineScope,
    private val deviceId: String,
    private val deviceName: String,
    private val activeTrustedTransportProvider: () -> SyncSessionTransport?,
) {
    private val prefs = context.getSharedPreferences(PREFS_NAME, Context.MODE_PRIVATE)
    private val historyFile = File(context.filesDir, "transfers.json")
    private val tempDir = File(context.cacheDir, "senkron_transfers").apply { mkdirs() }
    private val lock = Any()

    private val entriesMap = LinkedHashMap<String, FileTransferEntry>()
    private val outgoingUris = ConcurrentHashMap<String, Uri>()
    private val outgoingJobs = ConcurrentHashMap<String, Job>()
    private val incomingSessions = ConcurrentHashMap<String, IncomingSession>()

    private val _transfers = MutableStateFlow<List<FileTransferEntry>>(emptyList())
    val transfers: StateFlow<List<FileTransferEntry>> = _transfers.asStateFlow()

    private val _autoAccept = MutableStateFlow(prefs.getBoolean(KEY_AUTO_ACCEPT, true))
    val autoAccept: StateFlow<Boolean> = _autoAccept.asStateFlow()

    private val _customDownloadFolder = MutableStateFlow(CustomDownloadFolder.loadConfig(context))
    val customDownloadFolder: StateFlow<CustomDownloadFolderConfig> = _customDownloadFolder.asStateFlow()

    fun setCustomDownloadTree(treeUri: Uri) {
        _customDownloadFolder.value = CustomDownloadFolder.saveTreeUri(context, treeUri)
    }

    fun resetCustomDownloadFolder() {
        _customDownloadFolder.value = CustomDownloadFolder.resetToDefault(context)
    }

    private data class IncomingSession(
        val offer: WsFrame.FileOffer,
        val partFile: File,
        val outputStream: FileOutputStream,
        val digest: MessageDigest,
        val sourceTransport: SyncSessionTransport? = null,
        var bytesWritten: Long = 0L,
        val startedElapsedMs: Long = SystemClock.elapsedRealtime(),
        var lastSpeedSampleElapsedMs: Long = SystemClock.elapsedRealtime(),
        var lastSpeedSampleBytes: Long = 0L,
    )

    init {
        loadHistory()
        publishTransfers()
    }

    fun setAutoAccept(enabled: Boolean) {
        _autoAccept.value = enabled
        prefs.edit().putBoolean(KEY_AUTO_ACCEPT, enabled).apply()
    }

    fun hasActiveTransfers(): Boolean {
        if (outgoingJobs.isNotEmpty() || incomingSessions.isNotEmpty()) return true
        return synchronized(lock) {
            entriesMap.values.any { it.status == TransferStatus.VERIFYING }
        }
    }

    fun clearCompletedHistory() {
        synchronized(lock) {
            val it = entriesMap.entries.iterator()
            while (it.hasNext()) {
                val st = it.next().value.status
                if (st == TransferStatus.COMPLETED || st == TransferStatus.REJECTED || st == TransferStatus.CANCELLED || st == TransferStatus.FAILED) {
                    it.remove()
                }
            }
            saveHistoryAtomicLocked()
        }
        publishTransfers()
    }

    fun onDisconnected() {
        for ((id, job) in outgoingJobs) {
            job.cancel()
            outgoingUris.remove(id)
        }
        outgoingJobs.clear()
        val activeIncomingIds = incomingSessions.keys.toList()
        for (id in activeIncomingIds) {
            closeAndDeleteIncomingSession(id)
        }
        var changed = false
        synchronized(lock) {
            for ((id, entry) in entriesMap) {
                if (entry.status == TransferStatus.PREPARING ||
                    entry.status == TransferStatus.AWAITING_ACCEPTANCE ||
                    entry.status == TransferStatus.TRANSFERRING ||
                    entry.status == TransferStatus.VERIFYING
                ) {
                    entriesMap[id] = entry.copy(
                        status = TransferStatus.FAILED,
                        errorReason = "Bağlantı kesildi",
                    )
                    changed = true
                }
            }
            if (changed) saveHistoryAtomicLocked()
        }
        if (changed) publishTransfers()
    }

    fun sendFiles(uris: List<Uri>, peerName: String) {
        for (uri in uris) {
            scope.launch(Dispatchers.IO) {
                prepareAndOfferFile(uri, peerName)
            }
        }
    }

    private fun prepareAndOfferFile(uri: Uri, peerName: String) {
        val resolver = context.contentResolver
        var fileName = "dosya_${System.currentTimeMillis()}"
        var fileSize = 0L
        try {
            resolver.query(uri, arrayOf(OpenableColumns.DISPLAY_NAME, OpenableColumns.SIZE), null, null, null)?.use { cursor ->
                if (cursor.moveToFirst()) {
                    val nameIdx = cursor.getColumnIndex(OpenableColumns.DISPLAY_NAME)
                    val sizeIdx = cursor.getColumnIndex(OpenableColumns.SIZE)
                    if (nameIdx >= 0) {
                        cursor.getString(nameIdx)?.takeIf { it.isNotBlank() }?.let { fileName = it }
                    }
                    if (sizeIdx >= 0 && !cursor.isNull(sizeIdx)) {
                        fileSize = cursor.getLong(sizeIdx)
                    }
                }
            }
        } catch (_: Exception) {
        }

        val mimeType = resolver.getType(uri) ?: "application/octet-stream"
        val transferId = UUID.randomUUID().toString()
        val createdAt = System.currentTimeMillis()

        val initialEntry = FileTransferEntry(
            transferId = transferId,
            fileName = fileName,
            fileSize = fileSize,
            mimeType = mimeType,
            sha256 = "",
            direction = TransferDirection.OUTGOING,
            peerName = peerName,
            status = TransferStatus.PREPARING,
            createdAt = createdAt,
        )
        putEntry(initialEntry)

        val sha256: String
        var actualSize = fileSize
        try {
            val digest = MessageDigest.getInstance("SHA-256")
            val buf = ByteArray(65_536)
            var total = 0L
            resolver.openInputStream(uri)?.use { stream ->
                while (true) {
                    val read = stream.read(buf)
                    if (read <= 0) break
                    digest.update(buf, 0, read)
                    total += read
                }
            } ?: throw IllegalStateException("Dosya okunamadı")
            actualSize = total
            sha256 = digest.digest().joinToString("") { "%02x".format(it) }
        } catch (e: Exception) {
            updateEntry(transferId) {
                it.copy(
                    status = TransferStatus.FAILED,
                    errorReason = e.message ?: "Dosya hash hesaplanamadı",
                )
            }
            return
        }

        val transport = activeTrustedTransportProvider()
        if (transport == null) {
            updateEntry(transferId) {
                it.copy(
                    fileSize = actualSize,
                    sha256 = sha256,
                    status = TransferStatus.FAILED,
                    errorReason = "Bağlı masaüstü cihaz yok",
                )
            }
            return
        }

        outgoingUris[transferId] = uri
        updateEntry(transferId) {
            it.copy(
                fileSize = actualSize,
                sha256 = sha256,
                status = TransferStatus.AWAITING_ACCEPTANCE,
            )
        }

        val offer = WsFrame.FileOffer(
            transferId = transferId,
            fileName = fileName,
            fileSize = actualSize,
            mimeType = mimeType,
            sha256 = sha256,
            senderDeviceId = deviceId,
            senderDeviceName = deviceName,
            createdAt = createdAt,
        )
        transport.sendEncryptedJson(ProtocolCodec.encodeFileOffer(offer))
    }

    fun handleIncomingOffer(offer: WsFrame.FileOffer) {
        val entry = FileTransferEntry(
            transferId = offer.transferId,
            fileName = offer.fileName,
            fileSize = offer.fileSize,
            mimeType = offer.mimeType,
            sha256 = offer.sha256,
            direction = TransferDirection.INCOMING,
            peerName = offer.senderDeviceName,
            status = TransferStatus.AWAITING_ACCEPTANCE,
            createdAt = offer.createdAt,
        )
        putEntry(entry)
        if (_autoAccept.value) {
            acceptIncomingTransfer(offer.transferId, offer)
        }
    }

    fun acceptIncomingTransfer(transferId: String, explicitOffer: WsFrame.FileOffer? = null) {
        val entry = synchronized(lock) {
            val e = entriesMap[transferId] ?: return
            if (e.direction != TransferDirection.INCOMING) return
            if (e.status != TransferStatus.AWAITING_ACCEPTANCE) return
            if (incomingSessions.containsKey(transferId)) return
            e
        }
        val transport = activeTrustedTransportProvider() ?: return

        val offer = explicitOffer ?: WsFrame.FileOffer(
            transferId = entry.transferId,
            fileName = entry.fileName,
            fileSize = entry.fileSize,
            mimeType = entry.mimeType,
            sha256 = entry.sha256,
            senderDeviceId = "",
            senderDeviceName = entry.peerName,
            createdAt = entry.createdAt,
        )

        val partFile = safePartFile(offer.transferId)
        if (partFile == null) {
            updateEntry(offer.transferId) {
                it.copy(status = TransferStatus.FAILED, errorReason = "Geçersiz transfer kimliği")
            }
            transport.sendEncryptedJson(ProtocolCodec.encodeFileReject(offer.transferId, "Geçersiz transfer kimliği"))
            return
        }
        try {
            val fos = FileOutputStream(partFile)
            val digest = MessageDigest.getInstance("SHA-256")
            incomingSessions[offer.transferId] = IncomingSession(
                offer = offer,
                partFile = partFile,
                outputStream = fos,
                digest = digest,
                sourceTransport = transport,
            )
            updateEntry(offer.transferId) {
                it.copy(status = TransferStatus.TRANSFERRING, bytesTransferred = 0L, speedBytesPerSec = 0L)
            }
            transport.sendEncryptedJson(ProtocolCodec.encodeFileAccept(offer.transferId))
        } catch (e: Exception) {
            partFile.delete()
            updateEntry(offer.transferId) {
                it.copy(status = TransferStatus.FAILED, errorReason = e.message ?: "Dosya oluşturulamadı")
            }
            transport.sendEncryptedJson(ProtocolCodec.encodeFileReject(offer.transferId, "Dosya yazılamadı"))
        }
    }

    fun rejectIncomingTransfer(transferId: String) {
        val transport = activeTrustedTransportProvider()
        closeAndDeleteIncomingSession(transferId)
        updateEntry(transferId) {
            it.copy(status = TransferStatus.REJECTED, errorReason = "Reddedildi")
        }
        transport?.sendEncryptedJson(ProtocolCodec.encodeFileReject(transferId, "Kullanıcı tarafından reddedildi"))
    }

    fun cancelTransfer(transferId: String) {
        outgoingJobs.remove(transferId)?.cancel()
        outgoingUris.remove(transferId)
        closeAndDeleteIncomingSession(transferId)
        updateEntry(transferId) {
            it.copy(status = TransferStatus.CANCELLED, errorReason = "İptal edildi")
        }
        activeTrustedTransportProvider()?.sendEncryptedJson(ProtocolCodec.encodeFileCancel(transferId))
    }

    fun handleFileAccept(transferId: String) {
        val uri = outgoingUris[transferId] ?: return
        val transport = activeTrustedTransportProvider() ?: return
        val entry = synchronized(lock) { entriesMap[transferId] } ?: return

        val job = scope.launch(Dispatchers.IO) {
            updateEntry(transferId) {
                it.copy(status = TransferStatus.TRANSFERRING, bytesTransferred = 0L, speedBytesPerSec = 0L)
            }
            val chunkSize = transport.maxFileChunkBytes.coerceIn(16_384, BinaryFileCodec.MAX_CHUNK_SIZE_BYTES)
            val buffer = ByteArray(chunkSize)
            var offset = 0L
            var lastUiUpdateMs = SystemClock.elapsedRealtime()
            var lastSpeedSampleMs = lastUiUpdateMs
            var lastSpeedBytes = 0L
            var currentSpeed = 0L

            try {
                context.contentResolver.openInputStream(uri)?.use { stream ->
                    while (isActive) {
                        val read = stream.read(buffer)
                        if (read <= 0) break

                        // Backpressure: keep outbound queue bounded
                        while (transport.outboundQueueBytes() > transport.maxFileQueueBytes && isActive) {
                            delay(5L)
                        }
                        if (!isActive) throw CancellationException("Transfer cancelled")

                        val frame = BinaryFileCodec.encodeChunkFrame(
                            transferId = transferId,
                            offset = offset,
                            payload = buffer,
                            payloadLength = read,
                        )
                        if (!transport.sendEncryptedBinary(E2eeCrypto.INNER_FILE_CHUNK, frame.toByteArray())) {
                            throw IllegalStateException("Dosya parçası gönderimi başarısız")
                        }
                        offset += read

                        val nowMs = SystemClock.elapsedRealtime()
                        val elapsedSample = nowMs - lastSpeedSampleMs
                        if (elapsedSample >= 250L) {
                            val deltaBytes = offset - lastSpeedBytes
                            currentSpeed = (deltaBytes * 1000L) / elapsedSample.coerceAtLeast(1L)
                            lastSpeedSampleMs = nowMs
                            lastSpeedBytes = offset
                        }
                        if (nowMs - lastUiUpdateMs >= 100L || offset >= entry.fileSize) {
                            lastUiUpdateMs = nowMs
                            updateEntry(transferId) {
                                it.copy(
                                    bytesTransferred = offset,
                                    speedBytesPerSec = currentSpeed,
                                )
                            }
                        }
                    }
                } ?: throw IllegalStateException("Kaynak dosya açılamadı")

                updateEntry(transferId) {
                    it.copy(
                        status = TransferStatus.VERIFYING,
                        bytesTransferred = offset,
                    )
                }
                transport.sendOrderedFileControl(ProtocolCodec.encodeFileComplete(transferId))
            } catch (_: CancellationException) {
                updateEntry(transferId) { it.copy(status = TransferStatus.CANCELLED) }
            } catch (e: Exception) {
                updateEntry(transferId) {
                    it.copy(
                        status = TransferStatus.FAILED,
                        errorReason = e.message ?: "Gönderim hatası",
                    )
                }
                transport.sendEncryptedJson(ProtocolCodec.encodeFileCancel(transferId))
            } finally {
                outgoingJobs.remove(transferId)
            }
        }
        outgoingJobs[transferId] = job
    }

    fun handleFileReject(transferId: String, reason: String) {
        outgoingJobs.remove(transferId)?.cancel()
        outgoingUris.remove(transferId)
        updateEntry(transferId) {
            it.copy(status = TransferStatus.REJECTED, errorReason = reason)
        }
    }

    fun handleFileCancel(transferId: String) {
        outgoingJobs.remove(transferId)?.cancel()
        outgoingUris.remove(transferId)
        closeAndDeleteIncomingSession(transferId)
        updateEntry(transferId) {
            it.copy(status = TransferStatus.CANCELLED, errorReason = "Karşı cihaz iptal etti")
        }
    }

    fun handleBinaryChunk(bytes: ByteString) {
        val chunk: BinaryFileChunk = BinaryFileCodec.decodeChunkFrame(bytes) ?: return
        val session = incomingSessions[chunk.transferId] ?: return
        try {
            if (chunk.offset != session.bytesWritten) {
                throw IllegalStateException("Beklenmeyen parça sırası: ${chunk.offset} != ${session.bytesWritten}")
            }
            if (chunk.payload.isNotEmpty()) {
                session.outputStream.write(chunk.payload)
                session.digest.update(chunk.payload)
                session.bytesWritten += chunk.payload.size
            }
            val nowMs = SystemClock.elapsedRealtime()
            val dt = nowMs - session.lastSpeedSampleElapsedMs
            if (dt >= 200L || session.bytesWritten >= session.offer.fileSize) {
                val speed = if (dt > 0L) {
                    ((session.bytesWritten - session.lastSpeedSampleBytes) * 1000L) / dt
                } else {
                    0L
                }
                session.lastSpeedSampleElapsedMs = nowMs
                session.lastSpeedSampleBytes = session.bytesWritten
                updateEntry(chunk.transferId) {
                    it.copy(
                        bytesTransferred = session.bytesWritten,
                        speedBytesPerSec = speed,
                    )
                }
            }
        } catch (e: Exception) {
            closeAndDeleteIncomingSession(chunk.transferId)
            updateEntry(chunk.transferId) {
                it.copy(status = TransferStatus.FAILED, errorReason = e.message ?: "Yazma hatası")
            }
            val ackTransport = session.sourceTransport?.takeIf { it.isOpen } ?: activeTrustedTransportProvider()
            ackTransport?.sendEncryptedJson(
                ProtocolCodec.encodeFileAck(
                    transferId = chunk.transferId,
                    status = "error",
                    reason = e.message ?: "Yazma hatası",
                ),
            )
        }
    }

    fun handleFileComplete(transferId: String) {
        val session = incomingSessions.remove(transferId) ?: return
        val transport = session.sourceTransport?.takeIf { it.isOpen } ?: activeTrustedTransportProvider()
        try {
            session.outputStream.flush()
            session.outputStream.close()
        } catch (_: Exception) {
        }

        val computedHash = session.digest.digest().joinToString("") { "%02x".format(it) }
        val expectedHash = session.offer.sha256.lowercase()
        val sizeMismatch = session.offer.fileSize >= 0L && session.bytesWritten != session.offer.fileSize
        val hashMismatch = expectedHash.isNotBlank() && computedHash != expectedHash
        if (sizeMismatch || hashMismatch) {
            session.partFile.delete()
            val reason = if (sizeMismatch) {
                "Dosya boyutu eşleşmedi (${session.bytesWritten}/${session.offer.fileSize})"
            } else {
                "SHA-256 doğrulaması eşleşmedi"
            }
            updateEntry(transferId) {
                it.copy(
                    status = TransferStatus.FAILED,
                    errorReason = reason,
                )
            }
            transport?.sendEncryptedJson(
                ProtocolCodec.encodeFileAck(
                    transferId = transferId,
                    status = "checksum_mismatch",
                    reason = reason,
                ),
            )
            return
        }

        try {
            val saved = persistToDownloads(session.partFile, session.offer.fileName, session.offer.mimeType)
            session.partFile.delete()
            updateEntry(transferId) {
                it.copy(
                    status = TransferStatus.COMPLETED,
                    bytesTransferred = session.bytesWritten,
                    savedUri = saved.first,
                    savedDisplayPath = saved.second,
                )
            }
            transport?.sendEncryptedJson(
                ProtocolCodec.encodeFileAck(
                    transferId = transferId,
                    status = "verified",
                    savedPath = saved.second,
                ),
            )
        } catch (e: Exception) {
            session.partFile.delete()
            updateEntry(transferId) {
                it.copy(
                    status = TransferStatus.FAILED,
                    errorReason = e.message ?: "Downloads klasörüne kaydedilemedi",
                )
            }
            transport?.sendEncryptedJson(
                ProtocolCodec.encodeFileAck(
                    transferId = transferId,
                    status = "error",
                    reason = e.message ?: "Kayıt hatası",
                ),
            )
        }
    }

    fun handleFileAck(ack: WsFrame.FileAck) {
        outgoingUris.remove(ack.transferId)
        when (ack.status) {
            "verified" -> updateEntry(ack.transferId) {
                it.copy(
                    status = TransferStatus.COMPLETED,
                    bytesTransferred = it.fileSize,
                    savedDisplayPath = ack.savedPath ?: "Downloads/Senkron",
                )
            }
            "checksum_mismatch", "error" -> updateEntry(ack.transferId) {
                it.copy(
                    status = TransferStatus.FAILED,
                    errorReason = ack.reason ?: "Alıcı doğrulama hatası",
                )
            }
        }
    }

    private fun persistToDownloads(
        partFile: File,
        fileName: String,
        mimeType: String,
    ): Pair<String?, String> {
        val safeName = sanitizeFileName(fileName)
        val customCfg = _customDownloadFolder.value
        val customTreeUri = customCfg.treeUri
        if (customTreeUri != null) {
            val savedCustom = CustomDownloadFolder.writeToCustomTree(
                context = context,
                treeUriString = customTreeUri,
                folderLabel = customCfg.label,
                srcFile = partFile,
                fileName = safeName,
                mimeType = mimeType,
            )
            if (savedCustom != null) {
                return savedCustom.first to savedCustom.second
            }
            // Permission may have been revoked; refresh state cleanly before falling back
            _customDownloadFolder.value = CustomDownloadFolder.loadConfig(context)
        }
        if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.Q) {
            val resolver = context.contentResolver
            val values = ContentValues().apply {
                put(MediaStore.Downloads.DISPLAY_NAME, safeName)
                put(MediaStore.Downloads.MIME_TYPE, mimeType.ifBlank { "application/octet-stream" })
                put(MediaStore.Downloads.RELATIVE_PATH, "${Environment.DIRECTORY_DOWNLOADS}/Senkron")
                put(MediaStore.Downloads.IS_PENDING, 1)
            }
            val itemUri = resolver.insert(MediaStore.Downloads.EXTERNAL_CONTENT_URI, values)
                ?: throw IllegalStateException("MediaStore URI oluşturulamadı")
            try {
                resolver.openOutputStream(itemUri)?.use { out ->
                    FileInputStream(partFile).use { input ->
                        input.copyTo(out, bufferSize = 65_536)
                    }
                    out.flush()
                } ?: throw IllegalStateException("MediaStore çıkış akışı açılamadı")
                val doneValues = ContentValues().apply {
                    put(MediaStore.Downloads.IS_PENDING, 0)
                }
                resolver.update(itemUri, doneValues, null, null)
                return itemUri.toString() to "Downloads/Senkron/$safeName"
            } catch (e: Exception) {
                try {
                    resolver.delete(itemUri, null, null)
                } catch (_: Exception) {
                }
                throw e
            }
        } else {
            val baseDir = context.getExternalFilesDir(Environment.DIRECTORY_DOWNLOADS) ?: context.filesDir
            val senkronDir = File(baseDir, "Senkron").apply { mkdirs() }
            var target = File(senkronDir, safeName)
            var counter = 1
            while (target.exists()) {
                val dot = safeName.lastIndexOf('.')
                val stem = if (dot > 0) safeName.substring(0, dot) else safeName
                val ext = if (dot > 0) safeName.substring(dot) else ""
                target = File(senkronDir, "$stem ($counter)$ext")
                counter++
            }
            FileInputStream(partFile).use { input ->
                FileOutputStream(target).use { out ->
                    input.copyTo(out, bufferSize = 65_536)
                    out.flush()
                }
            }
            val providerUri = try {
                androidx.core.content.FileProvider.getUriForFile(
                    context,
                    "${context.packageName}.fileprovider",
                    target,
                ).toString()
            } catch (_: Exception) {
                null
            }
            return providerUri to target.absolutePath
        }
    }

    private fun closeAndDeleteIncomingSession(transferId: String) {
        val session = incomingSessions.remove(transferId) ?: return
        try {
            session.outputStream.close()
        } catch (_: Exception) {
        }
        session.partFile.delete()
    }

    private fun putEntry(entry: FileTransferEntry) {
        synchronized(lock) {
            entriesMap[entry.transferId] = entry
            saveHistoryAtomicLocked()
        }
        publishTransfers()
    }

    private fun updateEntry(transferId: String, transform: (FileTransferEntry) -> FileTransferEntry) {
        synchronized(lock) {
            val existing = entriesMap[transferId] ?: return
            val updated = transform(existing)
            entriesMap[transferId] = updated
            if (updated.status == TransferStatus.COMPLETED ||
                updated.status == TransferStatus.FAILED ||
                updated.status == TransferStatus.REJECTED ||
                updated.status == TransferStatus.CANCELLED
            ) {
                saveHistoryAtomicLocked()
            }
        }
        publishTransfers()
    }

    private fun publishTransfers() {
        _transfers.value = synchronized(lock) {
            entriesMap.values.sortedByDescending { it.createdAt }
        }
    }

    private fun loadHistory() {
        if (!historyFile.exists()) return
        try {
            val raw = historyFile.readText(Charsets.UTF_8)
            if (raw.isBlank()) return
            val root = JSONObject(raw)
            val arr = root.optJSONArray("transfers") ?: JSONArray()
            synchronized(lock) {
                entriesMap.clear()
                for (i in 0 until arr.length()) {
                    val obj = arr.optJSONObject(i) ?: continue
                    val id = obj.optString("transfer_id", "")
                    val name = obj.optString("file_name", "")
                    if (id.isBlank() || name.isBlank()) continue
                    val statusName = obj.optString("status", TransferStatus.COMPLETED.name)
                    val parsedStatus = runCatching { TransferStatus.valueOf(statusName) }
                        .getOrDefault(TransferStatus.FAILED)
                    // Interrupted active transfers on restart become FAILED
                    val finalStatus = if (parsedStatus == TransferStatus.TRANSFERRING ||
                        parsedStatus == TransferStatus.AWAITING_ACCEPTANCE ||
                        parsedStatus == TransferStatus.PREPARING ||
                        parsedStatus == TransferStatus.VERIFYING
                    ) {
                        TransferStatus.FAILED
                    } else {
                        parsedStatus
                    }
                    entriesMap[id] = FileTransferEntry(
                        transferId = id,
                        fileName = name,
                        fileSize = obj.optLong("file_size", 0L),
                        mimeType = obj.optString("mime_type", "application/octet-stream"),
                        sha256 = obj.optString("sha256", ""),
                        direction = runCatching {
                            TransferDirection.valueOf(obj.optString("direction", TransferDirection.INCOMING.name))
                        }.getOrDefault(TransferDirection.INCOMING),
                        peerName = obj.optString("peer_name", "Masaüstü"),
                        status = finalStatus,
                        bytesTransferred = obj.optLong("bytes_transferred", 0L),
                        createdAt = obj.optLong("created_at", 0L),
                        savedUri = if (obj.isNull("saved_uri")) null else obj.optString("saved_uri", "").takeIf { it.isNotBlank() },
                        savedDisplayPath = if (obj.isNull("saved_display_path")) null else obj.optString("saved_display_path", "").takeIf { it.isNotBlank() },
                        errorReason = if (obj.isNull("error_reason")) null else obj.optString("error_reason", "").takeIf { it.isNotBlank() },
                    )
                }
            }
        } catch (_: Exception) {
        }
    }

    private fun saveHistoryAtomicLocked() {
        val parent = historyFile.parentFile ?: return
        if (!parent.exists()) parent.mkdirs()
        val arr = JSONArray()
        val toSave = entriesMap.values
            .filter {
                it.status == TransferStatus.COMPLETED ||
                    it.status == TransferStatus.FAILED ||
                    it.status == TransferStatus.REJECTED ||
                    it.status == TransferStatus.CANCELLED
            }
            .sortedByDescending { it.createdAt }
            .take(50)
        for (entry in toSave) {
            arr.put(
                JSONObject().apply {
                    put("transfer_id", entry.transferId)
                    put("file_name", entry.fileName)
                    put("file_size", entry.fileSize)
                    put("mime_type", entry.mimeType)
                    put("sha256", entry.sha256)
                    put("direction", entry.direction.name)
                    put("peer_name", entry.peerName)
                    put("status", entry.status.name)
                    put("bytes_transferred", entry.bytesTransferred)
                    put("created_at", entry.createdAt)
                    put("saved_uri", entry.savedUri ?: JSONObject.NULL)
                    put("saved_display_path", entry.savedDisplayPath ?: JSONObject.NULL)
                    put("error_reason", entry.errorReason ?: JSONObject.NULL)
                },
            )
        }
        val root = JSONObject().apply { put("transfers", arr) }
        val tmp = File(parent, "${historyFile.name}.tmp")
        FileOutputStream(tmp).use { fos ->
            fos.write(root.toString().toByteArray(Charsets.UTF_8))
            fos.flush()
            try {
                fos.fd.sync()
            } catch (_: Exception) {
            }
        }
        try {
            Files.move(tmp.toPath(), historyFile.toPath(), StandardCopyOption.REPLACE_EXISTING, StandardCopyOption.ATOMIC_MOVE)
        } catch (_: Exception) {
            if (historyFile.exists()) historyFile.delete()
            if (!tmp.renameTo(historyFile)) {
                tmp.copyTo(historyFile, overwrite = true)
                tmp.delete()
            }
        }
    }

    companion object {
        private const val PREFS_NAME = "senkron_prefs"
        private const val KEY_AUTO_ACCEPT = "auto_accept_files"

        fun sanitizeFileName(name: String): String {
            val base = name.substringAfterLast('/').substringAfterLast('\\').trim()
            return base.ifEmpty { "senkron_dosya" }
        }
    }

    private fun safePartFile(transferId: String): File? {
        val parsedUuid = try {
            UUID.fromString(transferId).toString()
        } catch (_: IllegalArgumentException) {
            return null
        }
        return try {
            val canonicalTempDir = tempDir.canonicalFile
            val candidate = File(canonicalTempDir, "$parsedUuid.part").canonicalFile
            if (candidate.parentFile == canonicalTempDir) candidate else null
        } catch (_: Exception) {
            null
        }
    }
}
