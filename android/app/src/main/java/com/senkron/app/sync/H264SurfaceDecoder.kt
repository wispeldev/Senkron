package com.senkron.app.sync

import android.media.MediaCodec
import android.media.MediaFormat
import android.os.Build
import android.os.SystemClock
import android.view.Surface
import com.senkron.app.protocol.ScreenFrameCodec
import com.senkron.app.protocol.ScreenFramePacket
import okio.ByteString
import java.util.ArrayDeque
import java.util.concurrent.CountDownLatch
import java.util.concurrent.ExecutorService
import java.util.concurrent.Executors
import java.util.concurrent.TimeUnit
import java.util.concurrent.atomic.AtomicBoolean

class H264SurfaceDecoder(
    private val onRequestKeyframe: () -> Unit,
    private val onTelemetry: (width: Int, height: Int, fps: Int) -> Unit,
    private val onFallbackToJpeg: (reason: String) -> Unit,
) {
    private val queueLock = Any()
    private val executorLock = Any()
    private var executor: ExecutorService? = null
    private val queue = ArrayDeque<ByteString>(10)
    private val drainScheduled = AtomicBoolean(false)

    @Volatile
    private var activeSurface: Surface? = null
    private var waitingForConfigOrKeyframe = true
    private var lastKeyframeRequestElapsedMs = 0L

    // Owned exclusively by the single-thread decoder executor
    private var mediaCodec: MediaCodec? = null
    private var configuredSurface: Surface? = null
    private var configuredWidth = 0
    private var configuredHeight = 0
    private var outputWidth = 0
    private var outputHeight = 0
    private var rxFramesInWindow = 0
    private var fpsWindowStartMs = 0L
    private var measuredFps = 0
    private var ptsCounterUs = 0L

    private fun ensureExecutor(): ExecutorService {
        synchronized(executorLock) {
            val current = executor
            if (current != null && !current.isShutdown) return current
            return Executors.newSingleThreadExecutor { r ->
                Thread(r, "senkron_h264_decoder").apply { isDaemon = true }
            }.also { executor = it }
        }
    }

    private fun executeOnDecoder(block: () -> Unit) {
        val exec = ensureExecutor()
        runCatching {
            exec.execute(block)
        }.onFailure {
            if (!exec.isShutdown) throw it
            runCatching { ensureExecutor().execute(block) }
        }
    }

    fun attachSurface(surface: Surface) {
        val changed: Boolean
        synchronized(queueLock) {
            changed = activeSurface !== surface
            activeSurface = surface
            if (changed) {
                waitingForConfigOrKeyframe = true
                queue.clear()
            }
        }
        if (changed) {
            executeOnDecoder {
                if (configuredSurface !== surface) {
                    releaseCodecOnExecutor()
                }
            }
            requestKeyframeThrottled(force = true)
        }
    }

    fun detachSurface(surface: Surface?) {
        val shouldRelease: Boolean
        synchronized(queueLock) {
            if (surface != null && activeSurface !== surface) return
            shouldRelease = activeSurface != null
            activeSurface = null
            waitingForConfigOrKeyframe = true
            queue.clear()
        }
        if (shouldRelease) {
            val exec = synchronized(executorLock) { executor }
            if (exec != null && !exec.isShutdown) {
                val latch = CountDownLatch(1)
                val submitted = runCatching {
                    exec.execute {
                        try {
                            releaseCodecOnExecutor()
                        } finally {
                            latch.countDown()
                        }
                    }
                }.isSuccess
                if (submitted) {
                    runCatching { latch.await(500L, TimeUnit.MILLISECONDS) }
                }
            }
        }
    }

    fun reset() {
        synchronized(queueLock) {
            waitingForConfigOrKeyframe = true
            queue.clear()
        }
        val exec = synchronized(executorLock) { executor } ?: return
        if (exec.isShutdown) return
        runCatching {
            exec.execute {
                measuredFps = 0
                rxFramesInWindow = 0
                fpsWindowStartMs = 0L
                releaseCodecOnExecutor()
            }
        }
    }

    fun shutdown() {
        synchronized(queueLock) {
            activeSurface = null
            waitingForConfigOrKeyframe = true
            queue.clear()
            drainScheduled.set(false)
        }
        val old = synchronized(executorLock) {
            val current = executor
            executor = null
            current
        } ?: return
        if (!old.isShutdown) {
            val latch = CountDownLatch(1)
            val submitted = runCatching {
                old.execute {
                    try {
                        releaseCodecOnExecutor()
                    } finally {
                        latch.countDown()
                    }
                }
            }.isSuccess
            if (submitted) {
                runCatching { latch.await(500L, TimeUnit.MILLISECONDS) }
            }
            old.shutdownNow()
        }
    }

    fun enqueueFrame(bytes: ByteString) {
        var overflowDropped = false
        synchronized(queueLock) {
            if (activeSurface == null) return
            if (queue.size >= 8) {
                // Drop queued inter-frames so latency never accumulates, then snap on next IDR
                queue.clear()
                waitingForConfigOrKeyframe = true
                overflowDropped = true
            }
            queue.addLast(bytes)
        }
        if (overflowDropped) {
            requestKeyframeThrottled(force = false)
        }
        if (drainScheduled.compareAndSet(false, true)) {
            executeOnDecoder { drainLoop() }
        }
    }

    private fun drainLoop() {
        try {
            while (true) {
                val frameBytes = synchronized(queueLock) {
                    if (queue.isEmpty()) {
                        drainScheduled.set(false)
                        null
                    } else {
                        queue.removeFirst()
                    }
                } ?: break

                val packet = ScreenFrameCodec.decodeFrame(frameBytes) ?: continue
                if (packet.codec != ScreenFrameCodec.CODEC_H264 ||
                    packet.source != ScreenFrameCodec.SOURCE_WINDOWS
                ) {
                    continue
                }
                decodePacket(packet)
            }
        } catch (t: Throwable) {
            drainScheduled.set(false)
            handleCodecFailure(t.message ?: "H.264 decoder hatası")
        }
    }

    private fun decodePacket(packet: ScreenFramePacket) {
        val payload = packet.jpegBytes
        if (payload.isEmpty()) return

        val surface = synchronized(queueLock) { activeSurface } ?: return
        if (!surface.isValid) return

        val hasConfigOrKey = ScreenFrameCodec.containsH264ConfigOrKeyframe(payload)
        val hasSps = ScreenFrameCodec.containsH264Sps(payload)
        val evenW = (packet.width and 1.inv()).coerceAtLeast(16)
        val evenH = (packet.height and 1.inv()).coerceAtLeast(16)

        val needsReconfigure = mediaCodec == null ||
            configuredSurface !== surface ||
            configuredWidth != evenW ||
            configuredHeight != evenH

        if (needsReconfigure) {
            if (!hasSps) {
                synchronized(queueLock) { waitingForConfigOrKeyframe = true }
                requestKeyframeThrottled(force = false)
                return
            }
            if (!configureCodecOnExecutor(surface, evenW, evenH)) {
                return
            }
        }

        val needsKey = synchronized(queueLock) { waitingForConfigOrKeyframe }
        if (needsKey && !hasConfigOrKey) {
            requestKeyframeThrottled(force = false)
            return
        }

        val codec = mediaCodec ?: return
        try {
            // Give hardware decoders enough time on keyframes (especially right after codec.start())
            // so the initial SPS+PPS+IDR is never silently discarded.
            val dequeueTimeoutUs = if (hasConfigOrKey) 25_000L else 10_000L
            val inputIdx = codec.dequeueInputBuffer(dequeueTimeoutUs)
            if (inputIdx >= 0) {
                val inputBuf = codec.getInputBuffer(inputIdx)
                if (inputBuf != null && payload.size <= inputBuf.capacity()) {
                    inputBuf.clear()
                    inputBuf.put(payload)
                    ptsCounterUs += 16_667L
                    val flags = if (hasConfigOrKey) MediaCodec.BUFFER_FLAG_KEY_FRAME else 0
                    codec.queueInputBuffer(inputIdx, 0, payload.size, ptsCounterUs, flags)
                    if (needsKey && hasConfigOrKey) {
                        synchronized(queueLock) { waitingForConfigOrKeyframe = false }
                    }
                } else {
                    codec.queueInputBuffer(inputIdx, 0, 0, 0L, 0)
                    synchronized(queueLock) { waitingForConfigOrKeyframe = true }
                    requestKeyframeThrottled(force = false)
                }
            } else {
                // Input buffer unavailable: drop safely and resync on next keyframe rather than
                // feeding broken P-frames into MediaCodec.
                synchronized(queueLock) { waitingForConfigOrKeyframe = true }
                requestKeyframeThrottled(force = false)
            }

            val info = MediaCodec.BufferInfo()
            while (true) {
                val outIdx = codec.dequeueOutputBuffer(info, 0L)
                when {
                    outIdx >= 0 -> {
                        val canRender = synchronized(queueLock) {
                            activeSurface === surface && surface.isValid
                        }
                        codec.releaseOutputBuffer(outIdx, canRender)
                        if (canRender) {
                            val tw = if (outputWidth > 0) outputWidth else configuredWidth
                            val th = if (outputHeight > 0) outputHeight else configuredHeight
                            recordRenderedFrame(tw, th)
                        } else {
                            break
                        }
                    }
                    outIdx == MediaCodec.INFO_OUTPUT_FORMAT_CHANGED -> {
                        val outFmt = codec.outputFormat
                        val hasCrop = outFmt.containsKey("crop-left") &&
                            outFmt.containsKey("crop-right") &&
                            outFmt.containsKey("crop-top") &&
                            outFmt.containsKey("crop-bottom")
                        val fw = if (hasCrop) {
                            outFmt.getInteger("crop-right") - outFmt.getInteger("crop-left") + 1
                        } else {
                            outFmt.getInteger(MediaFormat.KEY_WIDTH)
                        }
                        val fh = if (hasCrop) {
                            outFmt.getInteger("crop-bottom") - outFmt.getInteger("crop-top") + 1
                        } else {
                            outFmt.getInteger(MediaFormat.KEY_HEIGHT)
                        }
                        if (fw > 0 && fh > 0) {
                            outputWidth = fw
                            outputHeight = fh
                        }
                    }
                    else -> break
                }
            }
        } catch (t: Throwable) {
            handleCodecFailure(t.message ?: "H.264 decode başarısız, JPEG yedek açıldı")
        }
    }

    private fun configureCodecOnExecutor(surface: Surface, width: Int, height: Int): Boolean {
        releaseCodecOnExecutor()
        val stillAttached = synchronized(queueLock) { activeSurface === surface && surface.isValid }
        if (!stillAttached) return false

        val codec = tryStartDecoder(surface, width, height, lowLatency = true)
            ?: tryStartDecoder(surface, width, height, lowLatency = false)
        if (codec == null) {
            releaseCodecOnExecutor()
            onFallbackToJpeg("H.264 donanım decoder açılamadı, JPEG kullanılıyor")
            return false
        }
        mediaCodec = codec
        configuredSurface = surface
        configuredWidth = width
        configuredHeight = height
        outputWidth = width
        outputHeight = height
        synchronized(queueLock) { waitingForConfigOrKeyframe = true }
        fpsWindowStartMs = SystemClock.elapsedRealtime()
        rxFramesInWindow = 0
        measuredFps = 0
        return true
    }

    private fun tryStartDecoder(
        surface: Surface,
        width: Int,
        height: Int,
        lowLatency: Boolean,
    ): MediaCodec? {
        var codec: MediaCodec? = null
        return try {
            codec = MediaCodec.createDecoderByType(MediaFormat.MIMETYPE_VIDEO_AVC)
            val format = MediaFormat.createVideoFormat(MediaFormat.MIMETYPE_VIDEO_AVC, width, height).apply {
                setInteger(MediaFormat.KEY_MAX_WIDTH, width)
                setInteger(MediaFormat.KEY_MAX_HEIGHT, height)
                if (lowLatency) {
                    if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.R) {
                        runCatching { setInteger(MediaFormat.KEY_LOW_LATENCY, 1) }
                    }
                    runCatching { setInteger(MediaFormat.KEY_PRIORITY, 0) }
                    runCatching { setInteger(MediaFormat.KEY_OPERATING_RATE, Short.MAX_VALUE.toInt()) }
                    runCatching { setInteger("vendor.qti-ext-dec-low-latency.enable", 1) }
                    runCatching { setInteger("vendor.rtc-ext-dec-low-latency.enable", 1) }
                    runCatching { setInteger("low-latency", 1) }
                }
            }
            codec.configure(format, surface, null, 0)
            runCatching { codec.setVideoScalingMode(MediaCodec.VIDEO_SCALING_MODE_SCALE_TO_FIT) }
            codec.start()
            codec
        } catch (_: Throwable) {
            runCatching { codec?.release() }
            null
        }
    }

    private fun releaseCodecOnExecutor() {
        val codec = mediaCodec
        mediaCodec = null
        configuredSurface = null
        configuredWidth = 0
        configuredHeight = 0
        outputWidth = 0
        outputHeight = 0
        if (codec != null) {
            try {
                codec.stop()
            } catch (_: Exception) {
            }
            try {
                codec.release()
            } catch (_: Exception) {
            }
        }
    }

    private fun handleCodecFailure(reason: String) {
        releaseCodecOnExecutor()
        synchronized(queueLock) {
            waitingForConfigOrKeyframe = true
            queue.clear()
        }
        onFallbackToJpeg(reason)
    }

    private fun requestKeyframeThrottled(force: Boolean) {
        val now = SystemClock.elapsedRealtime()
        val shouldSend = synchronized(queueLock) {
            if (force || (now - lastKeyframeRequestElapsedMs) >= 600L) {
                lastKeyframeRequestElapsedMs = now
                true
            } else {
                false
            }
        }
        if (shouldSend) {
            onRequestKeyframe()
        }
    }

    private fun recordRenderedFrame(width: Int, height: Int) {
        val now = SystemClock.elapsedRealtime()
        if (fpsWindowStartMs == 0L) fpsWindowStartMs = now
        rxFramesInWindow++
        val dt = now - fpsWindowStartMs
        if (dt >= 1000L) {
            measuredFps = ((rxFramesInWindow * 1000L) / dt).toInt()
            rxFramesInWindow = 0
            fpsWindowStartMs = now
        }
        val fpsOut = if (measuredFps > 0) measuredFps else rxFramesInWindow.coerceAtLeast(1)
        onTelemetry(width, height, fpsOut)
    }
}
