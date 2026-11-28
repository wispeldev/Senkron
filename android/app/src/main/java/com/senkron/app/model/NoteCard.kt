package com.senkron.app.model

enum class NoteColor(val key: String, val labelTr: String) {
    DEFAULT("default", "Varsayılan"),
    SAND("sand", "Kum"),
    SAGE("sage", "Adaçayı"),
    SLATE("slate", "Kayrak"),
    AMBER("amber", "Kehribar"),
    ROSE("rose", "Gül");

    companion object {
        fun fromKey(key: String?): NoteColor {
            if (key == null) return DEFAULT
            return entries.firstOrNull { it.key == key } ?: DEFAULT
        }
    }
}

data class NoteCard(
    val id: String,
    val title: String,
    val body: String,
    val color: NoteColor = NoteColor.DEFAULT,
    val pinned: Boolean = false,
    val updatedAt: Long,
    val lamport: Long,
    val updatedBy: String,
    val deleted: Boolean = false,
)

data class DiscoveredPeer(
    val deviceId: String,
    val deviceName: String,
    val platform: String,
    val ip: String,
    val wsPort: Int,
    val noteCount: Int,
    val lastSeenMs: Long,
)

enum class ConnectionStatus {
    SEARCHING,
    CONNECTING,
    CONNECTED,
    ERROR,
}
