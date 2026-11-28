package com.senkron.app.sync

import android.content.Context
import android.net.ConnectivityManager
import android.net.Network
import android.net.NetworkCapabilities
import android.net.wifi.ScanResult
import android.net.wifi.WifiInfo
import android.net.wifi.WifiManager
import android.os.Build

data class WifiLinkInfo(
    val band: String = "unknown",
    val linkSpeedMbps: Int? = null,
    val standard: String = "unknown",
) {
    fun formatBadge(rttMs: Long?): String {
        val parts = ArrayList<String>(3)
        val bandText = when (band) {
            "6ghz" -> "6 GHz"
            "5ghz" -> "5 GHz"
            "2.4ghz" -> "2.4 GHz"
            else -> if (standard == "ethernet") "Ethernet" else "Wi-Fi"
        }
        parts.add(bandText)
        if (linkSpeedMbps != null && linkSpeedMbps > 0) {
            parts.add("$linkSpeedMbps Mbps")
        }
        if (rttMs != null) {
            parts.add("$rttMs ms")
        }
        return parts.joinToString(" · ")
    }
}

object WifiLinkMonitor {

    private val lock = Any()

    @Volatile
    private var cachedInfo: WifiLinkInfo? = null

    @Volatile
    private var registeredCallback: ConnectivityManager.NetworkCallback? = null

    @Volatile
    private var localLanLossListener: (() -> Unit)? = null

    fun setLocalLanLossListener(listener: (() -> Unit)?) {
        localLanLossListener = listener
    }

    fun register(context: Context) {
        val appContext = context.applicationContext
        synchronized(lock) {
            if (registeredCallback != null) return
            cachedInfo = queryLinkInfoDirect(appContext)
            val cm = appContext.getSystemService(Context.CONNECTIVITY_SERVICE) as? ConnectivityManager ?: return
            val callback = if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.S) {
                object : ConnectivityManager.NetworkCallback(FLAG_INCLUDE_LOCATION_INFO) {
                    override fun onCapabilitiesChanged(network: Network, networkCapabilities: NetworkCapabilities) {
                        cachedInfo = parseCapabilities(appContext, networkCapabilities)
                        if (!hasLocalLanTransport(networkCapabilities)) {
                            localLanLossListener?.invoke()
                        }
                    }

                    override fun onLost(network: Network) {
                        cachedInfo = queryLinkInfoDirect(appContext)
                        val activeCaps = cm.activeNetwork?.let { cm.getNetworkCapabilities(it) }
                        if (!hasLocalLanTransport(activeCaps)) {
                            localLanLossListener?.invoke()
                        }
                    }
                }
            } else {
                object : ConnectivityManager.NetworkCallback() {
                    override fun onCapabilitiesChanged(network: Network, networkCapabilities: NetworkCapabilities) {
                        cachedInfo = parseCapabilities(appContext, networkCapabilities)
                        if (!hasLocalLanTransport(networkCapabilities)) {
                            localLanLossListener?.invoke()
                        }
                    }

                    override fun onLost(network: Network) {
                        cachedInfo = queryLinkInfoDirect(appContext)
                        val activeCaps = cm.activeNetwork?.let { cm.getNetworkCapabilities(it) }
                        if (!hasLocalLanTransport(activeCaps)) {
                            localLanLossListener?.invoke()
                        }
                    }
                }
            }
            try {
                cm.registerDefaultNetworkCallback(callback)
                registeredCallback = callback
            } catch (_: Throwable) {
            }
        }
    }

    private fun hasLocalLanTransport(caps: NetworkCapabilities?): Boolean {
        if (caps == null) return false
        return caps.hasTransport(NetworkCapabilities.TRANSPORT_WIFI) ||
            caps.hasTransport(NetworkCapabilities.TRANSPORT_ETHERNET)
    }

    /** True if the device currently has an active Wi-Fi or Ethernet transport (independent of USB tethering). */
    fun hasWifiOrEthernet(context: Context): Boolean {
        return try {
            val cm = context.applicationContext.getSystemService(Context.CONNECTIVITY_SERVICE) as? ConnectivityManager
                ?: return false
            val activeCaps = cm.activeNetwork?.let { cm.getNetworkCapabilities(it) }
            hasLocalLanTransport(activeCaps)
        } catch (_: Throwable) {
            false
        }
    }

    fun unregister(context: Context) {
        val appContext = context.applicationContext
        val callback: ConnectivityManager.NetworkCallback?
        synchronized(lock) {
            callback = registeredCallback
            registeredCallback = null
            cachedInfo = null
        }
        if (callback != null) {
            try {
                val cm = appContext.getSystemService(Context.CONNECTIVITY_SERVICE) as? ConnectivityManager
                cm?.unregisterNetworkCallback(callback)
            } catch (_: Throwable) {
            }
        }
    }

    fun readCurrentLinkInfo(context: Context): WifiLinkInfo {
        cachedInfo?.let { return it }
        return queryLinkInfoDirect(context.applicationContext).also { cachedInfo = it }
    }

    private fun queryLinkInfoDirect(appContext: Context): WifiLinkInfo {
        return try {
            val cm = appContext.getSystemService(Context.CONNECTIVITY_SERVICE) as? ConnectivityManager
            val caps = cm?.activeNetwork?.let { cm.getNetworkCapabilities(it) }
            parseCapabilities(appContext, caps)
        } catch (_: Throwable) {
            WifiLinkInfo()
        }
    }

    private fun parseCapabilities(appContext: Context, caps: NetworkCapabilities?): WifiLinkInfo {
        return try {
            if (caps != null && !caps.hasTransport(NetworkCapabilities.TRANSPORT_WIFI) &&
                caps.hasTransport(NetworkCapabilities.TRANSPORT_ETHERNET)
            ) {
                return WifiLinkInfo(band = "unknown", linkSpeedMbps = null, standard = "ethernet")
            }

            var wifiInfo: WifiInfo? = null
            if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.Q && caps != null) {
                wifiInfo = caps.transportInfo as? WifiInfo
            }
            if (wifiInfo == null) {
                val wm = appContext.getSystemService(Context.WIFI_SERVICE) as? WifiManager
                @Suppress("DEPRECATION")
                wifiInfo = wm?.connectionInfo
            }
            if (wifiInfo == null) {
                return WifiLinkInfo()
            }

            val band = frequencyToBand(wifiInfo.frequency)
            val linkSpeed = readLinkSpeedMbps(wifiInfo)
            val standard = readWifiStandard(wifiInfo, band)
            WifiLinkInfo(
                band = band,
                linkSpeedMbps = linkSpeed,
                standard = standard,
            )
        } catch (_: Throwable) {
            WifiLinkInfo()
        }
    }

    private fun frequencyToBand(freqMhz: Int): String {
        return when {
            freqMhz in 2400..2500 -> "2.4ghz"
            freqMhz in 4900..5899 -> "5ghz"
            freqMhz in 5925..7125 -> "6ghz"
            else -> "unknown"
        }
    }

    private fun readLinkSpeedMbps(info: WifiInfo): Int? {
        val tx = if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.Q) {
            info.txLinkSpeedMbps
        } else {
            -1
        }
        val primary = if (tx > 0) tx else info.linkSpeed
        if (primary > 0) return primary
        if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.Q) {
            val rx = info.rxLinkSpeedMbps
            if (rx > 0) return rx
        }
        return null
    }

    private fun readWifiStandard(info: WifiInfo, band: String): String {
        if (Build.VERSION.SDK_INT < Build.VERSION_CODES.R) return "unknown"
        return when (info.wifiStandard) {
            ScanResult.WIFI_STANDARD_LEGACY,
            ScanResult.WIFI_STANDARD_11N,
            -> "wifi4"
            ScanResult.WIFI_STANDARD_11AC -> "wifi5"
            ScanResult.WIFI_STANDARD_11AX -> if (band == "6ghz") "wifi6e" else "wifi6"
            ScanResult.WIFI_STANDARD_11BE -> "wifi7"
            else -> "unknown"
        }
    }
}
