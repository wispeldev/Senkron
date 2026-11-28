package com.senkron.app.sync

import org.json.JSONArray
import org.json.JSONObject
import java.io.File
import java.io.FileOutputStream
import java.nio.file.Files
import java.nio.file.StandardCopyOption

data class PairedDevice(
    val deviceId: String,
    val deviceName: String,
    val pairToken: String,
    val lastIp: String,
    val pairedAt: Long,
    val lastBtAddress: String = "",
)

class PairedDeviceStore(
    private val storageFile: File? = null,
) {
    private val lock = Any()
    private val devices = LinkedHashMap<String, PairedDevice>()

    init {
        loadFromDisk()
    }

    fun listAll(): List<PairedDevice> = synchronized(lock) {
        devices.values.sortedByDescending { it.pairedAt }
    }

    fun getByDeviceId(deviceId: String): PairedDevice? = synchronized(lock) {
        devices[deviceId]
    }

    fun getByIp(ip: String): PairedDevice? = synchronized(lock) {
        val cleanIp = ip.substringBefore(':').trim()
        devices.values
            .filter { it.lastIp == cleanIp }
            .maxByOrNull { it.pairedAt }
    }

    fun findTokenForTarget(deviceId: String?, ip: String): String? = synchronized(lock) {
        if (!deviceId.isNullOrBlank()) {
            devices[deviceId]?.pairToken?.takeIf { it.isNotBlank() }
        } else {
            val cleanIp = ip.substringBefore(':').trim()
            devices.values
                .filter { it.lastIp == cleanIp }
                .maxByOrNull { it.pairedAt }
                ?.pairToken
                ?.takeIf { it.isNotBlank() }
        }
    }

    fun savePaired(device: PairedDevice) {
        synchronized(lock) {
            val prev = devices[device.deviceId]
            val mergedIp = if (device.lastIp.isBlank() && !prev?.lastIp.isNullOrBlank()) {
                prev!!.lastIp
            } else {
                device.lastIp
            }
            val mergedBt = if (device.lastBtAddress.isBlank() && !prev?.lastBtAddress.isNullOrBlank()) {
                prev!!.lastBtAddress
            } else {
                device.lastBtAddress
            }
            devices[device.deviceId] = device.copy(lastIp = mergedIp, lastBtAddress = mergedBt)
            saveAtomicLocked()
        }
    }

    fun getByBtAddress(address: String): PairedDevice? = synchronized(lock) {
        val clean = address.trim().uppercase()
        if (clean.isEmpty()) return@synchronized null
        devices.values
            .filter { it.lastBtAddress.equals(clean, ignoreCase = true) }
            .maxByOrNull { it.pairedAt }
    }

    fun updateLastBtAddress(deviceId: String, address: String) {
        val clean = address.trim().uppercase()
        if (clean.isEmpty()) return
        synchronized(lock) {
            val existing = devices[deviceId] ?: return
            if (!existing.lastBtAddress.equals(clean, ignoreCase = true)) {
                devices[deviceId] = existing.copy(lastBtAddress = clean)
                saveAtomicLocked()
            }
        }
    }

    fun updateLastIp(deviceId: String, ip: String) {
        val cleanIp = ip.substringBefore(':').trim()
        if (cleanIp.isEmpty()) return
        synchronized(lock) {
            val existing = devices[deviceId] ?: return
            if (existing.lastIp != cleanIp) {
                devices[deviceId] = existing.copy(lastIp = cleanIp)
                saveAtomicLocked()
            }
        }
    }

    fun removePaired(deviceId: String): Boolean {
        return synchronized(lock) {
            val removed = devices.remove(deviceId) != null
            if (removed) {
                saveAtomicLocked()
            }
            removed
        }
    }

    private fun loadFromDisk() {
        val file = storageFile ?: return
        if (!file.exists()) return
        try {
            val raw = file.readText(Charsets.UTF_8)
            if (raw.isBlank()) return
            val root = JSONObject(raw)
            val arr = root.optJSONArray("devices") ?: JSONArray()
            synchronized(lock) {
                devices.clear()
                for (i in 0 until arr.length()) {
                    val obj = arr.optJSONObject(i) ?: continue
                    val id = obj.optString("device_id", "")
                    val token = obj.optString("pair_token", "")
                    if (id.isBlank() || token.isBlank()) continue
                    devices[id] = PairedDevice(
                        deviceId = id,
                        deviceName = obj.optString("device_name", "Masaüstü"),
                        pairToken = token,
                        lastIp = obj.optString("last_ip", ""),
                        pairedAt = obj.optLong("paired_at", 0L),
                        lastBtAddress = obj.optString("last_bt_address", ""),
                    )
                }
            }
        } catch (_: Exception) {
        }
    }

    private fun saveAtomicLocked() {
        val file = storageFile ?: return
        val parent = file.parentFile ?: return
        if (!parent.exists()) {
            parent.mkdirs()
        }
        val arr = JSONArray()
        for (device in devices.values) {
            arr.put(
                JSONObject().apply {
                    put("device_id", device.deviceId)
                    put("device_name", device.deviceName)
                    put("pair_token", device.pairToken)
                    put("last_ip", device.lastIp)
                    put("paired_at", device.pairedAt)
                    if (device.lastBtAddress.isNotBlank()) put("last_bt_address", device.lastBtAddress)
                },
            )
        }
        val root = JSONObject().apply {
            put("devices", arr)
        }
        val tmp = File(parent, "${file.name}.tmp")
        FileOutputStream(tmp).use { fos ->
            fos.write(root.toString().toByteArray(Charsets.UTF_8))
            fos.flush()
            try {
                fos.fd.sync()
            } catch (_: Exception) {
            }
        }
        try {
            Files.move(
                tmp.toPath(),
                file.toPath(),
                StandardCopyOption.REPLACE_EXISTING,
                StandardCopyOption.ATOMIC_MOVE,
            )
        } catch (_: Exception) {
            if (file.exists()) {
                file.delete()
            }
            if (!tmp.renameTo(file)) {
                tmp.copyTo(file, overwrite = true)
                tmp.delete()
            }
        }
    }
}
