package com.senkron.app.sync

import org.json.JSONArray
import org.json.JSONObject
import java.io.File
import java.io.FileOutputStream
import java.nio.file.Files
import java.nio.file.StandardCopyOption
import java.util.Base64

data class ClipboardItem(
    val id: String,
    val content: String,
    val kind: String,
    val createdAt: Long,
    val sourceDeviceId: String,
    val sourceDeviceName: String,
    val pinned: Boolean = false,
    val mimeType: String? = null,
    val imageWidth: Int? = null,
    val imageHeight: Int? = null,
    val imageBase64: String? = null,
)

class ClipboardStore(
    private val storageFile: File? = null,
    private val imagesDir: File? = storageFile?.parentFile?.let { File(it, "clipboard_images") },
    private val maxItems: Int = MAX_HISTORY_ITEMS,
) {
    private val lock = Any()
    private val items = LinkedHashMap<String, ClipboardItem>()

    init {
        imagesDir?.mkdirs()
        loadFromDisk()
    }

    fun listItems(): List<ClipboardItem> = synchronized(lock) {
        items.values.sortedWith(
            compareByDescending<ClipboardItem> { it.pinned }
                .thenByDescending { it.createdAt }
                .thenBy { it.id },
        )
    }

    fun knownIds(): List<String> = synchronized(lock) {
        items.keys.toList()
    }

    private fun isSafeItemId(id: String): Boolean =
        id.isNotBlank() && id.length <= 128 && id.all { it.isLetterOrDigit() || it == '-' || it == '_' }

    private fun safeImageFile(dir: File, id: String, ext: String): File? {
        if (!isSafeItemId(id)) return null
        val candidate = File(dir, "$id.$ext")
        val canonicalDir = runCatching { dir.canonicalPath }.getOrNull() ?: return null
        val canonicalFile = runCatching { candidate.canonicalPath }.getOrNull() ?: return null
        return if (canonicalFile.startsWith(canonicalDir + File.separator)) candidate else null
    }

    fun getImageFile(id: String, mimeType: String? = null): File? {
        val dir = imagesDir ?: return null
        val png = safeImageFile(dir, id, "png") ?: return null
        if (png.exists()) return png
        val jpg = safeImageFile(dir, id, "jpg") ?: return null
        if (jpg.exists()) return jpg
        val ext = if (mimeType == MIME_JPEG) "jpg" else "png"
        return safeImageFile(dir, id, ext)
    }

    fun getMissingForPeer(peerKnownIds: Set<String>): List<ClipboardItem> = synchronized(lock) {
        listItems()
            .filter { it.id !in peerKnownIds }
            .map { hydrateImageBase64Locked(it) }
    }

    fun addOrUpdate(item: ClipboardItem): Boolean {
        if (!isSafeItemId(item.id)) return false
        if (item.kind != KIND_IMAGE && item.content.isEmpty()) return false
        return synchronized(lock) {
            val normalized = persistImageIfNeededLocked(item)
            val existing = items[normalized.id]
            if (existing == normalized) return@synchronized false
            items[normalized.id] = normalized
            trimLocked()
            saveAtomicLocked()
            true
        }
    }

    fun addBatch(batch: List<ClipboardItem>): Boolean {
        if (batch.isEmpty()) return false
        return synchronized(lock) {
            var changed = false
            for (item in batch) {
                if (!isSafeItemId(item.id)) continue
                if (item.kind != KIND_IMAGE && item.content.isEmpty()) continue
                val normalized = persistImageIfNeededLocked(item)
                val existing = items[normalized.id]
                if (existing != normalized) {
                    items[normalized.id] = normalized
                    changed = true
                }
            }
            if (changed) {
                trimLocked()
                saveAtomicLocked()
            }
            changed
        }
    }

    fun togglePin(id: String): ClipboardItem? {
        return synchronized(lock) {
            val existing = items[id] ?: return@synchronized null
            val updated = existing.copy(pinned = !existing.pinned)
            items[id] = updated
            saveAtomicLocked()
            hydrateImageBase64Locked(updated)
        }
    }

    fun delete(id: String): Boolean {
        return synchronized(lock) {
            val removed = items.remove(id) != null
            if (removed) {
                deleteImageFileLocked(id)
                saveAtomicLocked()
            }
            removed
        }
    }

    private fun persistImageIfNeededLocked(item: ClipboardItem): ClipboardItem {
        if (item.kind != KIND_IMAGE) return item
        val dir = imagesDir
        val b64 = item.imageBase64
        if (dir != null && !b64.isNullOrBlank()) {
            try {
                val bytes = Base64.getDecoder().decode(b64)
                if (bytes.size <= MAX_IMAGE_BYTES) {
                    if (!dir.exists()) dir.mkdirs()
                    val ext = if (item.mimeType == MIME_JPEG) "jpg" else "png"
                    val target = safeImageFile(dir, item.id, ext)
                    val tmp = safeImageFile(dir, item.id, "$ext.tmp")
                    if (target != null && tmp != null) {
                        FileOutputStream(tmp).use { fos ->
                            fos.write(bytes)
                            fos.flush()
                        }
                        try {
                            Files.move(
                                tmp.toPath(),
                                target.toPath(),
                                StandardCopyOption.REPLACE_EXISTING,
                                StandardCopyOption.ATOMIC_MOVE,
                            )
                        } catch (_: Exception) {
                            if (target.exists()) target.delete()
                            tmp.renameTo(target)
                        }
                    }
                }
            } catch (_: Exception) {
            }
            // Strip imageBase64 from in-memory/metadata store so clipboard.json remains lean
            return item.copy(imageBase64 = null)
        }
        return item.copy(imageBase64 = null)
    }

    private fun hydrateImageBase64Locked(item: ClipboardItem): ClipboardItem {
        if (item.kind != KIND_IMAGE || !item.imageBase64.isNullOrBlank()) return item
        val file = getImageFile(item.id, item.mimeType) ?: return item
        if (!file.exists()) return item
        return try {
            val bytes = file.readBytes()
            if (bytes.size > MAX_IMAGE_BYTES) return item
            val b64 = Base64.getEncoder().encodeToString(bytes)
            item.copy(imageBase64 = b64)
        } catch (_: Exception) {
            item
        }
    }

    private fun deleteImageFileLocked(id: String) {
        val dir = imagesDir ?: return
        safeImageFile(dir, id, "png")?.delete()
        safeImageFile(dir, id, "jpg")?.delete()
    }

    private fun trimLocked() {
        if (items.size <= maxItems) return
        val unpinnedOldestFirst = items.values
            .filter { !it.pinned }
            .sortedBy { it.createdAt }
        var toRemove = items.size - maxItems
        for (candidate in unpinnedOldestFirst) {
            if (toRemove <= 0) break
            items.remove(candidate.id)
            deleteImageFileLocked(candidate.id)
            toRemove--
        }
        if (items.size > maxItems) {
            val oldest = items.values.sortedBy { it.createdAt }
            for (candidate in oldest) {
                if (items.size <= maxItems) break
                items.remove(candidate.id)
                deleteImageFileLocked(candidate.id)
            }
        }
    }

    private fun loadFromDisk() {
        val file = storageFile ?: return
        if (!file.exists()) return
        try {
            val raw = file.readText(Charsets.UTF_8)
            if (raw.isBlank()) return
            val root = JSONObject(raw)
            val arr = root.optJSONArray("items") ?: JSONArray()
            synchronized(lock) {
                items.clear()
                for (i in 0 until arr.length()) {
                    val obj = arr.optJSONObject(i) ?: continue
                    val id = obj.optString("id", "")
                    val kind = obj.optString("kind", KIND_TEXT)
                    val content = obj.optString("content", "")
                    if (id.isBlank() || (kind != KIND_IMAGE && content.isEmpty())) continue
                    items[id] = ClipboardItem(
                        id = id,
                        content = content,
                        kind = kind,
                        createdAt = obj.optLong("created_at", 0L),
                        sourceDeviceId = obj.optString("source_device_id", ""),
                        sourceDeviceName = obj.optString("source_device_name", "Cihaz"),
                        pinned = obj.optBoolean("pinned", false),
                        mimeType = if (obj.isNull("mime_type")) null else obj.optString("mime_type", "").takeIf { it.isNotBlank() },
                        imageWidth = if (obj.has("image_width") && !obj.isNull("image_width")) obj.optInt("image_width") else null,
                        imageHeight = if (obj.has("image_height") && !obj.isNull("image_height")) obj.optInt("image_height") else null,
                        imageBase64 = null,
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
        for (item in listItems()) {
            arr.put(
                JSONObject().apply {
                    put("id", item.id)
                    put("content", item.content)
                    put("kind", item.kind)
                    put("created_at", item.createdAt)
                    put("source_device_id", item.sourceDeviceId)
                    put("source_device_name", item.sourceDeviceName)
                    put("pinned", item.pinned)
                    put("mime_type", item.mimeType ?: JSONObject.NULL)
                    put("image_width", item.imageWidth ?: JSONObject.NULL)
                    put("image_height", item.imageHeight ?: JSONObject.NULL)
                    put("image_base64", JSONObject.NULL)
                },
            )
        }
        val root = JSONObject().apply {
            put("items", arr)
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
            if (file.exists()) file.delete()
            if (!tmp.renameTo(file)) {
                tmp.copyTo(file, overwrite = true)
                tmp.delete()
            }
        }
    }

    companion object {
        const val MAX_HISTORY_ITEMS = 30
        const val MAX_IMAGE_BYTES = 4_194_304 // 4 MiB
        const val KIND_TEXT = "text"
        const val KIND_URL = "url"
        const val KIND_IMAGE = "image"
        const val MIME_PNG = "image/png"
        const val MIME_JPEG = "image/jpeg"

        fun detectKind(content: String): String {
            val trimmed = content.trim()
            return if ((trimmed.startsWith("http://", ignoreCase = true) ||
                    trimmed.startsWith("https://", ignoreCase = true)) &&
                trimmed.none { it.isWhitespace() }
            ) {
                KIND_URL
            } else {
                KIND_TEXT
            }
        }
    }
}
