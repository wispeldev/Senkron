package com.senkron.app.protocol

import com.senkron.app.model.NoteCard
import com.senkron.app.model.NoteColor
import com.senkron.app.sync.ClipboardItem
import com.senkron.app.sync.ClipboardStore
import org.json.JSONArray
import org.json.JSONObject

object ProtocolConstants {
    const val PROTO_VERSION = "senkron-v1"
    const val PLATFORM_ANDROID = "android"
    const val PLATFORM_WINDOWS = "windows"
    const val UDP_PORT = 45871
    const val WS_PORT = 45872
    const val UDP_BROADCAST_INTERVAL_MS = 1500L
    const val PEER_STALE_MS = 8000L
    const val PING_INTERVAL_MS = 2500L
    const val TYPING_DEBOUNCE_MS = 40L
    const val PAIRING_TTL_MS = 180_000L

    /** Senkron RFCOMM/SPP service record UUID (PROTOCOL.md §13). */
    const val BT_SERVICE_UUID = "7e5e4b01-9c3a-4b7d-8f12-53454e4b524f"
    const val BT_FRAME_MAX_BYTES = 6 * 1024 * 1024
    const val BT_FILE_CHUNK_BYTES = 32_768
    const val BT_MAX_VIDEO_BITRATE_KBPS = 800
    const val BT_MAX_VIDEO_FPS = 8
    const val BT_MAX_VIDEO_WIDTH = 640

    /** USB (tethering / ADB reverse) ping cadence & liveness timeout. */
    const val USB_PING_INTERVAL_MS = 1000L
    const val USB_PONG_TIMEOUT_MS = 3000L
    const val USB_ADB_PROBE_TIMEOUT_MS = 600L
    const val USB_MIN_BITRATE_KBPS = 8_000
    const val USB_MAX_BITRATE_KBPS = 20_000

    const val TRANSPORT_HINT_USB = "usb"
}

data class UdpBeacon(
    val proto: String,
    val deviceId: String,
    val deviceName: String,
    val platform: String,
    val wsPort: Int,
    val noteCount: Int,
    val ts: Long,
    val transportHint: String? = null,
)

data class KnownVersion(
    val lamport: Long,
    val updatedAt: Long,
)

sealed class WsFrame {
    data class Hello(
        val deviceId: String,
        val deviceName: String,
        val platform: String,
        val proto: String,
        val pairToken: String? = null,
        val wifiBand: String? = null,
        val linkSpeedMbps: Int? = null,
        val wifiStandard: String? = null,
        val rttMs: Long? = null,
        val e2ee: String? = null,
        val e2eeNonce: String? = null,
        val transport: String? = null,
    ) : WsFrame()

    data class PairStatus(
        val status: String,
        val deviceId: String,
        val deviceName: String,
    ) : WsFrame()

    data class PairChallenge(
        val challengeId: String,
        val deviceId: String,
        val deviceName: String,
        val platform: String,
        val options: List<Int>,
        val expiresAt: Long,
        val ttlMs: Long,
    ) : WsFrame()

    data class PairResponse(
        val challengeId: String,
        val action: String,
        val number: Int? = null,
    ) : WsFrame()

    data class PairResult(
        val challengeId: String,
        val status: String,
        val pairToken: String? = null,
        val deviceId: String? = null,
        val deviceName: String? = null,
        val reason: String? = null,
    ) : WsFrame()

    data class SyncRequest(
        val known: Map<String, KnownVersion>,
    ) : WsFrame()

    data class SyncState(
        val notes: List<NoteCard>,
    ) : WsFrame()

    data class NoteUpsert(
        val note: NoteCard,
    ) : WsFrame()

    data class NoteDelete(
        val id: String,
        val lamport: Long,
        val updatedAt: Long,
        val updatedBy: String,
    ) : WsFrame()

    data class ClipboardPush(
        val item: ClipboardItem,
    ) : WsFrame()

    data class ClipboardSyncRequest(
        val knownIds: List<String>,
    ) : WsFrame()

    data class ClipboardHistory(
        val items: List<ClipboardItem>,
    ) : WsFrame()

    data class ClipboardDelete(
        val id: String,
    ) : WsFrame()

    data class FileOffer(
        val transferId: String,
        val fileName: String,
        val fileSize: Long,
        val mimeType: String,
        val sha256: String,
        val senderDeviceId: String,
        val senderDeviceName: String,
        val createdAt: Long,
    ) : WsFrame()

    data class FileAccept(
        val transferId: String,
    ) : WsFrame()

    data class FileReject(
        val transferId: String,
        val reason: String,
    ) : WsFrame()

    data class FileComplete(
        val transferId: String,
    ) : WsFrame()

    data class FileAck(
        val transferId: String,
        val status: String,
        val savedPath: String? = null,
        val reason: String? = null,
    ) : WsFrame()

    data class FileCancel(
        val transferId: String,
    ) : WsFrame()

    data class ScreenStart(
        val direction: String,
        val fps: Int = 60,
        val maxWidth: Int = 1600,
        val quality: Int = 76,
        val codec: String? = "h264",
        val bitrateKbps: Int? = null,
        val preset: String? = null,
        val sourceMode: String? = null,
        val monitorName: String? = null,
        val keepScreenOn: Boolean = false,
        val forceLandscape: Boolean = false,
    ) : WsFrame()

    data class ScreenStop(
        val reason: String = "user_stopped",
    ) : WsFrame()

    data class ScreenStatus(
        val active: Boolean,
        val direction: String,
        val width: Int? = null,
        val height: Int? = null,
        val fps: Int? = null,
        val message: String? = null,
        val codec: String? = null,
        val bitrateKbps: Int? = null,
        val wifiBand: String? = null,
        val linkSpeedMbps: Int? = null,
        val wifiStandard: String? = null,
        val rttMs: Int? = null,
        val sourceMode: String? = null,
        val monitorName: String? = null,
        val keepScreenOn: Boolean? = null,
        val forceLandscape: Boolean? = null,
    ) : WsFrame()

    data object ScreenKeyframe : WsFrame()

    data class AudioControl(
        val enabled: Boolean,
    ) : WsFrame()

    data class LinkPing(
        val tsMs: Long,
    ) : WsFrame()

    data class LinkPong(
        val tsMs: Long,
        val wifiBand: String? = null,
        val linkSpeedMbps: Int? = null,
        val wifiStandard: String? = null,
    ) : WsFrame()

    data class RemoteInput(
        val target: String,
        val action: String,
        val x: Float? = null,
        val y: Float? = null,
        val x2: Float? = null,
        val y2: Float? = null,
        val durationMs: Long? = null,
        val deltaY: Float? = null,
        val text: String? = null,
    ) : WsFrame()

    data class Ping(
        val ts: Long,
    ) : WsFrame()

    data class Pong(
        val ts: Long,
    ) : WsFrame()

    data class Unknown(
        val type: String,
    ) : WsFrame()
}

object ProtocolCodec {

    fun noteToJson(note: NoteCard): JSONObject {
        return JSONObject().apply {
            put("id", note.id)
            put("title", note.title)
            put("body", note.body)
            put("color", note.color.key)
            put("pinned", note.pinned)
            put("updated_at", note.updatedAt)
            put("lamport", note.lamport)
            put("updated_by", note.updatedBy)
            put("deleted", note.deleted)
        }
    }

    fun noteFromJson(obj: JSONObject): NoteCard? {
        val id = obj.optString("id", "")
        if (id.isBlank()) return null
        return NoteCard(
            id = id,
            title = obj.optString("title", ""),
            body = obj.optString("body", ""),
            color = NoteColor.fromKey(obj.optString("color", "default")),
            pinned = obj.optBoolean("pinned", false),
            updatedAt = obj.optLong("updated_at", 0L),
            lamport = obj.optLong("lamport", 1L).coerceAtLeast(1L),
            updatedBy = obj.optString("updated_by", ""),
            deleted = obj.optBoolean("deleted", false),
        )
    }

    fun clipboardItemToJson(item: ClipboardItem): JSONObject {
        return JSONObject().apply {
            put("id", item.id)
            put("content", item.content)
            put("kind", item.kind)
            put("created_at", item.createdAt)
            put("source_device_id", item.sourceDeviceId)
            put("source_device_name", item.sourceDeviceName)
            put("pinned", item.pinned)
            if (item.mimeType != null) put("mime_type", item.mimeType) else put("mime_type", JSONObject.NULL)
            if (item.imageWidth != null) put("image_width", item.imageWidth) else put("image_width", JSONObject.NULL)
            if (item.imageHeight != null) put("image_height", item.imageHeight) else put("image_height", JSONObject.NULL)
            if (item.imageBase64 != null) put("image_base64", item.imageBase64) else put("image_base64", JSONObject.NULL)
        }
    }

    fun clipboardItemFromJson(obj: JSONObject): ClipboardItem? {
        val id = obj.optString("id", "")
        val content = obj.optString("content", "")
        val rawKind = obj.optString("kind", ClipboardStore.detectKind(content))
        val kind = when (rawKind) {
            ClipboardStore.KIND_URL -> ClipboardStore.KIND_URL
            ClipboardStore.KIND_IMAGE -> ClipboardStore.KIND_IMAGE
            else -> ClipboardStore.KIND_TEXT
        }
        if (id.isBlank()) return null
        if (kind != ClipboardStore.KIND_IMAGE && content.isEmpty()) return null
        val mimeType = if (obj.isNull("mime_type")) null else obj.optString("mime_type", "").takeIf { it.isNotBlank() }
        val width = if (obj.has("image_width") && !obj.isNull("image_width")) obj.optInt("image_width") else null
        val height = if (obj.has("image_height") && !obj.isNull("image_height")) obj.optInt("image_height") else null
        val base64 = if (obj.isNull("image_base64")) null else obj.optString("image_base64", "").takeIf { it.isNotBlank() }
        if (kind == ClipboardStore.KIND_IMAGE && base64 != null && base64.length > (ClipboardStore.MAX_IMAGE_BYTES * 4 / 3) + 64) {
            return null
        }
        return ClipboardItem(
            id = id,
            content = if (content.isEmpty() && kind == ClipboardStore.KIND_IMAGE) "Görsel" else content,
            kind = kind,
            createdAt = obj.optLong("created_at", 0L),
            sourceDeviceId = obj.optString("source_device_id", ""),
            sourceDeviceName = obj.optString("source_device_name", "Cihaz"),
            pinned = obj.optBoolean("pinned", false),
            mimeType = mimeType,
            imageWidth = width,
            imageHeight = height,
            imageBase64 = base64,
        )
    }

    fun encodeUdpBeacon(beacon: UdpBeacon): String {
        return JSONObject().apply {
            put("proto", beacon.proto)
            put("device_id", beacon.deviceId)
            put("device_name", beacon.deviceName)
            put("platform", beacon.platform)
            put("ws_port", beacon.wsPort)
            put("note_count", beacon.noteCount)
            put("ts", beacon.ts)
            if (!beacon.transportHint.isNullOrBlank()) put("transport_hint", beacon.transportHint)
        }.toString()
    }

    fun decodeUdpBeacon(jsonText: String): UdpBeacon? {
        return try {
            val obj = JSONObject(jsonText)
            val proto = obj.optString("proto", "")
            val deviceId = obj.optString("device_id", "")
            if (proto != ProtocolConstants.PROTO_VERSION || deviceId.isBlank()) {
                return null
            }
            UdpBeacon(
                proto = proto,
                deviceId = deviceId,
                deviceName = obj.optString("device_name", "Cihaz"),
                platform = obj.optString("platform", "unknown"),
                wsPort = obj.optInt("ws_port", ProtocolConstants.WS_PORT),
                noteCount = obj.optInt("note_count", 0),
                ts = obj.optLong("ts", 0L),
                transportHint = obj.optString("transport_hint", "").takeIf { it.isNotBlank() },
            )
        } catch (_: Exception) {
            null
        }
    }

    fun encodeHello(
        deviceId: String,
        deviceName: String,
        platform: String = ProtocolConstants.PLATFORM_ANDROID,
        pairToken: String? = null,
        wifiBand: String? = null,
        linkSpeedMbps: Int? = null,
        wifiStandard: String? = null,
        rttMs: Long? = null,
        e2ee: String? = "aes-256-gcm-v1",
        e2eeNonce: String? = null,
        transport: String? = "lan",
    ): String {
        return JSONObject().apply {
            put("type", "hello")
            put("device_id", deviceId)
            put("device_name", deviceName)
            put("platform", platform)
            put("proto", ProtocolConstants.PROTO_VERSION)
            put("pair_token", pairToken ?: JSONObject.NULL)
            if (wifiBand != null) put("wifi_band", wifiBand)
            if (linkSpeedMbps != null) put("link_speed_mbps", linkSpeedMbps)
            if (wifiStandard != null) put("wifi_standard", wifiStandard)
            if (rttMs != null) put("rtt_ms", rttMs)
            if (e2ee != null) put("e2ee", e2ee)
            if (e2eeNonce != null) put("e2ee_nonce", e2eeNonce)
            if (transport != null) put("transport", transport)
        }.toString()
    }

    fun encodePairResponseSelect(challengeId: String, number: Int): String {
        return JSONObject().apply {
            put("type", "pair_response")
            put("challenge_id", challengeId)
            put("action", "select")
            put("number", number)
        }.toString()
    }

    fun encodePairResponseCancel(challengeId: String): String {
        return JSONObject().apply {
            put("type", "pair_response")
            put("challenge_id", challengeId)
            put("action", "cancel")
        }.toString()
    }

    fun encodeSyncRequest(known: Map<String, KnownVersion>): String {
        val knownObj = JSONObject()
        for ((id, version) in known) {
            knownObj.put(
                id,
                JSONObject().apply {
                    put("lamport", version.lamport)
                    put("updated_at", version.updatedAt)
                },
            )
        }
        return JSONObject().apply {
            put("type", "sync_request")
            put("known", knownObj)
        }.toString()
    }

    fun encodeSyncState(notes: List<NoteCard>): String {
        val arr = JSONArray()
        for (note in notes) {
            arr.put(noteToJson(note))
        }
        return JSONObject().apply {
            put("type", "sync_state")
            put("notes", arr)
        }.toString()
    }

    fun encodeNoteUpsert(note: NoteCard): String {
        return JSONObject().apply {
            put("type", "note_upsert")
            put("note", noteToJson(note))
        }.toString()
    }

    fun encodeNoteDelete(
        id: String,
        lamport: Long,
        updatedAt: Long,
        updatedBy: String,
    ): String {
        return JSONObject().apply {
            put("type", "note_delete")
            put("id", id)
            put("lamport", lamport)
            put("updated_at", updatedAt)
            put("updated_by", updatedBy)
        }.toString()
    }

    fun encodeClipboardPush(item: ClipboardItem): String {
        return JSONObject().apply {
            put("type", "clipboard_push")
            put("item", clipboardItemToJson(item))
        }.toString()
    }

    fun encodeClipboardSyncRequest(knownIds: List<String>): String {
        val arr = JSONArray()
        for (id in knownIds) arr.put(id)
        return JSONObject().apply {
            put("type", "clipboard_sync_request")
            put("known_ids", arr)
        }.toString()
    }

    fun encodeClipboardHistory(items: List<ClipboardItem>): String {
        val arr = JSONArray()
        for (item in items) arr.put(clipboardItemToJson(item))
        return JSONObject().apply {
            put("type", "clipboard_history")
            put("items", arr)
        }.toString()
    }

    fun encodeClipboardDelete(id: String): String {
        return JSONObject().apply {
            put("type", "clipboard_delete")
            put("id", id)
        }.toString()
    }

    fun encodeFileOffer(offer: WsFrame.FileOffer): String {
        return JSONObject().apply {
            put("type", "file_offer")
            put("transfer_id", offer.transferId)
            put("file_name", offer.fileName)
            put("file_size", offer.fileSize)
            put("mime_type", offer.mimeType)
            put("sha256", offer.sha256)
            put("sender_device_id", offer.senderDeviceId)
            put("sender_device_name", offer.senderDeviceName)
            put("created_at", offer.createdAt)
        }.toString()
    }

    fun encodeFileAccept(transferId: String): String {
        return JSONObject().apply {
            put("type", "file_accept")
            put("transfer_id", transferId)
        }.toString()
    }

    fun encodeFileReject(transferId: String, reason: String): String {
        return JSONObject().apply {
            put("type", "file_reject")
            put("transfer_id", transferId)
            put("reason", reason)
        }.toString()
    }

    fun encodeFileComplete(transferId: String): String {
        return JSONObject().apply {
            put("type", "file_complete")
            put("transfer_id", transferId)
        }.toString()
    }

    fun encodeFileAck(
        transferId: String,
        status: String,
        savedPath: String? = null,
        reason: String? = null,
    ): String {
        return JSONObject().apply {
            put("type", "file_ack")
            put("transfer_id", transferId)
            put("status", status)
            if (savedPath != null) put("saved_path", savedPath)
            if (reason != null) put("reason", reason)
        }.toString()
    }

    fun encodeFileCancel(transferId: String): String {
        return JSONObject().apply {
            put("type", "file_cancel")
            put("transfer_id", transferId)
        }.toString()
    }

    fun encodeScreenStart(
        direction: String,
        fps: Int = 60,
        maxWidth: Int = 1600,
        quality: Int = 76,
        codec: String? = "h264",
        bitrateKbps: Int? = null,
        preset: String? = null,
        sourceMode: String? = null,
        monitorName: String? = null,
        keepScreenOn: Boolean = false,
        forceLandscape: Boolean = false,
    ): String {
        return JSONObject().apply {
            put("type", "screen_start")
            put("direction", direction)
            put("fps", fps.coerceIn(1, 60))
            put("max_width", maxWidth.coerceIn(320, 1920))
            put("quality", quality.coerceIn(20, 95))
            if (codec != null) put("codec", codec)
            if (bitrateKbps != null) put("bitrate_kbps", bitrateKbps.coerceIn(300, 25_000))
            if (preset != null) put("preset", preset)
            if (sourceMode != null) put("source_mode", sourceMode)
            if (monitorName != null) put("monitor_name", monitorName)
            if (keepScreenOn) put("keep_screen_on", true)
            if (forceLandscape) put("force_landscape", true)
        }.toString()
    }

    fun encodeScreenStop(reason: String = "user_stopped"): String {
        return JSONObject().apply {
            put("type", "screen_stop")
            put("reason", reason)
        }.toString()
    }

    fun encodeScreenKeyframe(): String {
        return JSONObject().apply {
            put("type", "screen_keyframe")
        }.toString()
    }

    fun encodeAudioControl(enabled: Boolean): String {
        return JSONObject().apply {
            put("type", "audio_control")
            put("enabled", enabled)
        }.toString()
    }

    fun encodeLinkPing(tsMs: Long): String {
        return JSONObject().apply {
            put("type", "link_ping")
            put("ts_ms", tsMs)
        }.toString()
    }

    fun encodeLinkPong(
        tsMs: Long,
        wifiBand: String? = null,
        linkSpeedMbps: Int? = null,
        wifiStandard: String? = null,
    ): String {
        return JSONObject().apply {
            put("type", "link_pong")
            put("ts_ms", tsMs)
            if (wifiBand != null) put("wifi_band", wifiBand)
            if (linkSpeedMbps != null) put("link_speed_mbps", linkSpeedMbps)
            if (wifiStandard != null) put("wifi_standard", wifiStandard)
        }.toString()
    }

    fun encodeScreenStatus(
        active: Boolean,
        direction: String,
        width: Int? = null,
        height: Int? = null,
        fps: Int? = null,
        message: String? = null,
        codec: String? = null,
        bitrateKbps: Int? = null,
        wifiBand: String? = null,
        linkSpeedMbps: Int? = null,
        wifiStandard: String? = null,
        rttMs: Int? = null,
        sourceMode: String? = null,
        monitorName: String? = null,
        keepScreenOn: Boolean = false,
        forceLandscape: Boolean = false,
    ): String {
        return JSONObject().apply {
            put("type", "screen_status")
            put("active", active)
            put("direction", direction)
            put("width", width ?: JSONObject.NULL)
            put("height", height ?: JSONObject.NULL)
            put("fps", fps ?: JSONObject.NULL)
            put("message", message ?: JSONObject.NULL)
            if (codec != null) put("codec", codec)
            if (bitrateKbps != null) put("bitrate_kbps", bitrateKbps)
            if (wifiBand != null) put("wifi_band", wifiBand)
            if (linkSpeedMbps != null) put("link_speed_mbps", linkSpeedMbps)
            if (wifiStandard != null) put("wifi_standard", wifiStandard)
            if (rttMs != null) put("rtt_ms", rttMs)
            if (sourceMode != null) put("source_mode", sourceMode)
            if (monitorName != null) put("monitor_name", monitorName)
            if (keepScreenOn) put("keep_screen_on", true)
            if (forceLandscape) put("force_landscape", true)
        }.toString()
    }

    fun encodeRemoteInput(input: WsFrame.RemoteInput): String {
        return JSONObject().apply {
            put("type", "remote_input")
            put("target", input.target)
            put("action", input.action)
            put("x", input.x?.coerceIn(0f, 1f)?.toDouble() ?: JSONObject.NULL)
            put("y", input.y?.coerceIn(0f, 1f)?.toDouble() ?: JSONObject.NULL)
            put("x2", input.x2?.coerceIn(0f, 1f)?.toDouble() ?: JSONObject.NULL)
            put("y2", input.y2?.coerceIn(0f, 1f)?.toDouble() ?: JSONObject.NULL)
            put("duration_ms", input.durationMs ?: JSONObject.NULL)
            put("delta_y", input.deltaY?.toDouble() ?: JSONObject.NULL)
            put("text", input.text ?: JSONObject.NULL)
        }.toString()
    }

    fun encodePing(ts: Long): String {
        return JSONObject().apply {
            put("type", "ping")
            put("ts", ts)
        }.toString()
    }

    fun encodePong(ts: Long): String {
        return JSONObject().apply {
            put("type", "pong")
            put("ts", ts)
        }.toString()
    }

    fun decodeWsFrame(jsonText: String): WsFrame? {
        return try {
            val obj = JSONObject(jsonText)
            when (val type = obj.optString("type", "")) {
                "hello" -> {
                    val token = obj.optNonBlank("pair_token")
                    WsFrame.Hello(
                        deviceId = obj.optString("device_id", ""),
                        deviceName = obj.optString("device_name", "Cihaz"),
                        platform = obj.optString("platform", "unknown"),
                        proto = obj.optString("proto", ""),
                        pairToken = token,
                        wifiBand = obj.optNonBlank("wifi_band"),
                        linkSpeedMbps = obj.optNullableInt("link_speed_mbps"),
                        wifiStandard = obj.optNonBlank("wifi_standard"),
                        rttMs = if (obj.has("rtt_ms") && !obj.isNull("rtt_ms")) obj.optLong("rtt_ms") else null,
                        e2ee = obj.optNonBlank("e2ee"),
                        e2eeNonce = obj.optNonBlank("e2ee_nonce"),
                        transport = obj.optNonBlank("transport"),
                    )
                }

                "pair_status" -> WsFrame.PairStatus(
                    status = obj.optString("status", ""),
                    deviceId = obj.optString("device_id", ""),
                    deviceName = obj.optString("device_name", "Masaüstü"),
                )

                "pair_challenge" -> {
                    val challengeId = obj.optString("challenge_id", "")
                    if (challengeId.isBlank()) return null
                    val optionsArr = obj.optJSONArray("options") ?: JSONArray()
                    val options = ArrayList<Int>(optionsArr.length())
                    for (i in 0 until optionsArr.length()) {
                        options.add(optionsArr.optInt(i))
                    }
                    WsFrame.PairChallenge(
                        challengeId = challengeId,
                        deviceId = obj.optString("device_id", ""),
                        deviceName = obj.optString("device_name", "Masaüstü"),
                        platform = obj.optString("platform", "windows"),
                        options = options,
                        expiresAt = obj.optLong("expires_at", 0L),
                        ttlMs = obj.optLong("ttl_ms", ProtocolConstants.PAIRING_TTL_MS),
                    )
                }

                "pair_response" -> {
                    val challengeId = obj.optString("challenge_id", "")
                    if (challengeId.isBlank()) return null
                    val number = if (obj.has("number") && !obj.isNull("number")) obj.optInt("number") else null
                    WsFrame.PairResponse(
                        challengeId = challengeId,
                        action = obj.optString("action", ""),
                        number = number,
                    )
                }

                "pair_result" -> {
                    val challengeId = obj.optString("challenge_id", "")
                    val status = obj.optString("status", "")
                    if (status.isBlank()) return null
                    WsFrame.PairResult(
                        challengeId = challengeId,
                        status = status,
                        pairToken = if (obj.isNull("pair_token")) null else obj.optString("pair_token", "").takeIf { it.isNotBlank() },
                        deviceId = if (obj.isNull("device_id")) null else obj.optString("device_id", "").takeIf { it.isNotBlank() },
                        deviceName = if (obj.isNull("device_name")) null else obj.optString("device_name", "").takeIf { it.isNotBlank() },
                        reason = if (obj.isNull("reason")) null else obj.optString("reason", "").takeIf { it.isNotBlank() },
                    )
                }

                "sync_request" -> {
                    val knownObj = obj.optJSONObject("known") ?: JSONObject()
                    val map = LinkedHashMap<String, KnownVersion>()
                    val keys = knownObj.keys()
                    while (keys.hasNext()) {
                        val id = keys.next()
                        val entry = knownObj.optJSONObject(id) ?: continue
                        map[id] = KnownVersion(
                            lamport = entry.optLong("lamport", 0L),
                            updatedAt = entry.optLong("updated_at", 0L),
                        )
                    }
                    WsFrame.SyncRequest(known = map)
                }

                "sync_state" -> {
                    val arr = obj.optJSONArray("notes") ?: JSONArray()
                    val notes = ArrayList<NoteCard>(arr.length())
                    for (i in 0 until arr.length()) {
                        val item = arr.optJSONObject(i) ?: continue
                        noteFromJson(item)?.let { notes.add(it) }
                    }
                    WsFrame.SyncState(notes = notes)
                }

                "note_upsert" -> {
                    val noteObj = obj.optJSONObject("note") ?: return null
                    val note = noteFromJson(noteObj) ?: return null
                    WsFrame.NoteUpsert(note = note)
                }

                "note_delete" -> {
                    val id = obj.optString("id", "")
                    if (id.isBlank()) return null
                    WsFrame.NoteDelete(
                        id = id,
                        lamport = obj.optLong("lamport", 1L).coerceAtLeast(1L),
                        updatedAt = obj.optLong("updated_at", 0L),
                        updatedBy = obj.optString("updated_by", ""),
                    )
                }

                "clipboard_push" -> {
                    val itemObj = obj.optJSONObject("item") ?: return null
                    val item = clipboardItemFromJson(itemObj) ?: return null
                    WsFrame.ClipboardPush(item = item)
                }

                "clipboard_sync_request" -> {
                    val arr = obj.optJSONArray("known_ids") ?: JSONArray()
                    val ids = ArrayList<String>(arr.length())
                    for (i in 0 until arr.length()) {
                        val id = arr.optString(i, "")
                        if (id.isNotBlank()) ids.add(id)
                    }
                    WsFrame.ClipboardSyncRequest(knownIds = ids)
                }

                "clipboard_history" -> {
                    val arr = obj.optJSONArray("items") ?: JSONArray()
                    val items = ArrayList<ClipboardItem>(arr.length())
                    for (i in 0 until arr.length()) {
                        val itemObj = arr.optJSONObject(i) ?: continue
                        clipboardItemFromJson(itemObj)?.let { items.add(it) }
                    }
                    WsFrame.ClipboardHistory(items = items)
                }

                "clipboard_delete" -> {
                    val id = obj.optString("id", "")
                    if (id.isBlank()) return null
                    WsFrame.ClipboardDelete(id = id)
                }

                "file_offer" -> {
                    val transferId = obj.optString("transfer_id", "")
                    val fileName = obj.optString("file_name", "")
                    if (transferId.isBlank() || fileName.isBlank()) return null
                    WsFrame.FileOffer(
                        transferId = transferId,
                        fileName = fileName,
                        fileSize = obj.optLong("file_size", 0L),
                        mimeType = obj.optString("mime_type", "application/octet-stream"),
                        sha256 = obj.optString("sha256", ""),
                        senderDeviceId = obj.optString("sender_device_id", ""),
                        senderDeviceName = obj.optString("sender_device_name", "Cihaz"),
                        createdAt = obj.optLong("created_at", 0L),
                    )
                }

                "file_accept" -> {
                    val transferId = obj.optString("transfer_id", "")
                    if (transferId.isBlank()) return null
                    WsFrame.FileAccept(transferId)
                }

                "file_reject" -> {
                    val transferId = obj.optString("transfer_id", "")
                    if (transferId.isBlank()) return null
                    WsFrame.FileReject(
                        transferId = transferId,
                        reason = obj.optString("reason", "Reddedildi"),
                    )
                }

                "file_complete" -> {
                    val transferId = obj.optString("transfer_id", "")
                    if (transferId.isBlank()) return null
                    WsFrame.FileComplete(transferId)
                }

                "file_ack" -> {
                    val transferId = obj.optString("transfer_id", "")
                    if (transferId.isBlank()) return null
                    WsFrame.FileAck(
                        transferId = transferId,
                        status = obj.optString("status", ""),
                        savedPath = if (obj.isNull("saved_path")) null else obj.optString("saved_path", "").takeIf { it.isNotBlank() },
                        reason = if (obj.isNull("reason")) null else obj.optString("reason", "").takeIf { it.isNotBlank() },
                    )
                }

                "file_cancel" -> {
                    val transferId = obj.optString("transfer_id", "")
                    if (transferId.isBlank()) return null
                    WsFrame.FileCancel(transferId)
                }

                "screen_start" -> {
                    val direction = obj.optString("direction", "")
                    if (direction.isBlank()) return null
                    WsFrame.ScreenStart(
                        direction = direction,
                        fps = obj.optInt("fps", 60).coerceIn(1, 60),
                        maxWidth = obj.optInt("max_width", 1600).coerceIn(320, 1920),
                        quality = obj.optInt("quality", 76).coerceIn(20, 95),
                        codec = obj.optNonBlank("codec"),
                        bitrateKbps = obj.optNullableInt("bitrate_kbps"),
                        preset = obj.optNonBlank("preset"),
                        sourceMode = obj.optNonBlank("source_mode"),
                        monitorName = obj.optNonBlank("monitor_name"),
                        keepScreenOn = obj.optBoolean("keep_screen_on", false),
                        forceLandscape = obj.optBoolean("force_landscape", false),
                    )
                }

                "screen_stop" -> WsFrame.ScreenStop(
                    reason = obj.optString("reason", "user_stopped"),
                )

                "screen_keyframe" -> WsFrame.ScreenKeyframe

                "audio_control" -> WsFrame.AudioControl(
                    enabled = obj.optBoolean("enabled", false),
                )

                "link_ping" -> WsFrame.LinkPing(
                    tsMs = obj.optLong("ts_ms", System.currentTimeMillis()),
                )

                "link_pong" -> WsFrame.LinkPong(
                    tsMs = obj.optLong("ts_ms", 0L),
                    wifiBand = obj.optNonBlank("wifi_band"),
                    linkSpeedMbps = obj.optNullableInt("link_speed_mbps"),
                    wifiStandard = obj.optNonBlank("wifi_standard"),
                )

                "screen_status" -> WsFrame.ScreenStatus(
                    active = obj.optBoolean("active", false),
                    direction = obj.optString("direction", ""),
                    width = obj.optNullableInt("width"),
                    height = obj.optNullableInt("height"),
                    fps = obj.optNullableInt("fps"),
                    message = obj.optNonBlank("message"),
                    codec = obj.optNonBlank("codec"),
                    bitrateKbps = obj.optNullableInt("bitrate_kbps"),
                    wifiBand = obj.optNonBlank("wifi_band"),
                    linkSpeedMbps = obj.optNullableInt("link_speed_mbps"),
                    wifiStandard = obj.optNonBlank("wifi_standard"),
                    rttMs = obj.optNullableInt("rtt_ms"),
                    sourceMode = obj.optNonBlank("source_mode"),
                    monitorName = obj.optNonBlank("monitor_name"),
                    keepScreenOn = obj.optNullableBoolean("keep_screen_on"),
                    forceLandscape = obj.optNullableBoolean("force_landscape"),
                )

                "remote_input" -> {
                    val target = obj.optString("target", "")
                    val action = obj.optString("action", "")
                    if (target.isBlank() || action.isBlank()) return null
                    WsFrame.RemoteInput(
                        target = target,
                        action = action,
                        x = if (obj.has("x") && !obj.isNull("x")) obj.optDouble("x").toFloat().coerceIn(0f, 1f) else null,
                        y = if (obj.has("y") && !obj.isNull("y")) obj.optDouble("y").toFloat().coerceIn(0f, 1f) else null,
                        x2 = if (obj.has("x2") && !obj.isNull("x2")) obj.optDouble("x2").toFloat().coerceIn(0f, 1f) else null,
                        y2 = if (obj.has("y2") && !obj.isNull("y2")) obj.optDouble("y2").toFloat().coerceIn(0f, 1f) else null,
                        durationMs = if (obj.has("duration_ms") && !obj.isNull("duration_ms")) obj.optLong("duration_ms") else null,
                        deltaY = if (obj.has("delta_y") && !obj.isNull("delta_y")) obj.optDouble("delta_y").toFloat() else null,
                        text = if (obj.isNull("text")) null else obj.optString("text", ""),
                    )
                }

                "ping" -> WsFrame.Ping(ts = obj.optLong("ts", 0L))
                "pong" -> WsFrame.Pong(ts = obj.optLong("ts", 0L))
                "" -> null
                else -> WsFrame.Unknown(type)
            }
        } catch (_: Exception) {
            null
        }
    }

    private fun JSONObject.optNonBlank(key: String): String? {
        if (!has(key) || isNull(key)) return null
        return optString(key, "").takeIf { it.isNotBlank() }
    }

    private fun JSONObject.optNullableInt(key: String): Int? {
        return if (has(key) && !isNull(key)) optInt(key) else null
    }

    private fun JSONObject.optNullableBoolean(key: String): Boolean? {
        return if (has(key) && !isNull(key)) optBoolean(key) else null
    }
}
