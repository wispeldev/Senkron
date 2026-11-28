package com.senkron.app.sync

/**
 * Active session path. Higher [priority] wins (make-before-break upgrades):
 * USB(4) > LAN(3) > P2P(2) > BLUETOOTH(1) > SEARCHING(0).
 */
enum class ConnectionPath(val priority: Int, val wireName: String) {
    SEARCHING(0, ""),
    BLUETOOTH(1, "bt"),
    P2P(2, "p2p"),
    LAN(3, "lan"),
    USB(4, "usb"),
}

interface SyncSessionTransport {
    val connectionPath: ConnectionPath
    var trusted: Boolean
    val isOpen: Boolean
        get() = true
    val maxFileQueueBytes: Long
    val maxH264QueueBytes: Long
    val maxJpegQueueBytes: Long

    /** Preferred outbound file chunk size for this link (USB/LAN 256 KiB, P2P 64 KiB, BT 32 KiB). */
    val maxFileChunkBytes: Int
        get() = when (connectionPath) {
            ConnectionPath.USB, ConnectionPath.LAN, ConnectionPath.SEARCHING -> 262_144
            ConnectionPath.P2P -> 65_536
            ConnectionPath.BLUETOOTH -> 32_768
        }

    /** Live SKAU audio is not offered over Bluetooth. */
    val supportsAudio: Boolean
        get() = connectionPath != ConnectionPath.BLUETOOTH

    /** Second display (60 FPS H.264) is not offered over Bluetooth. */
    val supportsSecondDisplay: Boolean
        get() = connectionPath != ConnectionPath.BLUETOOTH

    /** Links that MUST use SKEN for every post-trust frame (USB, WAN P2P, Bluetooth). */
    val e2eeMandatory: Boolean
        get() = connectionPath == ConnectionPath.USB ||
            connectionPath == ConnectionPath.P2P ||
            connectionPath == ConnectionPath.BLUETOOTH

    val isP2p: Boolean
        get() = connectionPath == ConnectionPath.P2P

    val isBluetooth: Boolean
        get() = connectionPath == ConnectionPath.BLUETOOTH

    fun sendTextControl(json: String): Boolean
    fun sendEncryptedJson(json: String): Boolean
    fun sendOrderedFileControl(json: String): Boolean = sendEncryptedJson(json)
    fun sendEncryptedBinary(innerType: Int, data: ByteArray): Boolean
    fun outboundQueueBytes(): Long
    fun close()
}
