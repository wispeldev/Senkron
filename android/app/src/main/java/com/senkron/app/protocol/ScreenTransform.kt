package com.senkron.app.protocol

enum class ScreenStreamPreset(
    val id: String,
    val label: String,
    val shortLabel: String,
    val pcMaxWidth: Int,
    val phoneMaxWidth: Int,
    val quality: Int,
    val fps: Int,
    val bitrateKbps: Int,
    val jpegFps: Int,
) {
    AUTO(
        id = "auto",
        label = "Otomatik",
        shortLabel = "Otomatik",
        pcMaxWidth = 1600,
        phoneMaxWidth = 900,
        quality = 76,
        fps = 60,
        bitrateKbps = 7000,
        jpegFps = 30,
    ),
    FAST(
        id = "fast",
        label = "Hızlı (720p)",
        shortLabel = "Hızlı",
        pcMaxWidth = 1280,
        phoneMaxWidth = 720,
        quality = 70,
        fps = 60,
        bitrateKbps = 4500,
        jpegFps = 30,
    ),
    BALANCED(
        id = "balanced",
        label = "Dengeli (1080p)",
        shortLabel = "Dengeli",
        pcMaxWidth = 1600,
        phoneMaxWidth = 900,
        quality = 76,
        fps = 60,
        bitrateKbps = 7000,
        jpegFps = 30,
    ),
    SHARP(
        id = "sharp",
        label = "Net (Full HD)",
        shortLabel = "Net",
        pcMaxWidth = 1920,
        phoneMaxWidth = 1080,
        quality = 82,
        fps = 60,
        bitrateKbps = 10000,
        jpegFps = 24,
    );

    companion object {
        fun fromId(id: String?): ScreenStreamPreset {
            return entries.firstOrNull { it.id == id } ?: BALANCED
        }

        fun initialBitrateForWifi(band: String?, linkSpeedMbps: Int?): Int {
            return when (band) {
                "2.4ghz" -> 3500
                "5ghz", "6ghz" -> if ((linkSpeedMbps ?: 0) in 1 until 250) 7000 else 9000
                else -> 6000
            }
        }

        fun bitrateBoundsForWifi(band: String?): Pair<Int, Int> {
            return when (band) {
                "2.4ghz" -> 2500 to 4500
                "5ghz", "6ghz" -> 4500 to 12000
                else -> 2500 to 9000
            }
        }

        fun maxWidthForWifi(band: String?, isPhoneSource: Boolean): Int {
            return if (band == "2.4ghz") {
                if (isPhoneSource) 720 else 1280
            } else {
                if (isPhoneSource) 900 else 1600
            }
        }
    }
}

object ScreenCoordinateMapper {

    /**
     * Maps a touch point in viewport pixels back through Compose `graphicsLayer`
     * (centered scale + translation pan) and `ContentScale.Fit` letterbox rect
     * into normalized `[0.0, 1.0]` frame coordinates.
     */
    fun inverseMapNormalizedPoint(
        touchX: Float,
        touchY: Float,
        boxWidth: Float,
        boxHeight: Float,
        frameWidth: Int,
        frameHeight: Int,
        zoomScale: Float = 1f,
        panX: Float = 0f,
        panY: Float = 0f,
    ): Pair<Float, Float> {
        if (boxWidth <= 0f || boxHeight <= 0f || frameWidth <= 0 || frameHeight <= 0) {
            return 0.5f to 0.5f
        }
        val safeZoom = zoomScale.coerceAtLeast(1f)
        val centerX = boxWidth / 2f
        val centerY = boxHeight / 2f
        val unzoomedX = (touchX - centerX - panX) / safeZoom + centerX
        val unzoomedY = (touchY - centerY - panY) / safeZoom + centerY

        val fitScale = minOf(boxWidth / frameWidth.toFloat(), boxHeight / frameHeight.toFloat())
        val drawnW = (frameWidth * fitScale).coerceAtLeast(1f)
        val drawnH = (frameHeight * fitScale).coerceAtLeast(1f)
        val offsetX = (boxWidth - drawnW) / 2f
        val offsetY = (boxHeight - drawnH) / 2f

        val nx = ((unzoomedX - offsetX) / drawnW).coerceIn(0f, 1f)
        val ny = ((unzoomedY - offsetY) / drawnH).coerceIn(0f, 1f)
        return nx to ny
    }

    fun clampPan(
        panX: Float,
        panY: Float,
        boxWidth: Float,
        boxHeight: Float,
        zoomScale: Float,
    ): Pair<Float, Float> {
        val safeZoom = zoomScale.coerceAtLeast(1f)
        if (safeZoom <= 1.001f || boxWidth <= 0f || boxHeight <= 0f) {
            return 0f to 0f
        }
        val maxPanX = ((boxWidth * (safeZoom - 1f)) / 2f).coerceAtLeast(0f)
        val maxPanY = ((boxHeight * (safeZoom - 1f)) / 2f).coerceAtLeast(0f)
        return panX.coerceIn(-maxPanX, maxPanX) to panY.coerceIn(-maxPanY, maxPanY)
    }
}
