package com.senkron.app.sync

import android.content.BroadcastReceiver
import android.content.Context
import android.content.Intent
import android.content.IntentFilter
import android.net.ConnectivityManager
import android.net.Network
import android.net.NetworkCapabilities
import android.net.NetworkRequest
import android.os.BatteryManager
import android.os.Build
import android.provider.Settings
import androidx.core.content.ContextCompat
import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.Job
import kotlinx.coroutines.SupervisorJob
import kotlinx.coroutines.delay
import kotlinx.coroutines.flow.MutableStateFlow
import kotlinx.coroutines.flow.StateFlow
import kotlinx.coroutines.flow.asStateFlow
import kotlinx.coroutines.isActive
import kotlinx.coroutines.launch
import java.net.Inet4Address
import java.net.InetAddress
import java.net.NetworkInterface

/**
 * Snapshot of the wired USB link as seen from the phone.
 *
 * - [cableAttached]: USB data cable is plugged into a host (USB_STATE `connected`).
 * - [tetheringActive]: an RNDIS / CDC-NCM tethering interface has an IPv4 address.
 * - [adbAvailable]: USB debugging function is active (ADB reverse bridge may exist on 127.0.0.1).
 * - [usbLocalIp]: phone-side IPv4 of the tethering interface, if any.
 */
data class UsbLinkState(
    val cableAttached: Boolean = false,
    val tetheringActive: Boolean = false,
    val adbAvailable: Boolean = false,
    val usbLocalIp: String? = null,
    val usbInterfaceName: String? = null,
)

/**
 * Zero-dependency hybrid USB detector:
 *  1. Sticky `android.hardware.usb.action.USB_STATE` broadcast (cable / rndis / ncm / adb flags),
 *  2. [NetworkInterface] scan for `rndis*`, `ncm*`, `usb*` IPv4 interfaces,
 *  3. [ConnectivityManager] callbacks (incl. `TRANSPORT_USB` on API 31+) as re-scan triggers.
 */
object UsbLinkMonitor {

    private const val ACTION_USB_STATE = "android.hardware.usb.action.USB_STATE"
    private const val EXTRA_CONNECTED = "connected"
    private const val EXTRA_CONFIGURED = "configured"
    private const val EXTRA_ADB = "adb"

    private val lock = Any()
    private val scope = CoroutineScope(SupervisorJob() + Dispatchers.IO)

    private val _state = MutableStateFlow(UsbLinkState())
    val state: StateFlow<UsbLinkState> = _state.asStateFlow()

    @Volatile
    private var appContextRef: Context? = null

    @Volatile
    private var receiver: BroadcastReceiver? = null

    @Volatile
    private var networkCallback: ConnectivityManager.NetworkCallback? = null

    @Volatile
    private var pollJob: Job? = null

    @Volatile
    private var lastCableAttached = false

    @Volatile
    private var lastAdbFunction = false

    @Volatile
    private var usbIfaces: List<UsbIface> = emptyList()

    @Volatile
    private var stateListener: ((UsbLinkState) -> Unit)? = null

    private data class UsbIface(
        val name: String,
        val address: Inet4Address,
        val prefixLength: Int,
    )

    fun setStateListener(listener: ((UsbLinkState) -> Unit)?) {
        stateListener = listener
    }

    fun register(context: Context) {
        val appContext = context.applicationContext
        appContextRef = appContext
        synchronized(lock) {
            if (receiver != null) return
            val r = object : BroadcastReceiver() {
                override fun onReceive(ctx: Context?, intent: Intent?) {
                    when (intent?.action) {
                        ACTION_USB_STATE -> {
                            lastCableAttached = intent.getBooleanExtra(EXTRA_CONNECTED, false) ||
                                intent.getBooleanExtra(EXTRA_CONFIGURED, false)
                            lastAdbFunction = intent.getBooleanExtra(EXTRA_ADB, false)
                            refreshAsync()
                        }
                        Intent.ACTION_POWER_CONNECTED, Intent.ACTION_POWER_DISCONNECTED -> {
                            if (intent.action == Intent.ACTION_POWER_DISCONNECTED) {
                                lastCableAttached = false
                                lastAdbFunction = false
                            }
                            refreshAsync()
                        }
                    }
                }
            }
            // API 34+: non-protected receivers must declare exported-ness; USB_STATE is a sticky system broadcast.
            val filter = IntentFilter(ACTION_USB_STATE).apply {
                addAction(Intent.ACTION_POWER_CONNECTED)
                addAction(Intent.ACTION_POWER_DISCONNECTED)
            }
            val sticky = runCatching {
                ContextCompat.registerReceiver(
                    appContext,
                    r,
                    filter,
                    ContextCompat.RECEIVER_EXPORTED,
                )
            }.getOrNull()
            receiver = r
            if (sticky != null) {
                lastCableAttached = sticky.getBooleanExtra(EXTRA_CONNECTED, false) ||
                    sticky.getBooleanExtra(EXTRA_CONFIGURED, false)
                lastAdbFunction = sticky.getBooleanExtra(EXTRA_ADB, false)
            }

            val cm = appContext.getSystemService(Context.CONNECTIVITY_SERVICE) as? ConnectivityManager
            if (cm != null) {
                val cb = object : ConnectivityManager.NetworkCallback() {
                    override fun onAvailable(network: Network) = refreshAsync()
                    override fun onLost(network: Network) = refreshAsync()
                    override fun onLinkPropertiesChanged(network: Network, linkProperties: android.net.LinkProperties) =
                        refreshAsync()
                }
                runCatching {
                    val builder = NetworkRequest.Builder()
                        .removeCapability(NetworkCapabilities.NET_CAPABILITY_INTERNET)
                    if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.S) {
                        builder.addTransportType(NetworkCapabilities.TRANSPORT_USB)
                    } else {
                        builder.addTransportType(NetworkCapabilities.TRANSPORT_ETHERNET)
                    }
                    cm.registerNetworkCallback(builder.build(), cb)
                    networkCallback = cb
                }
            }
        }
        refreshNow()
        ensurePolling()
    }

    fun unregister(context: Context) {
        val appContext = context.applicationContext
        val r: BroadcastReceiver?
        val cb: ConnectivityManager.NetworkCallback?
        synchronized(lock) {
            r = receiver
            receiver = null
            cb = networkCallback
            networkCallback = null
            pollJob?.cancel()
            pollJob = null
            appContextRef = null
            lastCableAttached = false
            lastAdbFunction = false
        }
        if (r != null) runCatching { appContext.unregisterReceiver(r) }
        if (cb != null) {
            runCatching {
                (appContext.getSystemService(Context.CONNECTIVITY_SERVICE) as? ConnectivityManager)
                    ?.unregisterNetworkCallback(cb)
            }
        }
    }

    /** Opens system tethering settings (USB tethering toggle) with safe fallbacks. */
    fun openUsbTetheringSettings(context: Context): Boolean {
        val intents = listOf(
            Intent().setClassName("com.android.settings", "com.android.settings.TetherSettings"),
            Intent("android.settings.TETHER_SETTINGS"),
            Intent(Settings.ACTION_WIRELESS_SETTINGS),
            Intent(Settings.ACTION_SETTINGS),
        )
        for (intent in intents) {
            intent.addFlags(Intent.FLAG_ACTIVITY_NEW_TASK)
            val ok = runCatching {
                context.startActivity(intent)
                true
            }.getOrDefault(false)
            if (ok) return true
        }
        return false
    }

    /** True if [ip] lies inside one of the phone's USB tethering subnets. */
    fun isInUsbSubnet(ip: String): Boolean {
        val clean = ip.substringBefore(':').trim()
        if (clean.isEmpty()) return false
        val target = runCatching { InetAddress.getByName(clean) as? Inet4Address }.getOrNull() ?: return false
        val t = toInt(target)
        return usbIfaces.any { iface ->
            val prefix = iface.prefixLength.coerceIn(1, 32)
            val mask = if (prefix == 32) -1 else (-1 shl (32 - prefix))
            (toInt(iface.address) and mask) == (t and mask) && t != toInt(iface.address)
        }
    }

    fun current(): UsbLinkState = _state.value

    fun refreshAsync() {
        scope.launch {
            refreshNow()
            ensurePolling()
        }
    }

    private fun ensurePolling() {
        synchronized(lock) {
            if (receiver == null) return
            val cur = _state.value
            if (!lastCableAttached && !cur.cableAttached && usbIfaces.isEmpty()) {
                pollJob?.cancel()
                pollJob = null
                return
            }
            if (pollJob?.isActive == true) return
            pollJob = scope.launch {
                // Only poll while a USB cable or tethering interface is active; 0 idle background battery cost.
                while (isActive && (lastCableAttached || _state.value.cableAttached || usbIfaces.isNotEmpty())) {
                    delay(2_000L)
                    refreshNow()
                }
            }
        }
    }

    private fun refreshNow() {
        val ifaces = scanUsbInterfaces()
        usbIfaces = ifaces
        val primary = ifaces.firstOrNull()
        var cable = lastCableAttached || ifaces.isNotEmpty()
        var adb = lastCableAttached && lastAdbFunction
        // Android 14/15 fallback when ACTION_USB_STATE sticky broadcast is not delivered
        if (!cable || !adb) {
            val ctx = appContextRef
            if (ctx != null) {
                val batteryIntent = runCatching {
                    ctx.registerReceiver(null, IntentFilter(Intent.ACTION_BATTERY_CHANGED))
                }.getOrNull()
                val plugged = batteryIntent?.getIntExtra(BatteryManager.EXTRA_PLUGGED, 0) ?: 0
                val usbPlugged = (plugged and BatteryManager.BATTERY_PLUGGED_USB) != 0
                if (usbPlugged) {
                    cable = true
                    if (!adb) {
                        val adbEnabled = runCatching {
                            Settings.Global.getInt(ctx.contentResolver, Settings.Global.ADB_ENABLED, 0) == 1
                        }.getOrDefault(false)
                        adb = adbEnabled
                    }
                }
            }
        }
        val next = UsbLinkState(
            cableAttached = cable,
            tetheringActive = ifaces.isNotEmpty(),
            adbAvailable = adb,
            usbLocalIp = primary?.address?.hostAddress,
            usbInterfaceName = primary?.name,
        )
        if (next != _state.value) {
            _state.value = next
            stateListener?.invoke(next)
        }
    }

    private fun scanUsbInterfaces(): List<UsbIface> {
        val result = ArrayList<UsbIface>(2)
        try {
            val all = NetworkInterface.getNetworkInterfaces() ?: return result
            while (all.hasMoreElements()) {
                val iface = all.nextElement()
                if (!iface.isUp || iface.isLoopback) continue
                val name = iface.name.lowercase()
                val isUsb = name.startsWith("rndis") || name.startsWith("ncm") || name.startsWith("usb")
                if (!isUsb) continue
                for (ifAddr in iface.interfaceAddresses) {
                    val addr = ifAddr.address as? Inet4Address ?: continue
                    if (addr.isLoopbackAddress || addr.isLinkLocalAddress) continue
                    result.add(UsbIface(iface.name, addr, ifAddr.networkPrefixLength.toInt()))
                }
            }
        } catch (_: Exception) {
        }
        return result
    }

    private fun toInt(addr: Inet4Address): Int {
        val b = addr.address
        return ((b[0].toInt() and 0xFF) shl 24) or
            ((b[1].toInt() and 0xFF) shl 16) or
            ((b[2].toInt() and 0xFF) shl 8) or
            (b[3].toInt() and 0xFF)
    }
}
