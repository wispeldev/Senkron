package com.senkron.app.sync

import com.senkron.app.model.NoteCard
import com.senkron.app.model.NoteColor
import com.senkron.app.protocol.KnownVersion
import com.senkron.app.protocol.ProtocolCodec
import org.json.JSONArray
import org.json.JSONObject
import java.io.File
import java.io.FileOutputStream
import java.nio.file.Files
import java.nio.file.StandardCopyOption
import java.util.UUID

class NoteStore(
    val deviceId: String,
    private val storageFile: File? = null,
) {
    private val lock = Any()
    private val notes = LinkedHashMap<String, NoteCard>()
    private var clock: Long = 0L

    init {
        loadFromDisk()
    }

    fun getNote(id: String): NoteCard? = synchronized(lock) { notes[id] }

    fun activeNotes(): List<NoteCard> = synchronized(lock) {
        notes.values
            .filter { !it.deleted }
            .sortedWith(
                compareByDescending<NoteCard> { it.pinned }
                    .thenByDescending { it.updatedAt }
                    .thenBy { it.id },
            )
    }

    fun activeNoteCount(): Int = synchronized(lock) {
        notes.values.count { !it.deleted }
    }

    fun knownVersions(): Map<String, KnownVersion> = synchronized(lock) {
        notes.mapValues { (_, note) ->
            KnownVersion(lamport = note.lamport, updatedAt = note.updatedAt)
        }
    }

    fun computeSyncDiff(known: Map<String, KnownVersion>): List<NoteCard> = synchronized(lock) {
        val diff = ArrayList<NoteCard>()
        for (local in notes.values) {
            val remote = known[local.id]
            if (remote == null) {
                diff.add(local)
            } else if (
                local.lamport > remote.lamport ||
                (local.lamport == remote.lamport && local.updatedAt > remote.updatedAt)
            ) {
                diff.add(local)
            }
        }
        diff
    }

    fun upsertLocal(
        id: String? = null,
        title: String,
        body: String,
        color: NoteColor,
        pinned: Boolean,
        nowMs: Long = System.currentTimeMillis(),
    ): NoteCard {
        val saved = synchronized(lock) {
            val noteId = id ?: UUID.randomUUID().toString()
            val maxStored = notes.values.maxOfOrNull { it.lamport } ?: 0L
            clock = maxOf(clock, maxStored) + 1L
            val card = NoteCard(
                id = noteId,
                title = title,
                body = body,
                color = color,
                pinned = pinned,
                updatedAt = nowMs,
                lamport = clock,
                updatedBy = deviceId,
                deleted = false,
            )
            notes[noteId] = card
            saveAtomicLocked()
            card
        }
        return saved
    }

    fun deleteLocal(
        id: String,
        nowMs: Long = System.currentTimeMillis(),
    ): NoteCard {
        return synchronized(lock) {
            val maxStored = notes.values.maxOfOrNull { it.lamport } ?: 0L
            clock = maxOf(clock, maxStored) + 1L
            val existing = notes[id]
            val tombstone = NoteCard(
                id = id,
                title = existing?.title ?: "",
                body = existing?.body ?: "",
                color = existing?.color ?: NoteColor.DEFAULT,
                pinned = false,
                updatedAt = nowMs,
                lamport = clock,
                updatedBy = deviceId,
                deleted = true,
            )
            notes[id] = tombstone
            saveAtomicLocked()
            tombstone
        }
    }

    fun applyRemoteNote(incoming: NoteCard): Boolean {
        return synchronized(lock) {
            clock = maxOf(clock, incoming.lamport)
            val existing = notes[incoming.id]
            if (existing == null || incomingWinsLww(incoming, existing)) {
                notes[incoming.id] = incoming
                saveAtomicLocked()
                true
            } else {
                false
            }
        }
    }

    fun applyRemoteBatch(incomingNotes: List<NoteCard>): List<NoteCard> {
        if (incomingNotes.isEmpty()) return emptyList()
        return synchronized(lock) {
            val applied = ArrayList<NoteCard>()
            for (incoming in incomingNotes) {
                clock = maxOf(clock, incoming.lamport)
                val existing = notes[incoming.id]
                if (existing == null || incomingWinsLww(incoming, existing)) {
                    notes[incoming.id] = incoming
                    applied.add(incoming)
                }
            }
            if (applied.isNotEmpty()) {
                saveAtomicLocked()
            }
            applied
        }
    }

    fun applyRemoteDelete(
        id: String,
        lamport: Long,
        updatedAt: Long,
        updatedBy: String,
    ): Boolean {
        return synchronized(lock) {
            clock = maxOf(clock, lamport)
            val existing = notes[id]
            val candidate = NoteCard(
                id = id,
                title = existing?.title ?: "",
                body = existing?.body ?: "",
                color = existing?.color ?: NoteColor.DEFAULT,
                pinned = false,
                updatedAt = updatedAt,
                lamport = lamport,
                updatedBy = updatedBy,
                deleted = true,
            )
            if (existing == null || incomingWinsLww(candidate, existing)) {
                notes[id] = candidate
                saveAtomicLocked()
                true
            } else {
                false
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
            val arr = root.optJSONArray("notes") ?: JSONArray()
            synchronized(lock) {
                notes.clear()
                var maxLamport = root.optLong("clock", 0L)
                for (i in 0 until arr.length()) {
                    val obj = arr.optJSONObject(i) ?: continue
                    val note = ProtocolCodec.noteFromJson(obj) ?: continue
                    notes[note.id] = note
                    if (note.lamport > maxLamport) {
                        maxLamport = note.lamport
                    }
                }
                clock = maxLamport
            }
        } catch (_: Exception) {
            // Keep empty/previous state if file is unreadable
        }
    }

    private fun saveAtomicLocked() {
        val file = storageFile ?: return
        val parent = file.parentFile ?: return
        if (!parent.exists()) {
            parent.mkdirs()
        }
        val arr = JSONArray()
        for (note in notes.values) {
            arr.put(ProtocolCodec.noteToJson(note))
        }
        val root = JSONObject().apply {
            put("clock", clock)
            put("notes", arr)
        }
        val tmp = File(parent, "${file.name}.tmp")
        FileOutputStream(tmp).use { fos ->
            fos.write(root.toString().toByteArray(Charsets.UTF_8))
            fos.flush()
            try {
                fos.fd.sync()
            } catch (_: Exception) {
                // Ignore sync failure on virtual/test filesystems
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

    companion object {
        fun incomingWinsLww(incoming: NoteCard, local: NoteCard): Boolean {
            if (incoming.lamport != local.lamport) {
                return incoming.lamport > local.lamport
            }
            if (incoming.updatedAt != local.updatedAt) {
                return incoming.updatedAt > local.updatedAt
            }
            return compareUtf8Strings(incoming.updatedBy, local.updatedBy) > 0
        }

        internal fun compareUtf8Strings(a: String, b: String): Int {
            val bytesA = a.toByteArray(Charsets.UTF_8)
            val bytesB = b.toByteArray(Charsets.UTF_8)
            val minLen = minOf(bytesA.size, bytesB.size)
            for (i in 0 until minLen) {
                val ua = bytesA[i].toInt() and 0xFF
                val ub = bytesB[i].toInt() and 0xFF
                if (ua != ub) {
                    return ua.compareTo(ub)
                }
            }
            return bytesA.size.compareTo(bytesB.size)
        }
    }
}
