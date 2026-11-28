package com.senkron.app.sync

import android.os.SystemClock
import kotlinx.coroutines.CompletableDeferred
import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.Job
import kotlinx.coroutines.channels.Channel
import kotlinx.coroutines.delay
import kotlinx.coroutines.isActive
import kotlinx.coroutines.launch
import kotlinx.coroutines.withContext
import kotlinx.coroutines.withTimeoutOrNull
import java.net.DatagramPacket
import java.net.DatagramSocket
import java.net.Inet4Address
import java.net.InetAddress
import java.net.InetSocketAddress
import java.net.NetworkInterface
import java.net.SocketTimeoutException
import java.nio.ByteBuffer
import java.nio.ByteOrder
import java.util.concurrent.ConcurrentHashMap
import java.util.concurrent.atomic.AtomicBoolean
import java.util.concurrent.atomic.AtomicInteger
import java.util.concurrent.atomic.AtomicLong

enum class SuitabilityStatus {
    DIRECT_READY,
    RESTRICTED,
    BLOCKED,
}

data class SuitabilityResult(
    val isTesting: Boolean = false,
    val status: SuitabilityStatus? = null,
    val natLabel: String? = null,
    val stunRttMs: Long? = null,
    val publicIp: String? = null,
)

data class StunMapping(
    val server: String,
    val publicIp: String,
    val publicPort: Int,
    val rttMs: Long,
)

/**
 * RFC 5389 STUN + 1-Click Suitability Check + SKP2 Serverless UDP P2P Transport (PROTOCOL.md §12).
 */
object StunClient {
    private val STUN_SERVERS = listOf(
        "stun.cloudflare.com" to 3478,
        "stun.l.google.com" to 19302,
        "stun1.l.google.com" to 19302,
    )
    private const val MAGIC_COOKIE = 0x2112A442
    private val MAGIC_BYTES = byteArrayOf(0x21, 0x12, 0xA4.toByte(), 0x42)

    fun queryOnBoundSocket(socket: DatagramSocket, timeoutMs: Int = 2200): List<StunMapping> {
        val prevTimeout = runCatching { socket.soTimeout }.getOrDefault(0)
        val pendingTx = HashMap<String, Pair<String, Long>>()
        val resolved = ArrayList<StunMapping>(STUN_SERVERS.size)
        try {
            socket.soTimeout = 350
            for ((host, port) in STUN_SERVERS) {
                val addr = runCatching {
                    InetAddress.getAllByName(host).firstOrNull { it is Inet4Address }
                        ?: InetAddress.getByName(host)
                }.getOrNull() ?: continue
                val txId = E2eeCrypto.generateRandomBytes(12)
                val req = buildBindingRequest(txId)
                val txHex = E2eeCrypto.toHexLower(txId)
                pendingTx[txHex] = host to SystemClock.elapsedRealtime()
                runCatching {
                    socket.send(DatagramPacket(req, req.size, InetSocketAddress(addr, port)))
                }
            }
            if (pendingTx.isEmpty()) return emptyList()

            val deadline = SystemClock.elapsedRealtime() + timeoutMs
            val buf = ByteArray(1024)
            while (SystemClock.elapsedRealtime() < deadline && resolved.size < pendingTx.size) {
                val pkt = DatagramPacket(buf, buf.size)
                try {
                    socket.receive(pkt)
                } catch (_: SocketTimeoutException) {
                    continue
                } catch (_: Exception) {
                    break
                }
                val parsed = parseBindingResponse(pkt.data, pkt.offset, pkt.length, pendingTx) ?: continue
                if (resolved.none { it.server == parsed.server }) {
                    resolved.add(parsed)
                }
            }
        } finally {
            runCatching { socket.soTimeout = prevTimeout }
        }
        return resolved
    }

    suspend fun runSuitabilityTest(): SuitabilityResult = withContext(Dispatchers.IO) {
        val socket = runCatching { DatagramSocket() }.getOrNull()
            ?: return@withContext SuitabilityResult(isTesting = false, status = SuitabilityStatus.BLOCKED)
        try {
            val mappings = queryOnBoundSocket(socket, timeoutMs = 2500)
            if (mappings.isEmpty()) {
                return@withContext SuitabilityResult(
                    isTesting = false,
                    status = SuitabilityStatus.BLOCKED,
                    natLabel = "NAT tipi: Erişilemiyor",
                )
            }
            val minRtt = mappings.minOf { it.rttMs }
            val distinctPairs = mappings.map { "${it.publicIp}:${it.publicPort}" }.distinct()
            val first = mappings.first()
            return@withContext if (mappings.size >= 2 && distinctPairs.size == 1) {
                SuitabilityResult(
                    isTesting = false,
                    status = SuitabilityStatus.DIRECT_READY,
                    natLabel = "NAT tipi: Konik · Gecikme: $minRtt ms",
                    stunRttMs = minRtt,
                    publicIp = first.publicIp,
                )
            } else {
                val natText = if (distinctPairs.size > 1) "Simetrik" else "Tek Sunucu"
                SuitabilityResult(
                    isTesting = false,
                    status = SuitabilityStatus.RESTRICTED,
                    natLabel = "NAT tipi: $natText · Gecikme: $minRtt ms",
                    stunRttMs = minRtt,
                    publicIp = first.publicIp,
                )
            }
        } finally {
            runCatching { socket.close() }
        }
    }

    fun collectLocalIpv4s(): List<String> {
        val out = ArrayList<String>()
        runCatching {
            val ifaces = NetworkInterface.getNetworkInterfaces() ?: return@runCatching
            while (ifaces.hasMoreElements()) {
                val iface = ifaces.nextElement()
                if (!iface.isUp || iface.isLoopback) continue
                val addrs = iface.inetAddresses
                while (addrs.hasMoreElements()) {
                    val addr = addrs.nextElement()
                    if (addr is Inet4Address && !addr.isLoopbackAddress) {
                        addr.hostAddress?.let { out.add(it) }
                    }
                }
            }
        }
        return out
    }

    private fun buildBindingRequest(txId12: ByteArray): ByteArray {
        val buf = ByteBuffer.allocate(20).order(ByteOrder.BIG_ENDIAN)
        buf.putShort(0x0001.toShort())
        buf.putShort(0x0000.toShort())
        buf.putInt(MAGIC_COOKIE)
        buf.put(txId12, 0, 12)
        return buf.array()
    }

    private fun parseBindingResponse(
        data: ByteArray,
        offset: Int,
        length: Int,
        pendingTx: Map<String, Pair<String, Long>>,
    ): StunMapping? {
        if (length < 20) return null
        val buf = ByteBuffer.wrap(data, offset, length).order(ByteOrder.BIG_ENDIAN)
        val msgType = buf.short.toInt() and 0xFFFF
        val msgLen = buf.short.toInt() and 0xFFFF
        val cookie = buf.int
        if (msgType != 0x0101 || cookie != MAGIC_COOKIE) return null
        val txId = ByteArray(12)
        buf.get(txId)
        val txHex = E2eeCrypto.toHexLower(txId)
        val (server, sentElapsed) = pendingTx[txHex] ?: return null
        val rtt = (SystemClock.elapsedRealtime() - sentElapsed).coerceAtLeast(1L)

        val endLimit = (offset + 20 + msgLen).coerceAtMost(offset + length)
        var pos = offset + 20
        var fallbackAddr: Pair<String, Int>? = null
        while (pos + 4 <= endLimit) {
            val attrType = ((data[pos].toInt() and 0xFF) shl 8) or (data[pos + 1].toInt() and 0xFF)
            val attrLen = ((data[pos + 2].toInt() and 0xFF) shl 8) or (data[pos + 3].toInt() and 0xFF)
            val valPos = pos + 4
            if (valPos + attrLen > endLimit) break
            if (attrType == 0x0020) {
                parseAddressAttr(data, valPos, attrLen, xor = true, txId = txId)?.let { (ip, port) ->
                    return StunMapping(server, ip, port, rtt)
                }
            } else if (attrType == 0x0001 && fallbackAddr == null) {
                fallbackAddr = parseAddressAttr(data, valPos, attrLen, xor = false, txId = txId)
            }
            val padded = (attrLen + 3) and 3.inv()
            pos = valPos + padded
        }
        return fallbackAddr?.let { (ip, port) -> StunMapping(server, ip, port, rtt) }
    }

    private fun parseAddressAttr(
        data: ByteArray,
        pos: Int,
        len: Int,
        xor: Boolean,
        txId: ByteArray,
    ): Pair<String, Int>? {
        if (len < 8) return null
        val family = data[pos + 1].toInt() and 0xFF
        val rawPort = ((data[pos + 2].toInt() and 0xFF) shl 8) or (data[pos + 3].toInt() and 0xFF)
        val port = if (xor) rawPort xor 0x2112 else rawPort
        if (port !in 1..65535) return null
        return if (family == 0x01 && len >= 8) {
            val ipBytes = ByteArray(4) { i ->
                if (xor) (data[pos + 4 + i].toInt() xor MAGIC_BYTES[i].toInt()).toByte() else data[pos + 4 + i]
            }
            val ip = InetAddress.getByAddress(ipBytes).hostAddress ?: return null
            ip to port
        } else if (family == 0x02 && len >= 20) {
            val mask = ByteArray(16)
            System.arraycopy(MAGIC_BYTES, 0, mask, 0, 4)
            System.arraycopy(txId, 0, mask, 4, 12)
            val ipBytes = ByteArray(16) { i ->
                if (xor) (data[pos + 4 + i].toInt() xor mask[i].toInt()).toByte() else data[pos + 4 + i]
            }
            val ip = InetAddress.getByAddress(ipBytes).hostAddress ?: return null
            ip to port
        } else {
            null
        }
    }
}

/**
 * SKP2 Direct UDP P2P Connection (PROTOCOL.md §12.3).
 * MTU <= 1200 B, hole punching, reliable seq/ack/retransmit/frag, RTT via ACK, MEDIA_FRAG + keyframe request, KEEPALIVE.
 */
class Skp2P2pSession(
    private val socket: DatagramSocket,
    private val scope: CoroutineScope,
    private val offerNonceBytes: ByteArray,
    private val answerNonceBytes: ByteArray,
    private val candidateTargets: List<InetSocketAddress>,
    private val onReliableMessage: (ByteArray) -> Unit,
    private val onMediaFrame: (kind: Int, payload: ByteArray) -> Unit,
    private val onRequestKeyframe: () -> Unit,
    private val onRttUpdated: (Long) -> Unit,
    private val onDisconnected: (String?) -> Unit,
) {
    companion object {
        private val MAGIC = byteArrayOf(0x53, 0x4B, 0x50, 0x32) // "SKP2"
        private const val TYPE_PUNCH: Byte = 0x01
        private const val TYPE_PUNCH_ACK: Byte = 0x02
        private const val TYPE_RELIABLE: Byte = 0x03
        private const val TYPE_ACK: Byte = 0x04
        private const val TYPE_MEDIA_FRAG: Byte = 0x05
        private const val TYPE_KEEPALIVE: Byte = 0x06

        private const val MAX_MTU = 1200
        private const val RELIABLE_HEADER_SIZE = 18
        private const val RELIABLE_MAX_CHUNK = MAX_MTU - RELIABLE_HEADER_SIZE // 1182 B
        private const val MEDIA_HEADER_SIZE = 14
        private const val MEDIA_MAX_CHUNK = MAX_MTU - MEDIA_HEADER_SIZE // 1186 B

        private const val PUNCH_INTERVAL_MS = 150L
        private const val PUNCH_TIMEOUT_MS = 10_000L
        private const val KEEPALIVE_INTERVAL_MS = 5_000L
        private const val IDLE_TIMEOUT_MS = 15_000L
    }

    private data class UnackedPacket(
        val seq: Long,
        val bytes: ByteArray,
        val firstSentElapsed: Long,
        var lastSentElapsed: Long,
        var retries: Int = 0,
    )

    private data class ReliableMsgGroup(
        val baseSeq: Long,
        val fragCnt: Int,
        val frags: Array<ByteArray?>,
        var receivedCount: Int = 0,
    )

    private data class MediaFrameAssembly(
        val frameId: Long,
        val kind: Int,
        val fragCnt: Int,
        val createdElapsed: Long,
        val frags: Array<ByteArray?>,
        var receivedCount: Int = 0,
    )

    private val closed = AtomicBoolean(false)
    private val punched = AtomicBoolean(false)
    private val punchSignal = CompletableDeferred<Boolean>()
    @Volatile
    var remoteAddress: InetSocketAddress? = null
        private set

    private val txSeq = AtomicLong(0L)
    private val mediaFrameId = AtomicInteger(0)
    private val lastRxElapsed = AtomicLong(SystemClock.elapsedRealtime())
    private val lastRttMs = AtomicLong(40L)

    private val unacked = ConcurrentHashMap<Long, UnackedPacket>()
    private val sentTimeElapsed = ConcurrentHashMap<Long, Long>()
    private val pendingKeepalives = ConcurrentHashMap<Long, Long>()

    private val rxLock = Any()
    private var nextExpectedSeq = 1L
    private val highestDeliveredSeq = AtomicLong(0L)
    private val rxGroups = HashMap<Long, ReliableMsgGroup>()

    private val mediaRxLock = Any()
    private val mediaAssemblies = LinkedHashMap<Long, MediaFrameAssembly>()
    private var lastCompletedVideoFrameId = -1L

    private var rxJob: Job? = null
    private var txJob: Job? = null
    private var maintenanceJob: Job? = null
    private val ctrlTxQueue = Channel<Pair<ByteArray, InetSocketAddress>>(capacity = 256)
    private val mediaTxQueue = Channel<Pair<ByteArray, InetSocketAddress>>(capacity = 256)
    private val txSignal = Channel<Unit>(Channel.CONFLATED)

    fun isConnected(): Boolean = !closed.get() && punched.get() && remoteAddress != null

    fun pendingReliableBytes(): Long {
        var sum = 0L
        for (pkt in unacked.values) {
            sum += pkt.bytes.size
        }
        return sum
    }

    suspend fun punchAndConnect(): Boolean {
        startLoops()
        val punchLoopJob = scope.launch(Dispatchers.IO) {
            while (isActive && !closed.get() && !punched.get()) {
                for (target in candidateTargets) {
                    sendPunch(TYPE_PUNCH, answerNonceBytes, target)
                }
                delay(PUNCH_INTERVAL_MS)
            }
        }
        val ok = withTimeoutOrNull(PUNCH_TIMEOUT_MS) { punchSignal.await() } == true
        punchLoopJob.cancel()
        if (!ok || !punched.get()) {
            close("Doğrudan P2P bağlantısı kurulamadı (zaman aşımı)")
            return false
        }
        return true
    }

    fun sendReliable(payload: ByteArray): Boolean {
        if (closed.get()) return false
        val target = remoteAddress ?: return false

        val fragCnt = ((payload.size + RELIABLE_MAX_CHUNK - 1) / RELIABLE_MAX_CHUNK).coerceAtLeast(1)
        if (fragCnt > 65535) return false

        val ackSnapshot = (highestDeliveredSeq.get() and 0xFFFFFFFFL).toInt()
        for (idx in 0 until fragCnt) {
            val start = idx * RELIABLE_MAX_CHUNK
            val end = minOf(payload.size, start + RELIABLE_MAX_CHUNK)
            val chunkLen = end - start
            val seq = txSeq.incrementAndGet()
            val buf = ByteBuffer.allocate(RELIABLE_HEADER_SIZE + chunkLen).order(ByteOrder.BIG_ENDIAN)
            buf.put(MAGIC)
            buf.put(TYPE_RELIABLE)
            buf.putInt((seq and 0xFFFFFFFFL).toInt())
            buf.putInt(ackSnapshot)
            buf.putShort((idx and 0xFFFF).toShort())
            buf.putShort((fragCnt and 0xFFFF).toShort())
            buf.put(0x00.toByte())
            buf.put(payload, start, chunkLen)
            val pktBytes = buf.array()
            val now = SystemClock.elapsedRealtime()
            unacked[seq] = UnackedPacket(seq, pktBytes, now, now)
            sentTimeElapsed[seq] = now
            sendDatagram(pktBytes, target)
        }
        return true
    }

    fun sendMediaFrag(kind: Int, payload: ByteArray): Boolean {
        if (closed.get() || !punched.get()) return false
        val target = remoteAddress ?: return false
        val fragCnt = ((payload.size + MEDIA_MAX_CHUNK - 1) / MEDIA_MAX_CHUNK).coerceAtLeast(1)
        if (fragCnt > 65535) return false
        val frameId = mediaFrameId.incrementAndGet()
        for (idx in 0 until fragCnt) {
            val start = idx * MEDIA_MAX_CHUNK
            val end = minOf(payload.size, start + MEDIA_MAX_CHUNK)
            val chunkLen = end - start
            val buf = ByteBuffer.allocate(MEDIA_HEADER_SIZE + chunkLen).order(ByteOrder.BIG_ENDIAN)
            buf.put(MAGIC)
            buf.put(TYPE_MEDIA_FRAG)
            buf.putInt(frameId)
            buf.putShort((idx and 0xFFFF).toShort())
            buf.putShort((fragCnt and 0xFFFF).toShort())
            buf.put((kind and 0xFF).toByte())
            buf.put(payload, start, chunkLen)
            sendMediaDatagram(buf.array(), target)
        }
        return true
    }

    fun close(reason: String? = null) {
        if (!closed.compareAndSet(false, true)) return
        punchSignal.complete(false)
        ctrlTxQueue.close()
        mediaTxQueue.close()
        txSignal.close()
        rxJob?.cancel()
        txJob?.cancel()
        maintenanceJob?.cancel()
        rxJob = null
        txJob = null
        maintenanceJob = null
        unacked.clear()
        sentTimeElapsed.clear()
        pendingKeepalives.clear()
        synchronized(rxLock) { rxGroups.clear() }
        synchronized(mediaRxLock) { mediaAssemblies.clear() }
        runCatching { socket.close() }
        onDisconnected(reason)
    }

    fun hasRetryingReliable(): Boolean = unacked.values.any { it.retries > 0 }

    private fun startLoops() {
        txJob = scope.launch(Dispatchers.IO) {
            while (isActive && !closed.get()) {
                // Strictly prioritize control/reliable/ACK/keepalive packets ahead of media fragments
                val next = ctrlTxQueue.tryReceive().getOrNull()
                    ?: mediaTxQueue.tryReceive().getOrNull()
                if (next != null) {
                    val (bytes, target) = next
                    runCatching {
                        socket.send(DatagramPacket(bytes, bytes.size, target))
                    }
                    continue
                }
                val sig = txSignal.receiveCatching()
                if (sig.isClosed) break
            }
        }

        rxJob = scope.launch(Dispatchers.IO) {
            runCatching { socket.soTimeout = 300 }
            val buf = ByteArray(2048)
            while (isActive && !closed.get()) {
                val pkt = DatagramPacket(buf, buf.size)
                try {
                    socket.receive(pkt)
                } catch (_: SocketTimeoutException) {
                    continue
                } catch (_: Exception) {
                    if (!closed.get()) close("P2P soket hatası")
                    break
                }
                handleIncomingDatagram(pkt)
            }
        }

        maintenanceJob = scope.launch(Dispatchers.IO) {
            var lastKeepaliveElapsed = SystemClock.elapsedRealtime()
            while (isActive && !closed.get()) {
                delay(45L)
                val now = SystemClock.elapsedRealtime()
                if (punched.get()) {
                    if (now - lastRxElapsed.get() > IDLE_TIMEOUT_MS) {
                        close("Uzak P2P bağlantısı zaman aşımına uğradı")
                        break
                    }
                    val target = remoteAddress
                    if (target != null) {
                        val rto = (lastRttMs.get() * 2L).coerceIn(140L, 1000L)
                        for ((seq, entry) in unacked) {
                            if (now - entry.lastSentElapsed >= rto) {
                                if (now - entry.firstSentElapsed > 12_000L || entry.retries >= 28) {
                                    close("P2P paket teslimi başarısız")
                                    return@launch
                                }
                                entry.lastSentElapsed = now
                                entry.retries++
                                sendDatagram(entry.bytes, target)
                            }
                        }
                        if (now - lastKeepaliveElapsed >= KEEPALIVE_INTERVAL_MS) {
                            lastKeepaliveElapsed = now
                            val tsMs = System.currentTimeMillis()
                            pendingKeepalives[tsMs] = now
                            if (pendingKeepalives.size > 16) {
                                pendingKeepalives.keys.minOrNull()?.let { pendingKeepalives.remove(it) }
                            }
                            sendKeepalive(tsMs, target)
                        }
                    }
                }
                pruneStaleMediaFrames(now)
            }
        }
    }

    private fun handleIncomingDatagram(pkt: DatagramPacket) {
        val len = pkt.length
        val off = pkt.offset
        val data = pkt.data
        if (len < 5) return
        if (data[off] != MAGIC[0] || data[off + 1] != MAGIC[1] || data[off + 2] != MAGIC[2] || data[off + 3] != MAGIC[3]) {
            return
        }
        val msgType = data[off + 4]
        val senderAddr = InetSocketAddress(pkt.address, pkt.port)

        when (msgType) {
            TYPE_PUNCH -> {
                if (len < 21) return
                val nonce = data.copyOfRange(off + 5, off + 21)
                if (!matchesSessionNonce(nonce)) return
                lastRxElapsed.set(SystemClock.elapsedRealtime())
                remoteAddress = senderAddr
                punched.set(true)
                sendPunch(TYPE_PUNCH_ACK, nonce, senderAddr)
                punchSignal.complete(true)
            }

            TYPE_PUNCH_ACK -> {
                if (len < 21) return
                val nonce = data.copyOfRange(off + 5, off + 21)
                if (!matchesSessionNonce(nonce)) return
                lastRxElapsed.set(SystemClock.elapsedRealtime())
                remoteAddress = senderAddr
                punched.set(true)
                punchSignal.complete(true)
            }

            TYPE_RELIABLE -> {
                if (len < RELIABLE_HEADER_SIZE) return
                lastRxElapsed.set(SystemClock.elapsedRealtime())
                val bb = ByteBuffer.wrap(data, off + 5, len - 5).order(ByteOrder.BIG_ENDIAN)
                val seq = bb.int.toLong() and 0xFFFFFFFFL
                val cumulativeAck = bb.int.toLong() and 0xFFFFFFFFL
                val fragIdx = bb.short.toInt() and 0xFFFF
                val fragCnt = bb.short.toInt() and 0xFFFF
                bb.get() // flags
                if (seq == 0L || fragCnt == 0 || fragIdx >= fragCnt) return
                val chunk = ByteArray(len - RELIABLE_HEADER_SIZE)
                bb.get(chunk)

                if (cumulativeAck > 0L) {
                    val it = unacked.entries.iterator()
                    while (it.hasNext()) {
                        if (it.next().key <= cumulativeAck) it.remove()
                    }
                    val tsIt = sentTimeElapsed.entries.iterator()
                    while (tsIt.hasNext()) {
                        if (tsIt.next().key <= cumulativeAck) tsIt.remove()
                    }
                }
                remoteAddress?.let { sendAck(seq, System.currentTimeMillis(), it) }
                handleReliableFragment(seq, fragIdx, fragCnt, chunk)
            }

            TYPE_ACK -> {
                if (len < 17) return
                lastRxElapsed.set(SystemClock.elapsedRealtime())
                val bb = ByteBuffer.wrap(data, off + 5, 12).order(ByteOrder.BIG_ENDIAN)
                val ackSeq = bb.int.toLong() and 0xFFFFFFFFL
                val echoTsMs = bb.long
                val now = SystemClock.elapsedRealtime()
                if (ackSeq > 0L) {
                    val entry = unacked.remove(ackSeq)
                    val sentAt = sentTimeElapsed.remove(ackSeq)
                    // Karn's algorithm: only measure RTT for non-retransmitted packets
                    if (entry != null && entry.retries == 0 && sentAt != null) {
                        val rtt = (now - sentAt).coerceAtLeast(1L)
                        lastRttMs.set(rtt)
                        onRttUpdated(rtt)
                    }
                } else if (echoTsMs > 0L) {
                    val sentAt = pendingKeepalives.remove(echoTsMs)
                    val rtt = if (sentAt != null) {
                        (now - sentAt).coerceAtLeast(1L)
                    } else {
                        (System.currentTimeMillis() - echoTsMs).coerceAtLeast(1L)
                    }
                    lastRttMs.set(rtt)
                    onRttUpdated(rtt)
                }
            }

            TYPE_MEDIA_FRAG -> {
                if (len < MEDIA_HEADER_SIZE) return
                lastRxElapsed.set(SystemClock.elapsedRealtime())
                val bb = ByteBuffer.wrap(data, off + 5, len - 5).order(ByteOrder.BIG_ENDIAN)
                val frameId = bb.int.toLong() and 0xFFFFFFFFL
                val fragIdx = bb.short.toInt() and 0xFFFF
                val fragCnt = bb.short.toInt() and 0xFFFF
                val kind = bb.get().toInt() and 0xFF
                if (fragCnt == 0 || fragCnt > 1024 || fragIdx >= fragCnt) return
                val chunk = ByteArray(len - MEDIA_HEADER_SIZE)
                bb.get(chunk)
                handleMediaFragment(frameId, fragIdx, fragCnt, kind, chunk)
            }

            TYPE_KEEPALIVE -> {
                if (len < 13) return
                lastRxElapsed.set(SystemClock.elapsedRealtime())
                val tsMs = ByteBuffer.wrap(data, off + 5, 8).order(ByteOrder.BIG_ENDIAN).long
                remoteAddress?.let { sendAck(0L, tsMs, it) }
            }
        }
    }

    private fun handleReliableFragment(seq: Long, fragIdx: Int, fragCnt: Int, chunk: ByteArray) {
        val readyMessages = ArrayList<ByteArray>()
        synchronized(rxLock) {
            if (seq < nextExpectedSeq) return
            val baseSeq = seq - fragIdx.toLong()
            if (baseSeq < nextExpectedSeq) return
            val group = rxGroups.getOrPut(baseSeq) {
                ReliableMsgGroup(baseSeq, fragCnt, arrayOfNulls(fragCnt))
            }
            if (group.fragCnt == fragCnt && group.frags[fragIdx] == null) {
                group.frags[fragIdx] = chunk
                group.receivedCount++
            }
            while (true) {
                val nextGroup = rxGroups[nextExpectedSeq] ?: break
                if (nextGroup.receivedCount < nextGroup.fragCnt) break
                rxGroups.remove(nextExpectedSeq)
                var totalSize = 0
                for (f in nextGroup.frags) totalSize += f?.size ?: 0
                val assembled = ByteArray(totalSize)
                var pos = 0
                for (f in nextGroup.frags) {
                    if (f != null) {
                        System.arraycopy(f, 0, assembled, pos, f.size)
                        pos += f.size
                    }
                }
                nextExpectedSeq += nextGroup.fragCnt.toLong()
                highestDeliveredSeq.set(nextExpectedSeq - 1L)
                readyMessages.add(assembled)
            }
        }
        for (msg in readyMessages) {
            onReliableMessage(msg)
        }
    }

    private fun handleMediaFragment(frameId: Long, fragIdx: Int, fragCnt: Int, kind: Int, chunk: ByteArray) {
        var assembled: ByteArray? = null
        var droppedVideo = false
        synchronized(mediaRxLock) {
            if (kind == 1 && lastCompletedVideoFrameId >= 0L && frameId <= lastCompletedVideoFrameId) {
                return
            }
            val key = (kind.toLong() shl 32) or frameId
            val entry = mediaAssemblies.getOrPut(key) {
                MediaFrameAssembly(frameId, kind, fragCnt, SystemClock.elapsedRealtime(), arrayOfNulls(fragCnt))
            }
            if (entry.fragCnt == fragCnt && entry.frags[fragIdx] == null) {
                entry.frags[fragIdx] = chunk
                entry.receivedCount++
            }
            if (entry.receivedCount == entry.fragCnt) {
                mediaAssemblies.remove(key)
                var total = 0
                for (f in entry.frags) total += f?.size ?: 0
                val out = ByteArray(total)
                var pos = 0
                for (f in entry.frags) {
                    if (f != null) {
                        System.arraycopy(f, 0, out, pos, f.size)
                        pos += f.size
                    }
                }
                assembled = out
                if (kind == 1) {
                    lastCompletedVideoFrameId = frameId
                    val it = mediaAssemblies.entries.iterator()
                    while (it.hasNext()) {
                        val other = it.next().value
                        if (other.kind == 1 && other.frameId < frameId) {
                            it.remove()
                            droppedVideo = true
                        }
                    }
                }
            } else if (mediaAssemblies.size > 10) {
                val oldestKey = mediaAssemblies.keys.firstOrNull()
                if (oldestKey != null) {
                    val evicted = mediaAssemblies.remove(oldestKey)
                    if (evicted?.kind == 1) droppedVideo = true
                }
            }
        }
        if (droppedVideo) {
            onRequestKeyframe()
        }
        if (assembled != null) {
            onMediaFrame(kind, assembled!!)
        }
    }

    private fun pruneStaleMediaFrames(now: Long) {
        var droppedVideo = false
        synchronized(mediaRxLock) {
            val it = mediaAssemblies.entries.iterator()
            while (it.hasNext()) {
                val entry = it.next().value
                if (now - entry.createdElapsed > 160L) {
                    it.remove()
                    if (entry.kind == 1) droppedVideo = true
                }
            }
        }
        if (droppedVideo) {
            onRequestKeyframe()
        }
    }

    private fun matchesSessionNonce(nonce: ByteArray): Boolean {
        return nonce.contentEquals(offerNonceBytes) || nonce.contentEquals(answerNonceBytes)
    }

    private fun sendPunch(type: Byte, nonce16: ByteArray, target: InetSocketAddress) {
        val pkt = ByteArray(21)
        System.arraycopy(MAGIC, 0, pkt, 0, 4)
        pkt[4] = type
        System.arraycopy(nonce16, 0, pkt, 5, 16)
        sendDatagram(pkt, target)
    }

    private fun sendAck(ackSeq: Long, echoTsMs: Long, target: InetSocketAddress) {
        val buf = ByteBuffer.allocate(17).order(ByteOrder.BIG_ENDIAN)
        buf.put(MAGIC)
        buf.put(TYPE_ACK)
        buf.putInt((ackSeq and 0xFFFFFFFFL).toInt())
        buf.putLong(echoTsMs)
        sendDatagram(buf.array(), target)
    }

    private fun sendKeepalive(tsMs: Long, target: InetSocketAddress) {
        val buf = ByteBuffer.allocate(13).order(ByteOrder.BIG_ENDIAN)
        buf.put(MAGIC)
        buf.put(TYPE_KEEPALIVE)
        buf.putLong(tsMs)
        sendDatagram(buf.array(), target)
    }

    private fun sendDatagram(bytes: ByteArray, target: InetSocketAddress) {
        if (closed.get()) return
        ctrlTxQueue.trySend(bytes to target)
        txSignal.trySend(Unit)
    }

    private fun sendMediaDatagram(bytes: ByteArray, target: InetSocketAddress) {
        if (closed.get()) return
        mediaTxQueue.trySend(bytes to target)
        txSignal.trySend(Unit)
    }
}
