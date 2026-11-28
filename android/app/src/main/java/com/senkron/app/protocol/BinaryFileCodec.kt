package com.senkron.app.protocol

import okio.ByteString
import okio.ByteString.Companion.toByteString
import java.nio.ByteBuffer
import java.nio.ByteOrder
import java.security.MessageDigest
import java.util.UUID

data class BinaryFileChunk(
    val transferId: String,
    val offset: Long,
    val payload: ByteArray,
)

object BinaryFileCodec {
    const val HEADER_SIZE_BYTES = 24
    const val MAX_CHUNK_SIZE_BYTES = 262_144 // 256 KiB

    fun encodeChunkFrame(
        transferId: String,
        offset: Long,
        payload: ByteArray,
        payloadLength: Int = payload.size,
    ): ByteString {
        require(payloadLength in 0..MAX_CHUNK_SIZE_BYTES) {
            "Chunk payload exceeds max 256 KiB: $payloadLength"
        }
        val uuid = UUID.fromString(transferId)
        val buf = ByteBuffer.allocate(HEADER_SIZE_BYTES + payloadLength)
            .order(ByteOrder.BIG_ENDIAN)
        buf.putLong(uuid.mostSignificantBits)
        buf.putLong(uuid.leastSignificantBits)
        buf.putLong(offset)
        buf.put(payload, 0, payloadLength)
        return buf.array().toByteString()
    }

    fun decodeChunkFrame(frame: ByteString): BinaryFileChunk? {
        if (frame.size < HEADER_SIZE_BYTES) return null
        val bytes = frame.toByteArray()
        val buf = ByteBuffer.wrap(bytes).order(ByteOrder.BIG_ENDIAN)
        val msb = buf.long
        val lsb = buf.long
        val offset = buf.long
        if (offset < 0L) return null
        val payloadLen = bytes.size - HEADER_SIZE_BYTES
        if (payloadLen > MAX_CHUNK_SIZE_BYTES) return null
        val payload = ByteArray(payloadLen)
        buf.get(payload)
        val uuid = UUID(msb, lsb)
        return BinaryFileChunk(
            transferId = uuid.toString(),
            offset = offset,
            payload = payload,
        )
    }

    fun sha256Hex(bytes: ByteArray): String {
        val digest = MessageDigest.getInstance("SHA-256").digest(bytes)
        return digest.joinToString("") { "%02x".format(it) }
    }
}
