package com.senkron.app.sync

import kotlinx.coroutines.CompletableDeferred
import kotlinx.coroutines.withTimeoutOrNull
import okhttp3.OkHttpClient
import okhttp3.Request
import okhttp3.Response
import okhttp3.WebSocket
import okhttp3.WebSocketListener
import org.json.JSONArray
import org.json.JSONObject
import java.math.BigInteger
import java.util.Collections
import java.util.UUID
import java.util.concurrent.ConcurrentHashMap
import java.util.concurrent.TimeUnit
import java.util.concurrent.atomic.AtomicBoolean
import java.util.concurrent.atomic.AtomicInteger
import kotlin.math.abs

/**
 * Pure Kotlin secp256k1 BIP-340 Schnorr + NIP-01 encrypted Nostr signaling (kind: 25872).
 * Zero external crypto libraries (uses java.math.BigInteger + SHA-256 + existing OkHttp).
 */
object Bip340Schnorr {
    private val P = BigInteger("FFFFFFFFFFFFFFFFFFFFFFFFFFFFFFFFFFFFFFFFFFFFFFFFFFFFFFFEFFFFFC2F", 16)
    private val N = BigInteger("FFFFFFFFFFFFFFFFFFFFFFFFFFFFFFFEBAAEDCE6AF48A03BBFD25E8CD0364141", 16)
    private val GX = BigInteger("79BE667EF9DCBBAC55A06295CE870B07029BFCDB2DCE28D959F2815B16F81798", 16)
    private val GY = BigInteger("483ADA7726A3C4655DA4FBFC0E1108A8FD17B448A68554199C47D08FFB10D4B8", 16)
    private val THREE = BigInteger.valueOf(3)
    private val SEVEN = BigInteger.valueOf(7)
    private val SQRT_EXP = P.add(BigInteger.ONE).shiftRight(2)

    private data class Point(val x: BigInteger, val y: BigInteger)
    private val G = Point(GX, GY)

    data class KeyPair(val secretKey: BigInteger, val pubkeyX: ByteArray) {
        val pubkeyHex: String get() = E2eeCrypto.toHexLower(pubkeyX)
    }

    fun generateKeyPair(): KeyPair {
        while (true) {
            val d = BigInteger(1, E2eeCrypto.generateRandomBytes(32)).mod(N)
            if (d == BigInteger.ZERO) continue
            val pt = mul(G, d) ?: continue
            val adjustedD = if (pt.y.testBit(0)) N.subtract(d) else d
            return KeyPair(adjustedD, to32Bytes(pt.x))
        }
    }

    fun sign(msg32: ByteArray, keyPair: KeyPair): ByteArray {
        require(msg32.size == 32)
        val aux = E2eeCrypto.generateRandomBytes(32)
        val dBytes = to32Bytes(keyPair.secretKey)
        val tHash = taggedHash("BIP0340/aux", aux)
        val t = ByteArray(32) { i -> (dBytes[i].toInt() xor tHash[i].toInt()).toByte() }
        val rand = taggedHash("BIP0340/nonce", t + keyPair.pubkeyX + msg32)
        val k0 = BigInteger(1, rand).mod(N)
        if (k0 == BigInteger.ZERO) {
            return sign(msg32, keyPair)
        }
        val rPt = mul(G, k0)!!
        val k = if (rPt.y.testBit(0)) N.subtract(k0) else k0
        val rx = to32Bytes(rPt.x)
        val e = BigInteger(1, taggedHash("BIP0340/challenge", rx + keyPair.pubkeyX + msg32)).mod(N)
        val s = k.add(e.multiply(keyPair.secretKey)).mod(N)
        return rx + to32Bytes(s)
    }

    fun verify(msg32: ByteArray, pubkeyX32: ByteArray, sig64: ByteArray): Boolean {
        if (msg32.size != 32 || pubkeyX32.size != 32 || sig64.size != 64) return false
        val px = BigInteger(1, pubkeyX32)
        val r = BigInteger(1, sig64.copyOfRange(0, 32))
        val s = BigInteger(1, sig64.copyOfRange(32, 64))
        if (px >= P || r >= P || s >= N) return false
        val pPt = liftX(px) ?: return false
        val rx = sig64.copyOfRange(0, 32)
        val e = BigInteger(1, taggedHash("BIP0340/challenge", rx + pubkeyX32 + msg32)).mod(N)
        val negE = if (e == BigInteger.ZERO) BigInteger.ZERO else N.subtract(e)
        val rPt = add(mul(G, s), mul(pPt, negE)) ?: return false
        return !rPt.y.testBit(0) && rPt.x == r
    }

    private fun liftX(x: BigInteger): Point? {
        val c = x.modPow(THREE, P).add(SEVEN).mod(P)
        val y = c.modPow(SQRT_EXP, P)
        if (y.multiply(y).mod(P) != c) return null
        return Point(x, if (y.testBit(0)) P.subtract(y) else y)
    }

    private fun add(a: Point?, b: Point?): Point? {
        if (a == null) return b
        if (b == null) return a
        if (a.x == b.x) {
            return if (a.y == b.y) double(a) else null
        }
        val slope = b.y.subtract(a.y).multiply(b.x.subtract(a.x).modInverse(P)).mod(P)
        val rx = slope.multiply(slope).subtract(a.x).subtract(b.x).mod(P)
        val ry = slope.multiply(a.x.subtract(rx)).subtract(a.y).mod(P)
        return Point(rx, ry)
    }

    private fun double(p: Point): Point? {
        if (p.y == BigInteger.ZERO) return null
        val slope = THREE.multiply(p.x).multiply(p.x).multiply(p.y.shiftLeft(1).modInverse(P)).mod(P)
        val rx = slope.multiply(slope).subtract(p.x.shiftLeft(1)).mod(P)
        val ry = slope.multiply(p.x.subtract(rx)).subtract(p.y).mod(P)
        return Point(rx, ry)
    }

    private fun mul(p: Point, k: BigInteger): Point? {
        if (k == BigInteger.ZERO) return null
        var res: Point? = null
        var cur: Point? = p
        for (i in 0 until k.bitLength()) {
            if (k.testBit(i)) res = add(res, cur)
            cur = cur?.let { double(it) }
        }
        return res
    }

    private fun taggedHash(tag: String, data: ByteArray): ByteArray {
        val tagHash = E2eeCrypto.sha256(tag.toByteArray(Charsets.UTF_8))
        return E2eeCrypto.sha256(tagHash + tagHash + data)
    }

    private fun to32Bytes(v: BigInteger): ByteArray {
        val raw = v.toByteArray()
        return when {
            raw.size == 32 -> raw
            raw.size > 32 -> raw.copyOfRange(raw.size - 32, raw.size)
            else -> ByteArray(32).also { System.arraycopy(raw, 0, it, 32 - raw.size, raw.size) }
        }
    }
}

data class NostrTicket(
    val fromDeviceId: String,
    val role: String,
    val pubIp: String,
    val pubPort: Int,
    val lanIps: List<String>,
    val tsMs: Long,
    val sessionNonce: String,
)

object NostrSignaling {
    const val KIND_SENKRON_SIGNAL = 25872
    const val MAX_TICKET_SKEW_MS = 120_000L

        val DEFAULT_RELAYS = listOf(
        "wss://nos.lol",
        "wss://relay.primal.net",
        "wss://nostr.mom",
        "wss://relay.damus.io",
    )

    private val relayClientLock = Any()
    @Volatile
    private var cachedBaseHttpClient: OkHttpClient? = null
    @Volatile
    private var cachedRelayHttpClient: OkHttpClient? = null

    private fun sharedRelayClient(base: OkHttpClient): OkHttpClient {
        synchronized(relayClientLock) {
            val existing = cachedRelayHttpClient
            if (existing != null && cachedBaseHttpClient === base) {
                return existing
            }
            val created = base.newBuilder()
                .connectTimeout(6, TimeUnit.SECONDS)
                .build()
            cachedBaseHttpClient = base
            cachedRelayHttpClient = created
            return created
        }
    }

    data class ExchangeResult(
        val ticket: NostrTicket? = null,
        val connectedRelays: Int = 0,
        val errorMessage: String? = null,
    )

    fun buildSignedEventJson(
        pairToken: String,
        roomTag: String,
        ticket: NostrTicket,
    ): String {
        val ticketJson = JSONObject().apply {
            put("v", 1)
            put("from", ticket.fromDeviceId)
            put("role", ticket.role)
            put("pub_ip", ticket.pubIp)
            put("pub_port", ticket.pubPort)
            put("lan_ips", JSONArray(ticket.lanIps))
            put("ts_ms", ticket.tsMs)
            put("session_nonce", ticket.sessionNonce)
        }.toString()

        val encryptedContent = E2eeCrypto.encryptNostrTicket(pairToken, ticketJson)
        val kp = Bip340Schnorr.generateKeyPair()
        val createdAt = System.currentTimeMillis() / 1000L
        val pubHex = kp.pubkeyHex

        // Canonical NIP-01 serialization without "/" escaping
        val canonical = "[0,\"$pubHex\",$createdAt,$KIND_SENKRON_SIGNAL,[[\"t\",\"${escapeJson(roomTag)}\"]],\"${escapeJson(encryptedContent)}\"]"
        val idBytes = E2eeCrypto.sha256(canonical.toByteArray(Charsets.UTF_8))
        val idHex = E2eeCrypto.toHexLower(idBytes)
        val sigHex = E2eeCrypto.toHexLower(Bip340Schnorr.sign(idBytes, kp))

        val eventObj = JSONObject().apply {
            put("id", idHex)
            put("pubkey", pubHex)
            put("created_at", createdAt)
            put("kind", KIND_SENKRON_SIGNAL)
            put("tags", JSONArray().apply { put(JSONArray().apply { put("t"); put(roomTag) }) })
            put("content", encryptedContent)
            put("sig", sigHex)
        }
        return eventObj.toString()
    }

    fun parseAndVerifyEvent(
        eventObj: JSONObject,
        pairToken: String,
        selfDeviceId: String,
    ): NostrTicket? {
        if (eventObj.optInt("kind", -1) != KIND_SENKRON_SIGNAL) return null
        val idHex = eventObj.optString("id", "").lowercase()
        val pubHex = eventObj.optString("pubkey", "").lowercase()
        val sigHex = eventObj.optString("sig", "").lowercase()
        val createdAt = eventObj.optLong("created_at", 0L)
        val content = eventObj.optString("content", "")
        if (idHex.length != 64 || pubHex.length != 64 || sigHex.length != 128 || content.isBlank()) {
            return null
        }

        val tagsArr = eventObj.optJSONArray("tags") ?: return null
        val canonicalTags = buildCanonicalTags(tagsArr)
        val canonical = "[0,\"$pubHex\",$createdAt,$KIND_SENKRON_SIGNAL,$canonicalTags,\"${escapeJson(content)}\"]"
        val expectedId = E2eeCrypto.sha256(canonical.toByteArray(Charsets.UTF_8))
        if (E2eeCrypto.toHexLower(expectedId) != idHex) return null

        val pubBytes = E2eeCrypto.hexToBytes(pubHex)
        val sigBytes = E2eeCrypto.hexToBytes(sigHex)
        if (!Bip340Schnorr.verify(expectedId, pubBytes, sigBytes)) return null

        val decrypted = E2eeCrypto.decryptNostrTicket(pairToken, content) ?: return null
        val tObj = try {
            JSONObject(decrypted)
        } catch (_: Exception) {
            return null
        }
        val from = tObj.optString("from", "")
        val role = tObj.optString("role", "")
        val pubIp = tObj.optString("pub_ip", "")
        val pubPort = tObj.optInt("pub_port", 0)
        val tsMs = tObj.optLong("ts_ms", 0L)
        val nonce = tObj.optString("session_nonce", "")
        if (from.isBlank() || from == selfDeviceId || pubIp.isBlank() || pubPort !in 1..65535) return null
        if (!E2eeCrypto.isValidNonceHex(nonce)) return null
        if (abs(System.currentTimeMillis() - tsMs) > MAX_TICKET_SKEW_MS) return null

        val lanArr = tObj.optJSONArray("lan_ips") ?: JSONArray()
        val lanIps = ArrayList<String>(lanArr.length())
        for (i in 0 until lanArr.length()) {
            lanArr.optString(i, "").takeIf { it.isNotBlank() }?.let { lanIps.add(it) }
        }
        return NostrTicket(
            fromDeviceId = from,
            role = role,
            pubIp = pubIp,
            pubPort = pubPort,
            lanIps = lanIps,
            tsMs = tsMs,
            sessionNonce = nonce.lowercase(),
        )
    }

    /**
     * Publishes our encrypted offer ticket and waits for the first valid answer ticket from [targetDeviceId].
     */
    suspend fun exchangeOfferForAnswer(
        httpClient: OkHttpClient,
        pairToken: String,
        selfDeviceId: String,
        targetDeviceId: String?,
        offerTicket: NostrTicket,
        timeoutMs: Long = 10_000L,
    ): ExchangeResult {
        val roomTag = E2eeCrypto.deriveRoomTag(pairToken)
        val eventJson = buildSignedEventJson(pairToken, roomTag, offerTicket)
        val subId = "sk_${UUID.randomUUID().toString().replace("-", "").take(12)}"
        val sinceSec = (System.currentTimeMillis() / 1000L) - 90L
        val reqMsg = JSONArray().apply {
            put("REQ")
            put(subId)
            put(
                JSONObject().apply {
                    put("kinds", JSONArray().put(KIND_SENKRON_SIGNAL))
                    put("#t", JSONArray().put(roomTag))
                    put("since", sinceSec)
                },
            )
        }.toString()
        val eventMsg = "[\"EVENT\",$eventJson]"

        val relayClient = sharedRelayClient(httpClient)

        val answerSignal = CompletableDeferred<NostrTicket>()
        val completed = AtomicBoolean(false)
        val openRelayCount = AtomicInteger(0)
        val seenIds = Collections.newSetFromMap(ConcurrentHashMap<String, Boolean>())
        val sockets = Collections.synchronizedList(ArrayList<WebSocket>())

        val ticket: NostrTicket?
        try {
            for (relayUrl in DEFAULT_RELAYS) {
                val req = Request.Builder().url(relayUrl).build()
                val ws = relayClient.newWebSocket(
                    req,
                    object : WebSocketListener() {
                        override fun onOpen(webSocket: WebSocket, response: Response) {
                            openRelayCount.incrementAndGet()
                            webSocket.send(reqMsg)
                            webSocket.send(eventMsg)
                        }

                        override fun onMessage(webSocket: WebSocket, text: String) {
                            if (completed.get()) return
                            try {
                                val arr = JSONArray(text)
                                if (arr.length() >= 3 && arr.optString(0) == "EVENT") {
                                    val evObj = arr.optJSONObject(2) ?: return
                                    val evId = evObj.optString("id", "")
                                    if (evId.isBlank() || !seenIds.add(evId)) return
                                    val decodedTicket = parseAndVerifyEvent(evObj, pairToken, selfDeviceId) ?: return
                                    if (decodedTicket.role != "answer") return
                                    if (!targetDeviceId.isNullOrBlank() && decodedTicket.fromDeviceId != targetDeviceId) return
                                    if (completed.compareAndSet(false, true)) {
                                        answerSignal.complete(decodedTicket)
                                    }
                                }
                            } catch (_: Exception) {
                            }
                        }
                    },
                )
                sockets.add(ws)
            }

            ticket = withTimeoutOrNull(timeoutMs) { answerSignal.await() }
        } finally {
            synchronized(sockets) {
                for (ws in sockets) {
                    runCatching {
                        ws.send("[\"CLOSE\",\"$subId\"]")
                        ws.close(1000, "Done")
                    }
                }
                sockets.clear()
            }
        }
        val connected = openRelayCount.get()
        val err = when {
            ticket != null -> null
            connected == 0 -> "Sinyal rölelerine bağlanılamadı (internet bağlantısını kontrol edin)"
            else -> "Evdeki PC uzaktan erişime yanıt vermedi (PC'de Uzaktan Erişim açık mı?)"
        }
        return ExchangeResult(
            ticket = ticket,
            connectedRelays = connected,
            errorMessage = err,
        )
    }

    private fun buildCanonicalTags(tagsArr: JSONArray): String {
        val sb = StringBuilder("[")
        for (i in 0 until tagsArr.length()) {
            if (i > 0) sb.append(',')
            val inner = tagsArr.optJSONArray(i)
            sb.append('[')
            if (inner != null) {
                for (j in 0 until inner.length()) {
                    if (j > 0) sb.append(',')
                    sb.append('"').append(escapeJson(inner.optString(j, ""))).append('"')
                }
            }
            sb.append(']')
        }
        sb.append(']')
        return sb.toString()
    }

    private fun escapeJson(s: String): String {
        val sb = StringBuilder(s.length + 8)
        for (ch in s) {
            when (ch) {
                '\\' -> sb.append("\\\\")
                '"' -> sb.append("\\\"")
                '\n' -> sb.append("\\n")
                '\r' -> sb.append("\\r")
                '\t' -> sb.append("\\t")
                '\b' -> sb.append("\\b")
                '\u000C' -> sb.append("\\f")
                else -> if (ch.code < 0x20) {
                    sb.append(String.format("\\u%04x", ch.code))
                } else {
                    sb.append(ch)
                }
            }
        }
        return sb.toString()
    }
}
