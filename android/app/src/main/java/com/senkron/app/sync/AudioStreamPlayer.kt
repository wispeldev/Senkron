package com.senkron.app.sync

import android.media.AudioAttributes
import android.media.AudioFormat
import android.media.AudioTrack
import java.nio.ByteBuffer
import java.nio.ByteOrder
import java.util.concurrent.ArrayBlockingQueue
import java.util.concurrent.atomic.AtomicBoolean

/**
 * PROTOCOL.md §10.5 Live Audio Streaming (SKAU 16B Header + Pure Kotlin IMA-ADPCM / PCM16LE -> Low-Latency AudioTrack).
 * Stops AudioTrack completely when audio_control enabled == false.
 */
class AudioStreamPlayer {
    companion object {
        const val HEADER_SIZE = 16
        const val CODEC_IMA_ADPCM = 1
        const val CODEC_PCM16LE = 2

        private val MAGIC = byteArrayOf(0x53, 0x4B, 0x41, 0x55) // "SKAU"

        private val STEP_TABLE = intArrayOf(
            7, 8, 9, 10, 11, 12, 13, 14, 16, 17,
            19, 21, 23, 25, 28, 31, 34, 37, 41, 45,
            50, 55, 60, 66, 73, 80, 88, 97, 107, 118,
            130, 143, 157, 173, 190, 209, 230, 253, 279, 307,
            337, 371, 408, 449, 494, 544, 598, 658, 724, 796,
            876, 963, 1060, 1166, 1282, 1411, 1552, 1707, 1878, 2066,
            2272, 2499, 2749, 3024, 3327, 3660, 4026, 4428, 4871, 5358,
            5894, 6484, 7132, 7845, 8630, 9493, 10442, 11487, 12635, 13899,
            15289, 16818, 18500, 20350, 22385, 24623, 27086, 29794, 32767,
        )

        private val INDEX_TABLE = intArrayOf(
            -1, -1, -1, -1, 2, 4, 6, 8,
            -1, -1, -1, -1, 2, 4, 6, 8,
        )

        fun isSkauFrame(bytes: ByteArray): Boolean {
            return bytes.size >= HEADER_SIZE &&
                bytes[0] == MAGIC[0] &&
                bytes[1] == MAGIC[1] &&
                bytes[2] == MAGIC[2] &&
                bytes[3] == MAGIC[3]
        }

        fun decodeImaAdpcmToPcm16(
            payload: ByteArray,
            channels: Int,
            sampleRate: Int = 48000,
        ): ShortArray? {
            if (channels == 1) {
                if (payload.size < 4) return null
                var pred = ((payload[0].toInt() and 0xFF) or (payload[1].toInt() shl 8)).toShort().toInt()
                var idx = (payload[2].toInt() and 0xFF).coerceIn(0, 88)
                val dataBytes = payload.size - 4
                val maxSamples = 1 + dataBytes * 2
                val frames20ms = sampleRate / 50
                val frames10ms = sampleRate / 100
                val targetSamples = when {
                    frames20ms > 0 && frames20ms % 2 == 0 && dataBytes == frames20ms / 2 -> frames20ms
                    frames10ms > 0 && frames10ms % 2 == 0 && dataBytes == frames10ms / 2 -> frames10ms
                    else -> maxSamples
                }
                val out = ShortArray(targetSamples)
                out[0] = pred.toShort()
                var outPos = 1
                for (i in 4 until payload.size) {
                    val b = payload[i].toInt() and 0xFF
                    if (outPos < targetSamples) {
                        val packed = stepImaPacked(pred, idx, b and 0x0F)
                        pred = packed.toInt()
                        idx = (packed ushr 32).toInt()
                        out[outPos++] = pred.toShort()
                    }
                    if (outPos < targetSamples) {
                        val packed = stepImaPacked(pred, idx, (b ushr 4) and 0x0F)
                        pred = packed.toInt()
                        idx = (packed ushr 32).toInt()
                        out[outPos++] = pred.toShort()
                    }
                }
                return out
            } else if (channels == 2) {
                if (payload.size < 8) return null
                var predL = ((payload[0].toInt() and 0xFF) or (payload[1].toInt() shl 8)).toShort().toInt()
                var idxL = (payload[2].toInt() and 0xFF).coerceIn(0, 88)
                var predR = ((payload[4].toInt() and 0xFF) or (payload[5].toInt() shl 8)).toShort().toInt()
                var idxR = (payload[6].toInt() and 0xFF).coerceIn(0, 88)

                val dataBytes = payload.size - 8
                val out = ShortArray((1 + dataBytes) * 2)
                out[0] = predL.toShort()
                out[1] = predR.toShort()
                var outPos = 2
                for (i in 8 until payload.size) {
                    val b = payload[i].toInt() and 0xFF
                    val packedL = stepImaPacked(predL, idxL, b and 0x0F)
                    predL = packedL.toInt()
                    idxL = (packedL ushr 32).toInt()
                    val packedR = stepImaPacked(predR, idxR, (b ushr 4) and 0x0F)
                    predR = packedR.toInt()
                    idxR = (packedR ushr 32).toInt()
                    out[outPos++] = predL.toShort()
                    out[outPos++] = predR.toShort()
                }
                return out
            }
            return null
        }

        /** Zero-allocation IMA-ADPCM step: low 32 bits = predictor, high 32 bits = stepIndex. */
        private fun stepImaPacked(predictor: Int, stepIndex: Int, nibble: Int): Long {
            val step = STEP_TABLE[stepIndex]
            var diff = step shr 3
            if ((nibble and 4) != 0) diff += step
            if ((nibble and 2) != 0) diff += step shr 1
            if ((nibble and 1) != 0) diff += step shr 2
            var nextPred = if ((nibble and 8) != 0) predictor - diff else predictor + diff
            if (nextPred > 32767) nextPred = 32767 else if (nextPred < -32768) nextPred = -32768
            val nextIdx = (stepIndex + INDEX_TABLE[nibble and 0x0F]).coerceIn(0, 88)
            return (nextPred.toLong() and 0xFFFFFFFFL) or (nextIdx.toLong() shl 32)
        }
    }

    private data class DecodedAudioPacket(
        val sampleRate: Int,
        val channels: Int,
        val samples: ShortArray,
    )

    private val enabled = AtomicBoolean(false)
    private val queue = ArrayBlockingQueue<DecodedAudioPacket>(6)
    private val lifecycleLock = Any()
    private val trackLock = Any()
    private val writeLock = Any()

    private var audioTrack: AudioTrack? = null
    private var configuredRate = 0
    private var configuredChannels = 0
    @Volatile
    private var playbackThread: Thread? = null

    fun setEnabled(enable: Boolean) {
        synchronized(lifecycleLock) {
            if (enable) {
                if (enabled.compareAndSet(false, true)) {
                    startWriterThread()
                }
            } else {
                stopLocked()
            }
        }
    }

    fun stop() {
        synchronized(lifecycleLock) {
            stopLocked()
        }
    }

    private fun stopLocked() {
        enabled.set(false)
        queue.clear()
        val prevThread = playbackThread
        playbackThread = null
        synchronized(trackLock) {
            runCatching { audioTrack?.pause() }
            runCatching { audioTrack?.flush() }
            runCatching { audioTrack?.stop() }
        }
        if (prevThread != null && Thread.currentThread() !== prevThread) {
            prevThread.interrupt()
            runCatching { prevThread.join(300L) }
        }
        synchronized(writeLock) {
            releaseTrack()
        }
    }

    fun handleSkauFrame(bytes: ByteArray) {
        if (!enabled.get() || !isSkauFrame(bytes)) return
        val bb = ByteBuffer.wrap(bytes).order(ByteOrder.BIG_ENDIAN)
        bb.position(4)
        val codec = bb.get().toInt() and 0xFF
        val channels = bb.get().toInt() and 0xFF
        val sampleRate = (bb.short.toInt() and 0xFFFF).coerceIn(8000, 96000)
        bb.long // timestamp_ms
        if (channels !in 1..2) return

        val payloadLen = bytes.size - HEADER_SIZE
        if (payloadLen <= 0) return
        val payload = ByteArray(payloadLen)
        bb.get(payload)

        val pcm: ShortArray = when (codec) {
            CODEC_IMA_ADPCM -> decodeImaAdpcmToPcm16(payload, channels, sampleRate) ?: return
            CODEC_PCM16LE -> {
                val count = payload.size / 2
                if (count <= 0) return
                val out = ShortArray(count)
                val le = ByteBuffer.wrap(payload).order(ByteOrder.LITTLE_ENDIAN)
                for (i in 0 until count) out[i] = le.short
                out
            }
            else -> return
        }

        val packet = DecodedAudioPacket(sampleRate, channels, pcm)
        while (!queue.offer(packet)) {
            queue.poll()
        }
    }

    private fun startWriterThread() {
        if (playbackThread?.isAlive == true) return
        playbackThread = Thread({
            while (enabled.get() && !Thread.currentThread().isInterrupted) {
                val pkt = try {
                    queue.take()
                } catch (_: InterruptedException) {
                    break
                }
                if (!enabled.get()) break
                synchronized(writeLock) {
                    if (!enabled.get()) return@synchronized
                    val track = ensureTrack(pkt.sampleRate, pkt.channels) ?: return@synchronized
                    runCatching {
                        track.write(pkt.samples, 0, pkt.samples.size, AudioTrack.WRITE_BLOCKING)
                    }
                }
            }
        }, "senkron_audio_play").apply {
            isDaemon = true
            start()
        }
    }

    private fun ensureTrack(sampleRate: Int, channels: Int): AudioTrack? {
        synchronized(trackLock) {
            if (!enabled.get()) return null
            val existing = audioTrack
            if (existing != null && configuredRate == sampleRate && configuredChannels == channels) {
                return existing
            }
            releaseTrackLocked()

            val channelMask = if (channels == 1) {
                AudioFormat.CHANNEL_OUT_MONO
            } else {
                AudioFormat.CHANNEL_OUT_STEREO
            }
            val minBuf = AudioTrack.getMinBufferSize(sampleRate, channelMask, AudioFormat.ENCODING_PCM_16BIT)
                .coerceAtLeast(sampleRate / 25 * channels * 2)
            val targetBuf = maxOf(minBuf, (sampleRate / 50) * channels * 2 * 4)

            val track = runCatching {
                AudioTrack.Builder()
                    .setAudioAttributes(
                        AudioAttributes.Builder()
                            .setUsage(AudioAttributes.USAGE_MEDIA)
                            .setContentType(AudioAttributes.CONTENT_TYPE_MOVIE)
                            .build(),
                    )
                    .setAudioFormat(
                        AudioFormat.Builder()
                            .setEncoding(AudioFormat.ENCODING_PCM_16BIT)
                            .setSampleRate(sampleRate)
                            .setChannelMask(channelMask)
                            .build(),
                    )
                    .setBufferSizeInBytes(targetBuf)
                    .setTransferMode(AudioTrack.MODE_STREAM)
                    .setPerformanceMode(AudioTrack.PERFORMANCE_MODE_LOW_LATENCY)
                    .build()
            }.getOrNull() ?: return null

            track.play()
            audioTrack = track
            configuredRate = sampleRate
            configuredChannels = channels
            return track
        }
    }

    private fun releaseTrack() {
        synchronized(trackLock) {
            releaseTrackLocked()
        }
    }

    private fun releaseTrackLocked() {
        val old = audioTrack
        audioTrack = null
        configuredRate = 0
        configuredChannels = 0
        if (old != null) {
            runCatching { old.pause() }
            runCatching { old.flush() }
            runCatching { old.stop() }
            runCatching { old.release() }
        }
    }
}
