package com.senkron.app.sync

import android.Manifest
import android.annotation.SuppressLint
import android.bluetooth.BluetoothAdapter
import android.bluetooth.BluetoothClass
import android.bluetooth.BluetoothDevice
import android.bluetooth.BluetoothManager
import android.bluetooth.BluetoothSocket
import android.content.Context
import android.content.pm.PackageManager
import android.os.Build
import androidx.core.content.ContextCompat
import com.senkron.app.protocol.ProtocolConstants
import java.io.BufferedOutputStream
import java.io.DataInputStream
import java.io.IOException
import java.util.ArrayDeque
import java.util.UUID
import java.util.concurrent.atomic.AtomicBoolean
import java.util.concurrent.atomic.AtomicLong

/** OS-bonded Bluetooth device shown in the picker (no raw MAC in primary UI text). */
data class BondedBtDevice(
    val name: String,
    val address: String,
    val isComputer: Boolean,
)

enum class BtAvailability {
    AVAILABLE,
    NO_ADAPTER,
    ADAPTER_OFF,
    PERMISSION_MISSING,
}

object BluetoothSupport {
    val SERVICE_UUID: UUID = UUID.fromString(ProtocolConstants.BT_SERVICE_UUID)

    fun requiredRuntimePermissions(): Array<String> =
        if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.S) {
            arrayOf(Manifest.permission.BLUETOOTH_CONNECT, Manifest.permission.BLUETOOTH_SCAN)
        } else {
            emptyArray()
        }

    fun hasConnectPermission(context: Context): Boolean {
        if (Build.VERSION.SDK_INT < Build.VERSION_CODES.S) return true
        return ContextCompat.checkSelfPermission(context, Manifest.permission.BLUETOOTH_CONNECT) ==
            PackageManager.PERMISSION_GRANTED
    }

    fun hasScanPermission(context: Context): Boolean {
        if (Build.VERSION.SDK_INT < Build.VERSION_CODES.S) return true
        return ContextCompat.checkSelfPermission(context, Manifest.permission.BLUETOOTH_SCAN) ==
            PackageManager.PERMISSION_GRANTED
    }

    fun adapter(context: Context): BluetoothAdapter? =
        runCatching {
            (context.applicationContext.getSystemService(Context.BLUETOOTH_SERVICE) as? BluetoothManager)?.adapter
        }.getOrNull()

    fun availability(context: Context): BtAvailability {
        val adapter = adapter(context) ?: return BtAvailability.NO_ADAPTER
        if (!hasConnectPermission(context)) return BtAvailability.PERMISSION_MISSING
        val enabled = runCatching { adapter.isEnabled }.getOrDefault(false)
        return if (enabled) BtAvailability.AVAILABLE else BtAvailability.ADAPTER_OFF
    }

    /**
     * Lists OS-bonded devices, computers first. Returns empty when the adapter is missing/off or
     * `BLUETOOTH_CONNECT` is not granted (never throws).
     */
    @SuppressLint("MissingPermission")
    fun listBondedBluetoothDevices(context: Context): List<BondedBtDevice> {
        if (!hasConnectPermission(context)) return emptyList()
        val adapter = adapter(context) ?: return emptyList()
        return runCatching {
            if (!adapter.isEnabled) return@runCatching emptyList()
            adapter.bondedDevices.orEmpty().map { device ->
                val major = runCatching { device.bluetoothClass?.majorDeviceClass }.getOrNull()
                BondedBtDevice(
                    name = runCatching { device.name }.getOrNull()?.takeIf { it.isNotBlank() } ?: "Bluetooth Cihazı",
                    address = device.address,
                    isComputer = major == BluetoothClass.Device.Major.COMPUTER,
                )
            }.sortedWith(compareByDescending<BondedBtDevice> { it.isComputer }.thenBy { it.name.lowercase() })
        }.getOrDefault(emptyList())
    }
}

/**
 * Bluetooth Classic RFCOMM/SPP session to the Senkron desktop service.
 *
 * Wire format (PROTOCOL.md §13): every message is `[len: u32 BE][payload]` with `1 <= len <= 6 MiB`.
 * Payloads starting with `{` are plaintext JSON (pre-trust only); post-trust frames are `SKEN` envelopes.
 *
 * TX runs on a dedicated writer thread with two lanes (control > bulk) so `ping` / `remote_input`
 * never wait behind 32 KiB file chunks. Callers never block.
 */
class BtRfcommSession private constructor(
    private val socket: BluetoothSocket,
    val remoteAddress: String,
    val remoteName: String,
    private val onFrame: (ByteArray) -> Unit,
    private val onClosed: (String?) -> Unit,
) {
    private data class BtTxFrame(
        val payload: ByteArray,
        val innerType: Int?, // null = pre-trust plaintext JSON; non-null = encrypt on wire right before send
    )

    @Volatile
    var e2eeSession: E2eeCrypto.Session? = null

    private val closed = AtomicBoolean(false)
    private val queuedBytes = AtomicLong(0L)
    private val txLock = Object()
    private val ctrlQueue = ArrayDeque<BtTxFrame>()
    private val bulkQueue = ArrayDeque<BtTxFrame>()
    private var readerThread: Thread? = null
    private var writerThread: Thread? = null

    private fun startLoops() {
        readerThread = Thread({ readLoop() }, "senkron_bt_rx").apply {
            isDaemon = true
            start()
        }
        writerThread = Thread({ writeLoop() }, "senkron_bt_tx").apply {
            isDaemon = true
            start()
        }
    }

    fun isOpen(): Boolean = !closed.get()

    fun queuedBytes(): Long = queuedBytes.get()

    /** High-priority lane: pre-trust plaintext JSON. */
    fun sendCtrl(payload: ByteArray): Boolean = enqueue(BtTxFrame(payload, null), control = true)

    /** High-priority lane: post-trust encrypted control JSON (encrypted right before RFCOMM write). */
    fun sendCtrlEncrypted(innerType: Int, payload: ByteArray): Boolean =
        enqueue(BtTxFrame(payload, innerType), control = true)

    /** Bulk lane: file chunks, ordered file_complete, screen frames (encrypted right before RFCOMM write). */
    fun sendBulkEncrypted(innerType: Int, payload: ByteArray): Boolean =
        enqueue(BtTxFrame(payload, innerType), control = false)

    private fun enqueue(frame: BtTxFrame, control: Boolean): Boolean {
        if (closed.get()) return false
        val payload = frame.payload
        if (payload.isEmpty() || payload.size > ProtocolConstants.BT_FRAME_MAX_BYTES) return false
        synchronized(txLock) {
            if (control) {
                if (ctrlQueue.size >= MAX_CTRL_QUEUE) return false
                ctrlQueue.addLast(frame)
            } else {
                if (bulkQueue.size >= MAX_BULK_QUEUE) return false
                bulkQueue.addLast(frame)
            }
            queuedBytes.addAndGet(payload.size.toLong() + 4L)
            txLock.notifyAll()
        }
        return true
    }

    private fun writeLoop() {
        val out = try {
            BufferedOutputStream(socket.outputStream, 16 * 1024)
        } catch (e: IOException) {
            closeInternal(e.message ?: "Bluetooth yazma akışı açılamadı")
            return
        }
        val header = ByteArray(4)
        try {
            while (!closed.get()) {
                var isCtrl = false
                val next: BtTxFrame = synchronized(txLock) {
                    while (!closed.get() && ctrlQueue.isEmpty() && bulkQueue.isEmpty()) {
                        txLock.wait(500L)
                    }
                    if (closed.get()) return
                    val ctrl = ctrlQueue.pollFirst()
                    if (ctrl != null) {
                        isCtrl = true
                        ctrl
                    } else {
                        bulkQueue.pollFirst()
                    }
                } ?: continue
                val trackedBytes = next.payload.size.toLong() + 4L
                val wire = if (next.innerType != null) {
                    val e2ee = e2eeSession
                    if (e2ee == null) {
                        queuedBytes.addAndGet(-trackedBytes)
                        continue
                    }
                    e2ee.encrypt(next.innerType, next.payload)
                } else {
                    next.payload
                }
                val len = wire.size
                header[0] = (len ushr 24).toByte()
                header[1] = (len ushr 16).toByte()
                header[2] = (len ushr 8).toByte()
                header[3] = len.toByte()
                out.write(header)
                out.write(wire)
                val hasMore = synchronized(txLock) { ctrlQueue.isNotEmpty() || bulkQueue.isNotEmpty() }
                if (isCtrl || !hasMore) out.flush()
                queuedBytes.addAndGet(-trackedBytes)
            }
        } catch (_: InterruptedException) {
        } catch (e: IOException) {
            closeInternal(e.message ?: "Bluetooth bağlantısı koptu")
        }
    }

    private fun readLoop() {
        try {
            val input = DataInputStream(socket.inputStream)
            while (!closed.get()) {
                val len = input.readInt()
                if (len <= 0 || len > ProtocolConstants.BT_FRAME_MAX_BYTES) {
                    closeInternal("Geçersiz Bluetooth çerçevesi")
                    return
                }
                val buf = ByteArray(len)
                input.readFully(buf)
                runCatching { onFrame(buf) }
            }
        } catch (e: IOException) {
            closeInternal(if (closed.get()) null else (e.message ?: "Bluetooth bağlantısı koptu"))
        }
    }

    fun close() {
        closeInternal(null, notify = false)
    }

    private fun closeInternal(reason: String?, notify: Boolean = true) {
        if (!closed.compareAndSet(false, true)) return
        synchronized(txLock) {
            ctrlQueue.clear()
            bulkQueue.clear()
            queuedBytes.set(0L)
            txLock.notifyAll()
        }
        runCatching { socket.close() }
        if (notify) runCatching { onClosed(reason) }
    }

    companion object {
        private const val MAX_CTRL_QUEUE = 128
        private const val MAX_BULK_QUEUE = 16

        private val connectGeneration = AtomicLong(0L)

        @Volatile
        private var connectingSocket: BluetoothSocket? = null

        /** Immediately invalidates and closes any in-flight blocking `socket.connect()` call. */
        fun abortPendingConnect() {
            connectGeneration.incrementAndGet()
            val sock = connectingSocket
            connectingSocket = null
            if (sock != null) runCatching { sock.close() }
        }

        /**
         * Blocking connect (call from Dispatchers.IO). Cancels discovery, waits 150 ms
         * (MIUI/HyperOS discovery-teardown settle), tries a secure RFCOMM socket and falls back to
         * an insecure one (link-layer security is not relied upon: SKEN is mandatory over BT).
         */
        @SuppressLint("MissingPermission")
        @Throws(IOException::class)
        fun connect(
            context: Context,
            address: String,
            onFrame: (ByteArray) -> Unit,
            onClosed: (String?) -> Unit,
        ): BtRfcommSession {
            val gen = connectGeneration.get()
            if (!BluetoothSupport.hasConnectPermission(context)) {
                throw IOException("Bluetooth izni verilmedi")
            }
            val adapter = BluetoothSupport.adapter(context) ?: throw IOException("Bluetooth adaptörü bulunamadı")
            if (!adapter.isEnabled) throw IOException("Bluetooth kapalı")
            if (!BluetoothAdapter.checkBluetoothAddress(address)) throw IOException("Geçersiz Bluetooth adresi")
            val device: BluetoothDevice = adapter.getRemoteDevice(address)
            if (BluetoothSupport.hasScanPermission(context)) {
                runCatching { adapter.cancelDiscovery() }
            }
            try {
                Thread.sleep(150L)
            } catch (_: InterruptedException) {
                throw IOException("Bluetooth bağlantısı iptal edildi")
            }
            if (gen != connectGeneration.get()) {
                throw IOException("Bluetooth bağlantısı iptal edildi")
            }
            val name = runCatching { device.name }.getOrNull()?.takeIf { it.isNotBlank() } ?: "Bilgisayar"

            var lastError: IOException? = null
            val attempts: List<() -> BluetoothSocket> = listOf(
                { device.createRfcommSocketToServiceRecord(BluetoothSupport.SERVICE_UUID) },
                { device.createInsecureRfcommSocketToServiceRecord(BluetoothSupport.SERVICE_UUID) },
            )
            for (factory in attempts) {
                if (Thread.currentThread().isInterrupted || gen != connectGeneration.get()) {
                    throw IOException("Bluetooth bağlantısı iptal edildi")
                }
                val socket = try {
                    factory()
                } catch (e: IOException) {
                    lastError = e
                    continue
                }
                connectingSocket = socket
                if (gen != connectGeneration.get()) {
                    if (connectingSocket === socket) connectingSocket = null
                    runCatching { socket.close() }
                    throw IOException("Bluetooth bağlantısı iptal edildi")
                }
                try {
                    socket.connect()
                    if (connectingSocket === socket) connectingSocket = null
                    if (gen != connectGeneration.get() || Thread.currentThread().isInterrupted) {
                        runCatching { socket.close() }
                        throw IOException("Bluetooth bağlantısı iptal edildi")
                    }
                    val session = BtRfcommSession(socket, address, name, onFrame, onClosed)
                    session.startLoops()
                    return session
                } catch (e: IOException) {
                    if (connectingSocket === socket) connectingSocket = null
                    lastError = e
                    runCatching { socket.close() }
                }
            }
            throw lastError ?: IOException("Bluetooth bağlantısı kurulamadı")
        }
    }
}
