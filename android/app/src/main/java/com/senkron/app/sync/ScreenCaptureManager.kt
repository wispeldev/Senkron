package com.senkron.app.sync

import android.content.Context
import android.content.Intent
import android.graphics.Bitmap
import android.graphics.Canvas
import android.graphics.PixelFormat
import android.graphics.Rect
import android.hardware.display.DisplayManager
import android.hardware.display.VirtualDisplay
import android.media.ImageReader
import android.media.MediaCodec
import android.media.MediaCodecInfo
import android.media.MediaFormat
import android.media.projection.MediaProjection
import android.media.projection.MediaProjectionManager
import android.os.Build
import android.os.Bundle
import android.os.Handler
import android.os.HandlerThread
import android.os.SystemClock
import android.util.DisplayMetrics
import android.view.Surface
import android.view.WindowManager
import com.senkron.app.protocol.ScreenFrameCodec
import okio.ByteString
import java.io.ByteArrayOutputStream
import java.nio.ByteBuffer
import kotlin.math.roundToInt

class ScreenCaptureManager(
    private val context: Context,
    private val activeTrustedTransportProvider: () -> SyncSessionTransport?,
    private val onCaptureStateChanged: (
        active: Boolean,
        width: Int,
        height: Int,
        fps: Int,
        codec: String,
        bitrateKbps: Int,
        message: String?,
    ) -> Unit,
) {
    private val lock = Any()
    private val bitmapLock = Any()
    private var mediaProjection: MediaProjection? = null
    private var virtualDisplay: VirtualDisplay? = null
    private var imageReader: ImageReader? = null
    private var captureThread: HandlerThread? = null
    private var captureHandler: Handler? = null
    private var projectionCallback: MediaProjection.Callback? = null

    private var h264Encoder: MediaCodec? = null
    private var h264InputSurface: Surface? = null
    private var h264DrainThread: Thread? = null
    @Volatile
    private var cachedSpsPps: ByteArray? = null
    @Volatile
    private var pendingSyncOnRecovery = false

    @Volatile
    private var running = false
    @Volatile
    private var activeCodec = "h264"
    private var lastFrameSentElapsedMs = 0L
    private var lastFrameHash: Long? = null
    private var targetMinIntervalMs = 33L
    private var jpegQuality = 76
    private var captureWidth = 900
    private var captureHeight = 1600
    private var targetFps = 60
    private var targetBitrateKbps = 7000

    private val reusableJpegStream = ByteArrayOutputStream(98_304)
    private var reusableRawBitmap: Bitmap? = null
    private var reusableCroppedBitmap: Bitmap? = null
    private var reusableCropCanvas: Canvas? = null
    private val reusableCropSrcRect = Rect()
    private val reusableCropDstRect = Rect()

    private var sentFramesInWindow = 0
    private var fpsWindowStartMs = 0L
    private var measuredFps = 0

    fun isRunning(): Boolean = running

    fun currentMeasuredFps(): Int = measuredFps

    fun currentCodec(): String = activeCodec

    fun currentBitrateKbps(): Int = targetBitrateKbps

    fun updateBitrateLive(bitrateKbps: Int): Boolean {
        val clamped = bitrateKbps.coerceIn(300, 20_000)
        synchronized(lock) {
            if (!running || activeCodec != "h264") return false
            if (targetBitrateKbps == clamped) return true
            val encoder = h264Encoder ?: return false
            targetBitrateKbps = clamped
            return try {
                val params = Bundle().apply {
                    putInt(MediaCodec.PARAMETER_KEY_VIDEO_BITRATE, clamped * 1000)
                }
                encoder.setParameters(params)
                true
            } catch (_: Exception) {
                false
            }
        }
    }

    fun startCapture(
        resultCode: Int,
        data: Intent,
        fps: Int = 60,
        maxWidth: Int = 900,
        quality: Int = 76,
        codec: String = "h264",
        bitrateKbps: Int = 7000,
    ) {
        stopCapture(notify = false)
        var notifyW = 0
        var notifyH = 0
        var notifyFps = 0
        var notifyCodec = "jpeg"
        var notifyBitrate = targetBitrateKbps
        var notifyMsg: String? = null

        synchronized(lock) {
            val mgr = context.getSystemService(Context.MEDIA_PROJECTION_SERVICE) as? MediaProjectionManager
                ?: return
            val projection = mgr.getMediaProjection(resultCode, data) ?: return

            val (realW, realH, densityDpi) = readDisplayMetrics()
            val clampedMaxW = maxWidth.coerceIn(320, 1280)
            val scale = if (realW > clampedMaxW) clampedMaxW.toFloat() / realW.toFloat() else 1f
            val targetW = ((realW * scale).roundToInt() and 1.inv()).coerceAtLeast(320)
            val targetH = ((realH * scale).roundToInt() and 1.inv()).coerceAtLeast(320)

            captureWidth = targetW
            captureHeight = targetH
            targetFps = fps.coerceIn(5, 60)
            jpegQuality = quality.coerceIn(30, 90)
            targetBitrateKbps = bitrateKbps.coerceIn(300, 20_000)
            lastFrameSentElapsedMs = 0L
            lastFrameHash = null
            sentFramesInWindow = 0
            fpsWindowStartMs = SystemClock.elapsedRealtime()
            measuredFps = 0
            cachedSpsPps = null
            pendingSyncOnRecovery = false

            val thread = HandlerThread("senkron_screen_capture").apply { start() }
            val handler = Handler(thread.looper)
            captureThread = thread
            captureHandler = handler

            val cb = object : MediaProjection.Callback() {
                override fun onStop() {
                    stopCapture(notify = true)
                }
            }
            projectionCallback = cb
            projection.registerCallback(cb, handler)

            mediaProjection = projection
            running = true

            val startedH264 = if (codec != "jpeg") {
                startH264PipelineLocked(projection, targetW, targetH, densityDpi, handler)
            } else {
                false
            }

            if (startedH264) {
                activeCodec = "h264"
                notifyW = targetW
                notifyH = targetH
                notifyFps = targetFps
                notifyCodec = "h264"
                notifyBitrate = targetBitrateKbps
                notifyMsg = "Telefon ekranı paylaşılıyor (H.264 HW)"
            } else {
                activeCodec = "jpeg"
                val jpegFps = targetFps.coerceIn(5, 30)
                targetFps = jpegFps
                targetMinIntervalMs = (1000L / jpegFps).coerceAtLeast(30L)
                startJpegPipelineLocked(projection, targetW, targetH, densityDpi, handler)
                notifyW = targetW
                notifyH = targetH
                notifyFps = jpegFps
                notifyCodec = "jpeg"
                notifyBitrate = targetBitrateKbps
                notifyMsg = "Telefon ekranı paylaşılıyor (JPEG)"
            }
        }
        val msg = notifyMsg ?: return
        onCaptureStateChanged(true, notifyW, notifyH, notifyFps, notifyCodec, notifyBitrate, msg)
    }

    fun updateStreamConfig(
        fps: Int,
        maxWidth: Int,
        quality: Int,
        codec: String = activeCodec,
        bitrateKbps: Int = targetBitrateKbps,
    ): Boolean {
        val notifyW: Int
        val notifyH: Int
        val notifyFps: Int
        val notifyCodec: String
        val notifyBitrate: Int
        synchronized(lock) {
            val projection = mediaProjection ?: return false
            val handler = captureHandler ?: return false
            if (!running) return false

            val (realW, realH, densityDpi) = readDisplayMetrics()
            val clampedMaxW = maxWidth.coerceIn(320, 1280)
            val scale = if (realW > clampedMaxW) clampedMaxW.toFloat() / realW.toFloat() else 1f
            val targetW = ((realW * scale).roundToInt() and 1.inv()).coerceAtLeast(320)
            val targetH = ((realH * scale).roundToInt() and 1.inv()).coerceAtLeast(320)

            val prevFps = targetFps
            val prevCodec = activeCodec
            targetFps = fps.coerceIn(5, 60)
            jpegQuality = quality.coerceIn(30, 90)
            targetBitrateKbps = bitrateKbps.coerceIn(300, 20_000)
            lastFrameSentElapsedMs = 0L
            lastFrameHash = null

            val needPipelineRebuild = targetW != captureWidth ||
                targetH != captureHeight ||
                codec != prevCodec ||
                (prevCodec == "h264" && targetFps != prevFps)

            if (needPipelineRebuild) {
                teardownPipelinesLocked()
                captureWidth = targetW
                captureHeight = targetH
                val startedH264 = if (codec != "jpeg") {
                    startH264PipelineLocked(projection, targetW, targetH, densityDpi, handler)
                } else {
                    false
                }
                if (startedH264) {
                    activeCodec = "h264"
                } else {
                    activeCodec = "jpeg"
                    val jpegFps = targetFps.coerceIn(5, 30)
                    targetFps = jpegFps
                    targetMinIntervalMs = (1000L / jpegFps).coerceAtLeast(30L)
                    startJpegPipelineLocked(projection, targetW, targetH, densityDpi, handler)
                }
            } else if (activeCodec == "h264") {
                try {
                    val b = Bundle().apply {
                        putInt(MediaCodec.PARAMETER_KEY_VIDEO_BITRATE, targetBitrateKbps * 1000)
                    }
                    h264Encoder?.setParameters(b)
                } catch (_: Exception) {
                }
            } else {
                targetMinIntervalMs = (1000L / targetFps.coerceIn(5, 30)).coerceAtLeast(30L)
            }

            notifyW = captureWidth
            notifyH = captureHeight
            notifyFps = targetFps
            notifyCodec = activeCodec
            notifyBitrate = targetBitrateKbps
        }
        onCaptureStateChanged(
            true,
            notifyW,
            notifyH,
            notifyFps,
            notifyCodec,
            notifyBitrate,
            "Telefon ekranı paylaşılıyor",
        )
        return true
    }

    fun requestSyncFrame() = requestKeyFrame()

    fun requestKeyFrame() {
        synchronized(lock) {
            if (!running || activeCodec != "h264") return
            val encoder = h264Encoder ?: return
            try {
                val params = Bundle().apply {
                    putInt(MediaCodec.PARAMETER_KEY_REQUEST_SYNC_FRAME, 0)
                }
                encoder.setParameters(params)
            } catch (_: Exception) {
            }
        }
    }

    fun stopCapture(notify: Boolean = true) {
        val wasRunning: Boolean
        synchronized(lock) {
            wasRunning = running
            running = false
            measuredFps = 0
            teardownPipelinesLocked()
            try {
                projectionCallback?.let { mediaProjection?.unregisterCallback(it) }
            } catch (_: Exception) {
            }
            projectionCallback = null
            try {
                mediaProjection?.stop()
            } catch (_: Exception) {
            }
            mediaProjection = null
            try {
                captureThread?.quitSafely()
            } catch (_: Exception) {
            }
            captureThread = null
            captureHandler = null
        }
        if (wasRunning && notify) {
            onCaptureStateChanged(false, captureWidth, captureHeight, 0, activeCodec, targetBitrateKbps, "Ekran paylaşımı durduruldu")
        }
    }

    private fun startH264PipelineLocked(
        projection: MediaProjection,
        width: Int,
        height: Int,
        densityDpi: Int,
        handler: Handler,
    ): Boolean {
        var encoder: MediaCodec? = null
        var surface: Surface? = null
        return try {
            val started = tryStartH264Encoder(width, height, targetFps, targetBitrateKbps, lowLatency = true)
                ?: tryStartH264Encoder(width, height, targetFps, targetBitrateKbps, lowLatency = false)
                ?: return false
            encoder = started.first
            surface = started.second
            val vd = projection.createVirtualDisplay(
                "SenkronScreen",
                width,
                height,
                densityDpi,
                DisplayManager.VIRTUAL_DISPLAY_FLAG_AUTO_MIRROR,
                surface,
                null,
                handler,
            )
            h264Encoder = encoder
            h264InputSurface = surface
            virtualDisplay = vd
            cachedSpsPps = null
            pendingSyncOnRecovery = false

            val drain = Thread({
                drainH264EncoderLoop(encoder, width, height)
            }, "senkron_h264_enc").apply {
                isDaemon = true
                start()
            }
            h264DrainThread = drain
            true
        } catch (_: Throwable) {
            if (h264Encoder == null) {
                runCatching { encoder?.stop() }
                runCatching { encoder?.release() }
            }
            if (h264InputSurface == null) {
                runCatching { surface?.release() }
            }
            teardownPipelinesLocked()
            false
        }
    }

    private fun tryStartH264Encoder(
        width: Int,
        height: Int,
        fps: Int,
        bitrateKbps: Int,
        lowLatency: Boolean,
    ): Pair<MediaCodec, Surface>? {
        val bitrateModes = if (lowLatency) {
            intArrayOf(
                MediaCodecInfo.EncoderCapabilities.BITRATE_MODE_CBR,
                MediaCodecInfo.EncoderCapabilities.BITRATE_MODE_VBR,
            )
        } else {
            intArrayOf(MediaCodecInfo.EncoderCapabilities.BITRATE_MODE_VBR)
        }
        for (bitrateMode in bitrateModes) {
            var encoder: MediaCodec? = null
            var surface: Surface? = null
            try {
                encoder = MediaCodec.createEncoderByType(MediaFormat.MIMETYPE_VIDEO_AVC)
                val format = MediaFormat.createVideoFormat(MediaFormat.MIMETYPE_VIDEO_AVC, width, height).apply {
                    setInteger(MediaFormat.KEY_COLOR_FORMAT, MediaCodecInfo.CodecCapabilities.COLOR_FormatSurface)
                    setInteger(MediaFormat.KEY_BIT_RATE, bitrateKbps * 1000)
                    setInteger(MediaFormat.KEY_FRAME_RATE, fps)
                    setInteger(MediaFormat.KEY_I_FRAME_INTERVAL, 2)
                    setInteger(MediaFormat.KEY_BITRATE_MODE, bitrateMode)
                    if (lowLatency) {
                        if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.R) {
                            runCatching { setInteger(MediaFormat.KEY_LOW_LATENCY, 1) }
                        }
                        if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.Q) {
                            runCatching { setInteger(MediaFormat.KEY_MAX_B_FRAMES, 0) }
                        }
                        runCatching { setInteger(MediaFormat.KEY_PRIORITY, 0) }
                        runCatching { setInteger(MediaFormat.KEY_OPERATING_RATE, fps.coerceAtLeast(60)) }
                        runCatching { setLong(MediaFormat.KEY_REPEAT_PREVIOUS_FRAME_AFTER, 100_000L) }
                        runCatching { setInteger("vendor.qti-ext-enc-low-latency.enable", 1) }
                    }
                }
                encoder.configure(format, null, null, MediaCodec.CONFIGURE_FLAG_ENCODE)
                surface = encoder.createInputSurface()
                encoder.start()
                return encoder to surface
            } catch (_: Throwable) {
                runCatching { surface?.release() }
                runCatching { encoder?.release() }
            }
        }
        return null
    }

    private fun drainH264EncoderLoop(encoder: MediaCodec, width: Int, height: Int) {
        val info = MediaCodec.BufferInfo()
        while (running && activeCodec == "h264" && h264Encoder === encoder) {
            val outIdx = try {
                encoder.dequeueOutputBuffer(info, 12_000L)
            } catch (_: Throwable) {
                break
            }
            if (outIdx < 0) continue

            try {
                if ((info.flags and MediaCodec.BUFFER_FLAG_END_OF_STREAM) != 0) {
                    encoder.releaseOutputBuffer(outIdx, false)
                    break
                }
                val buf = encoder.getOutputBuffer(outIdx)
                if (buf == null || info.size <= 0) {
                    encoder.releaseOutputBuffer(outIdx, false)
                    continue
                }
                buf.position(info.offset)
                buf.limit(info.offset + info.size)
                val rawBytes = ByteArray(info.size)
                buf.get(rawBytes)
                encoder.releaseOutputBuffer(outIdx, false)

                val isConfig = (info.flags and MediaCodec.BUFFER_FLAG_CODEC_CONFIG) != 0
                val isKeyFrame = (info.flags and MediaCodec.BUFFER_FLAG_KEY_FRAME) != 0
                if (isConfig) {
                    cachedSpsPps = rawBytes
                    if (!isKeyFrame) {
                        continue
                    }
                }

                val transport = activeTrustedTransportProvider() ?: continue
                if (transport.outboundQueueBytes() > transport.maxH264QueueBytes) {
                    if (isKeyFrame) {
                        pendingSyncOnRecovery = true
                    }
                    continue
                }
                if (pendingSyncOnRecovery) {
                    pendingSyncOnRecovery = false
                    requestKeyFrame()
                }

                val spsPps = cachedSpsPps
                val payload = if (isKeyFrame && spsPps != null && !ScreenFrameCodec.containsH264Sps(rawBytes)) {
                    ByteArray(spsPps.size + rawBytes.size).also { combined ->
                        System.arraycopy(spsPps, 0, combined, 0, spsPps.size)
                        System.arraycopy(rawBytes, 0, combined, spsPps.size, rawBytes.size)
                    }
                } else {
                    rawBytes
                }

                val frame = ScreenFrameCodec.encodeFrame(
                    codec = ScreenFrameCodec.CODEC_H264,
                    source = ScreenFrameCodec.SOURCE_ANDROID,
                    width = width,
                    height = height,
                    timestampMs = System.currentTimeMillis(),
                    jpegBytes = payload,
                )
                if (transport.sendEncryptedBinary(E2eeCrypto.INNER_SKSC, frame.toByteArray())) {
                    val nowElapsed = SystemClock.elapsedRealtime()
                    sentFramesInWindow++
                    val dt = nowElapsed - fpsWindowStartMs
                    if (dt >= 1000L) {
                        measuredFps = ((sentFramesInWindow * 1000L) / dt).toInt()
                        sentFramesInWindow = 0
                        fpsWindowStartMs = nowElapsed
                    }
                }
            } catch (_: Throwable) {
            }
        }
    }

    private fun startJpegPipelineLocked(
        projection: MediaProjection,
        width: Int,
        height: Int,
        densityDpi: Int,
        handler: Handler,
    ) {
        val reader = ImageReader.newInstance(width, height, PixelFormat.RGBA_8888, 2)
        imageReader = reader
        reader.setOnImageAvailableListener({ r ->
            onImageAvailable(r)
        }, handler)
        virtualDisplay = projection.createVirtualDisplay(
            "SenkronScreen",
            width,
            height,
            densityDpi,
            DisplayManager.VIRTUAL_DISPLAY_FLAG_AUTO_MIRROR,
            reader.surface,
            null,
            handler,
        )
    }

    private fun teardownPipelinesLocked() {
        try {
            imageReader?.setOnImageAvailableListener(null, null)
        } catch (_: Exception) {
        }
        try {
            virtualDisplay?.release()
        } catch (_: Exception) {
        }
        virtualDisplay = null
        try {
            imageReader?.close()
        } catch (_: Exception) {
        }
        imageReader = null
        val prevDrain = h264DrainThread
        h264DrainThread = null
        val prevEncoder = h264Encoder
        h264Encoder = null
        if (prevDrain != null && Thread.currentThread() !== prevDrain) {
            runCatching {
                prevDrain.interrupt()
                prevDrain.join(250L)
            }
        }
        try {
            prevEncoder?.stop()
        } catch (_: Exception) {
        }
        try {
            prevEncoder?.release()
        } catch (_: Exception) {
        }
        try {
            h264InputSurface?.release()
        } catch (_: Exception) {
        }
        h264InputSurface = null
        cachedSpsPps = null
        pendingSyncOnRecovery = false
        synchronized(bitmapLock) {
            try {
                reusableRawBitmap?.recycle()
            } catch (_: Exception) {
            }
            reusableRawBitmap = null
            try {
                reusableCroppedBitmap?.recycle()
            } catch (_: Exception) {
            }
            reusableCroppedBitmap = null
            reusableCropCanvas = null
        }
    }

    private fun onImageAvailable(reader: ImageReader) {
        if (!running || activeCodec != "jpeg") return
        val image = try {
            reader.acquireLatestImage()
        } catch (_: Exception) {
            null
        } ?: return

        try {
            val nowElapsed = SystemClock.elapsedRealtime()
            if (nowElapsed - lastFrameSentElapsedMs < targetMinIntervalMs) {
                return
            }
            val transport = activeTrustedTransportProvider() ?: return
            if (transport.outboundQueueBytes() > transport.maxJpegQueueBytes) {
                return
            }

            val plane = image.planes.firstOrNull() ?: return
            val buffer = plane.buffer
            val frameHash = computeSampledFnv1a(buffer)
            val prevHash = lastFrameHash
            if (prevHash != null && prevHash == frameHash && (nowElapsed - lastFrameSentElapsedMs) < 1000L) {
                return
            }

            val pixelStride = plane.pixelStride
            val rowStride = plane.rowStride
            val rowPadding = rowStride - pixelStride * captureWidth
            val paddedWidth = captureWidth + (rowPadding / pixelStride.coerceAtLeast(1))

            val jpegBytes = synchronized(bitmapLock) {
                if (!running || activeCodec != "jpeg") return
                buffer.rewind()
                val rawBitmap = ensureRawBitmap(paddedWidth, captureHeight)
                rawBitmap.copyPixelsFromBuffer(buffer)
                val encodeBitmap = if (paddedWidth != captureWidth) {
                    val cropped = ensureCroppedBitmap(captureWidth, captureHeight)
                    reusableCropSrcRect.set(0, 0, captureWidth, captureHeight)
                    reusableCropDstRect.set(0, 0, captureWidth, captureHeight)
                    reusableCropCanvas?.drawBitmap(rawBitmap, reusableCropSrcRect, reusableCropDstRect, null)
                    cropped
                } else {
                    rawBitmap
                }

                reusableJpegStream.reset()
                encodeBitmap.compress(Bitmap.CompressFormat.JPEG, jpegQuality, reusableJpegStream)
                reusableJpegStream.toByteArray()
            }

            val frame: ByteString = ScreenFrameCodec.encodeFrame(
                codec = ScreenFrameCodec.CODEC_JPEG,
                source = ScreenFrameCodec.SOURCE_ANDROID,
                width = captureWidth,
                height = captureHeight,
                timestampMs = System.currentTimeMillis(),
                jpegBytes = jpegBytes,
            )
            if (transport.sendEncryptedBinary(E2eeCrypto.INNER_SKSC, frame.toByteArray())) {
                lastFrameHash = frameHash
                lastFrameSentElapsedMs = nowElapsed
                sentFramesInWindow++
                val dt = nowElapsed - fpsWindowStartMs
                if (dt >= 1000L) {
                    measuredFps = ((sentFramesInWindow * 1000L) / dt).toInt()
                    sentFramesInWindow = 0
                    fpsWindowStartMs = nowElapsed
                }
            }
        } catch (_: Exception) {
        } finally {
            try {
                image.close()
            } catch (_: Exception) {
            }
        }
    }

    private fun ensureRawBitmap(width: Int, height: Int): Bitmap {
        val current = reusableRawBitmap
        if (current != null && !current.isRecycled && current.width == width && current.height == height) {
            return current
        }
        try {
            current?.recycle()
        } catch (_: Exception) {
        }
        return Bitmap.createBitmap(width, height, Bitmap.Config.ARGB_8888).also {
            reusableRawBitmap = it
        }
    }

    private fun ensureCroppedBitmap(width: Int, height: Int): Bitmap {
        val current = reusableCroppedBitmap
        if (current != null && !current.isRecycled && current.width == width && current.height == height) {
            return current
        }
        try {
            current?.recycle()
        } catch (_: Exception) {
        }
        return Bitmap.createBitmap(width, height, Bitmap.Config.ARGB_8888).also {
            reusableCroppedBitmap = it
            reusableCropCanvas = Canvas(it)
        }
    }

    private fun computeSampledFnv1a(buffer: ByteBuffer): Long {
        val limit = buffer.limit()
        if (limit < 4) return 0L
        var hash = -3750763034362895579L // 0xcbf29ce484222325UL.toLong()
        val prime = 1099511628211L
        val step = 128
        var idx = 0
        while (idx + 4 <= limit) {
            val word = buffer.getInt(idx).toLong() and 0xFFFFFFFFL
            hash = (hash xor word) * prime
            idx += step
        }
        hash = (hash xor limit.toLong()) * prime
        return hash
    }

    @Suppress("DEPRECATION")
    private fun readDisplayMetrics(): Triple<Int, Int, Int> {
        val wm = context.getSystemService(Context.WINDOW_SERVICE) as WindowManager
        return if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.R) {
            val bounds = wm.currentWindowMetrics.bounds
            val density = context.resources.displayMetrics.densityDpi
            Triple(bounds.width().coerceAtLeast(720), bounds.height().coerceAtLeast(1280), density)
        } else {
            val metrics = DisplayMetrics()
            wm.defaultDisplay.getRealMetrics(metrics)
            Triple(metrics.widthPixels.coerceAtLeast(720), metrics.heightPixels.coerceAtLeast(1280), metrics.densityDpi)
        }
    }
}
