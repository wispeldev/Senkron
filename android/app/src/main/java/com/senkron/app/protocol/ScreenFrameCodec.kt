package com.senkron.app.protocol

import okio.ByteString
import okio.ByteString.Companion.toByteString
import java.nio.ByteBuffer
import java.nio.ByteOrder

data class ScreenFramePacket(
    val codec: Int,
    val source: Int,
    val width: Int,
    val height: Int,
    val timestampMs: Long,
    val jpegBytes: ByteArray,
)

object ScreenFrameCodec {
    const val HEADER_SIZE_BYTES = 18
    const val CODEC_JPEG = 1
    const val CODEC_H264 = 2
    const val SOURCE_WINDOWS = 1
    const val SOURCE_ANDROID = 2

    private val MAGIC = byteArrayOf(0x53, 0x4B, 0x53, 0x43) // "SKSC"

    fun isScreenFrame(frame: ByteString): Boolean {
        if (frame.size < HEADER_SIZE_BYTES) return false
        return frame[0] == MAGIC[0] &&
            frame[1] == MAGIC[1] &&
            frame[2] == MAGIC[2] &&
            frame[3] == MAGIC[3]
    }

    fun peekCodec(frame: ByteString): Int {
        if (!isScreenFrame(frame)) return -1
        return frame[4].toInt() and 0xFF
    }

    fun peekSource(frame: ByteString): Int {
        if (!isScreenFrame(frame)) return -1
        return frame[5].toInt() and 0xFF
    }

    fun encodeFrame(
        codec: Int = CODEC_JPEG,
        source: Int = SOURCE_ANDROID,
        width: Int,
        height: Int,
        timestampMs: Long,
        jpegBytes: ByteArray,
    ): ByteString {
        val buf = ByteBuffer.allocate(HEADER_SIZE_BYTES + jpegBytes.size)
            .order(ByteOrder.BIG_ENDIAN)
        buf.put(MAGIC)
        buf.put((codec and 0xFF).toByte())
        buf.put((source and 0xFF).toByte())
        buf.putShort((width and 0xFFFF).toShort())
        buf.putShort((height and 0xFFFF).toShort())
        buf.putLong(timestampMs)
        buf.put(jpegBytes)
        return buf.array().toByteString()
    }

    fun decodeFrame(frame: ByteString): ScreenFramePacket? {
        if (!isScreenFrame(frame)) return null
        val bytes = frame.toByteArray()
        val buf = ByteBuffer.wrap(bytes).order(ByteOrder.BIG_ENDIAN)
        buf.position(4)
        val codec = buf.get().toInt() and 0xFF
        val source = buf.get().toInt() and 0xFF
        val width = buf.short.toInt() and 0xFFFF
        val height = buf.short.toInt() and 0xFFFF
        val timestampMs = buf.long
        val payloadLen = bytes.size - HEADER_SIZE_BYTES
        if (payloadLen <= 0) return null
        val payload = ByteArray(payloadLen)
        buf.get(payload)
        return ScreenFramePacket(
            codec = codec,
            source = source,
            width = width,
            height = height,
            timestampMs = timestampMs,
            jpegBytes = payload,
        )
    }

    /**
     * Scans Annex-B start codes (`00 00 01` or `00 00 00 01`) and returns true
     * if an SPS (7), PPS (8), or IDR keyframe (5) NAL unit is present.
     */
    fun containsH264ConfigOrKeyframe(annexB: ByteArray): Boolean =
        containsH264NalType(annexB) { it == 5 || it == 7 || it == 8 }

    fun containsH264Sps(annexB: ByteArray): Boolean =
        containsH264NalType(annexB) { it == 7 }

    private inline fun containsH264NalType(annexB: ByteArray, predicate: (Int) -> Boolean): Boolean {
        var i = 0
        val n = annexB.size
        while (i + 3 < n) {
            if (annexB[i] == 0.toByte() && annexB[i + 1] == 0.toByte()) {
                val nalIndex = when {
                    annexB[i + 2] == 1.toByte() -> i + 3
                    i + 4 < n && annexB[i + 2] == 0.toByte() && annexB[i + 3] == 1.toByte() -> i + 4
                    else -> -1
                }
                if (nalIndex in 0 until n) {
                    val nalType = annexB[nalIndex].toInt() and 0x1F
                    if (predicate(nalType)) {
                        return true
                    }
                    i = nalIndex + 1
                    continue
                }
            }
            i++
        }
        return false
    }
}
