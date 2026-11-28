package com.senkron.app.sync

enum class TransferDirection {
    OUTGOING,
    INCOMING,
}

enum class TransferStatus {
    PREPARING,
    AWAITING_ACCEPTANCE,
    TRANSFERRING,
    VERIFYING,
    COMPLETED,
    REJECTED,
    CANCELLED,
    FAILED,
}

data class FileTransferEntry(
    val transferId: String,
    val fileName: String,
    val fileSize: Long,
    val mimeType: String,
    val sha256: String,
    val direction: TransferDirection,
    val peerName: String,
    val status: TransferStatus,
    val bytesTransferred: Long = 0L,
    val speedBytesPerSec: Long = 0L,
    val createdAt: Long = System.currentTimeMillis(),
    val savedUri: String? = null,
    val savedDisplayPath: String? = null,
    val errorReason: String? = null,
) {
    val progress: Float
        get() = if (fileSize <= 0L) {
            if (status == TransferStatus.COMPLETED) 1f else 0f
        } else {
            (bytesTransferred.toFloat() / fileSize.toFloat()).coerceIn(0f, 1f)
        }
}
