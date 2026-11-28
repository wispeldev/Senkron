package com.senkron.app.sync

import java.nio.ByteBuffer
import java.nio.ByteOrder
import java.security.MessageDigest
import java.security.SecureRandom
import java.util.Base64
import javax.crypto.Cipher
import javax.crypto.spec.GCMParameterSpec
import javax.crypto.spec.SecretKeySpec

/**
 * PROTOCOL.md §11 (SKEN AES-256-GCM E2EE) & §12.2 (Nostr signaling ticket/room encryption).
 */
object E2eeCrypto {
    const val ALGO_ID = "aes-256-gcm-v1"
    const val HEADER_SIZE = 17
    const val GCM_TAG_BYTES = 16
    const val MIN_FRAME_SIZE = HEADER_SIZE + GCM_TAG_BYTES

    const val INNER_JSON = 1
    const val INNER_FILE_CHUNK = 2
    const val INNER_SKSC = 3
    const val INNER_SKAU = 4

    private val MAGIC = byteArrayOf(0x53, 0x4B, 0x45, 0x4E) // "SKEN"
    private val secureRandom = SecureRandom()

    fun isSkenFrame(bytes: ByteArray): Boolean {
        return bytes.size >= MIN_FRAME_SIZE &&
            bytes[0] == MAGIC[0] &&
            bytes[1] == MAGIC[1] &&
            bytes[2] == MAGIC[2] &&
            bytes[3] == MAGIC[3]
    }

    fun generateNonceHex(): String {
        val raw = ByteArray(16)
        secureRandom.nextBytes(raw)
        return toHexLower(raw)
    }

    fun generateRandomBytes(len: Int): ByteArray {
        val raw = ByteArray(len)
        secureRandom.nextBytes(raw)
        return raw
    }

    fun isValidNonceHex(value: String?): Boolean {
        if (value == null || value.length != 32) return false
        for (ch in value) {
            val ok = (ch in '0'..'9') || (ch in 'a'..'f') || (ch in 'A'..'F')
            if (!ok) return false
        }
        return true
    }

    fun hexToBytes(hex: String): ByteArray {
        val clean = hex.trim()
        val len = clean.length / 2
        val out = ByteArray(len)
        for (i in 0 until len) {
            val hi = Character.digit(clean[i * 2], 16)
            val lo = Character.digit(clean[i * 2 + 1], 16)
            if (hi < 0 || lo < 0) return ByteArray(0)
            out[i] = ((hi shl 4) or lo).toByte()
        }
        return out
    }

    fun toHexLower(bytes: ByteArray): String {
        val chars = CharArray(bytes.size * 2)
        val hexChars = "0123456789abcdef"
        for (i in bytes.indices) {
            val v = bytes[i].toInt() and 0xFF
            chars[i * 2] = hexChars[v ushr 4]
            chars[i * 2 + 1] = hexChars[v and 0x0F]
        }
        return String(chars)
    }

    fun sha256(data: ByteArray): ByteArray {
        return MessageDigest.getInstance("SHA-256").digest(data)
    }

    fun deriveRoomTag(pairToken: String): String {
        val digest = sha256("senkron-room-v1:$pairToken".toByteArray(Charsets.UTF_8))
        return toHexLower(digest).substring(0, 32)
    }

    private fun deriveSignalingKey(pairToken: String): SecretKeySpec {
        val keyBytes = sha256("senkron-sig-v1:$pairToken".toByteArray(Charsets.UTF_8))
        return SecretKeySpec(keyBytes, "AES")
    }

    fun encryptNostrTicket(pairToken: String, ticketJson: String): String {
        val key = deriveSignalingKey(pairToken)
        val nonce = generateRandomBytes(12)
        val cipher = Cipher.getInstance("AES/GCM/NoPadding")
        cipher.init(Cipher.ENCRYPT_MODE, key, GCMParameterSpec(128, nonce))
        val ciphertext = cipher.doFinal(ticketJson.toByteArray(Charsets.UTF_8))
        val combined = ByteArray(12 + ciphertext.size)
        System.arraycopy(nonce, 0, combined, 0, 12)
        System.arraycopy(ciphertext, 0, combined, 12, ciphertext.size)
        return Base64.getEncoder().encodeToString(combined)
    }

    fun decryptNostrTicket(pairToken: String, contentBase64: String): String? {
        return try {
            val decoded = Base64.getDecoder().decode(contentBase64.trim())
            if (decoded.size < 12 + GCM_TAG_BYTES) return null
            val nonce = decoded.copyOfRange(0, 12)
            val ciphertext = decoded.copyOfRange(12, decoded.size)
            val key = deriveSignalingKey(pairToken)
            val cipher = Cipher.getInstance("AES/GCM/NoPadding")
            cipher.init(Cipher.DECRYPT_MODE, key, GCMParameterSpec(128, nonce))
            val plaintext = cipher.doFinal(ciphertext)
            String(plaintext, Charsets.UTF_8)
        } catch (_: Exception) {
            null
        }
    }

    data class DecryptedEnvelope(
        val innerType: Int,
        val payload: ByteArray,
    )

    class Session(
        pairToken: String,
        localNonceHex: String,
        remoteNonceHex: String,
    ) {
        private val keySpec: SecretKeySpec
        private val localRoleSalt: ByteArray
        private val remoteRoleSalt: ByteArray

        private val txLock = Any()
        private val rxLock = Any()
        private val txCipher = Cipher.getInstance("AES/GCM/NoPadding")
        private val rxCipher = Cipher.getInstance("AES/GCM/NoPadding")

        private var txCounter = 0L
        private var maxSeenCounter = 0L
        private var replayWindowMask = 0L

        init {
            val localNorm = localNonceHex.lowercase()
            val remoteNorm = remoteNonceHex.lowercase()
            require(isValidNonceHex(localNorm) && isValidNonceHex(remoteNorm)) {
                "Invalid E2EE nonce"
            }
            require(localNorm != remoteNorm) {
                "Identical local and remote E2EE nonces"
            }
            val localSmaller = localNorm < remoteNorm
            val nMin = if (localSmaller) localNorm else remoteNorm
            val nMax = if (localSmaller) remoteNorm else localNorm
            val keyMaterial = "senkron-e2ee-v1:$pairToken:$nMin:$nMax".toByteArray(Charsets.UTF_8)
            keySpec = SecretKeySpec(sha256(keyMaterial), "AES")

            val salt1 = byteArrayOf(0x00, 0x00, 0x00, 0x01)
            val salt2 = byteArrayOf(0x00, 0x00, 0x00, 0x02)
            localRoleSalt = if (localSmaller) salt1 else salt2
            remoteRoleSalt = if (localSmaller) salt2 else salt1
        }

        fun encrypt(innerType: Int, plaintext: ByteArray): ByteArray {
            synchronized(txLock) {
                txCounter += 1L
                val counter = txCounter
                val iv = ByteArray(12)
                System.arraycopy(localRoleSalt, 0, iv, 0, 4)
                ByteBuffer.wrap(iv, 4, 8).order(ByteOrder.BIG_ENDIAN).putLong(counter)

                val header = ByteArray(HEADER_SIZE)
                System.arraycopy(MAGIC, 0, header, 0, 4)
                header[4] = (innerType and 0xFF).toByte()
                System.arraycopy(iv, 0, header, 5, 12)

                txCipher.init(Cipher.ENCRYPT_MODE, keySpec, GCMParameterSpec(128, iv))
                txCipher.updateAAD(header)
                val ciphertext = txCipher.doFinal(plaintext)

                val out = ByteArray(HEADER_SIZE + ciphertext.size)
                System.arraycopy(header, 0, out, 0, HEADER_SIZE)
                System.arraycopy(ciphertext, 0, out, HEADER_SIZE, ciphertext.size)
                return out
            }
        }

        fun decrypt(frame: ByteArray): DecryptedEnvelope? {
            if (!isSkenFrame(frame)) return null
            val innerType = frame[4].toInt() and 0xFF
            if (innerType !in INNER_JSON..INNER_SKAU) return null

            // Verify expected remote role salt before decrypting
            for (i in 0 until 4) {
                if (frame[5 + i] != remoteRoleSalt[i]) return null
            }

            val counter = ByteBuffer.wrap(frame, 9, 8).order(ByteOrder.BIG_ENDIAN).long
            if (counter <= 0L) return null

            synchronized(rxLock) {
                if (!isCounterAcceptableLocked(counter)) {
                    return null
                }
                val iv = frame.copyOfRange(5, 17)
                val aad = frame.copyOfRange(0, HEADER_SIZE)
                val plaintext = try {
                    rxCipher.init(Cipher.DECRYPT_MODE, keySpec, GCMParameterSpec(128, iv))
                    rxCipher.updateAAD(aad)
                    rxCipher.doFinal(frame, HEADER_SIZE, frame.size - HEADER_SIZE)
                } catch (_: Exception) {
                    return null
                }
                acceptCounterLocked(counter)
                return DecryptedEnvelope(innerType = innerType, payload = plaintext)
            }
        }

        private fun isCounterAcceptableLocked(counter: Long): Boolean {
            if (maxSeenCounter == 0L) return true
            if (counter > maxSeenCounter) return true
            val diff = maxSeenCounter - counter
            if (diff >= 64L) return false
            return ((replayWindowMask ushr diff.toInt()) and 1L) == 0L
        }

        private fun acceptCounterLocked(counter: Long) {
            if (maxSeenCounter == 0L) {
                maxSeenCounter = counter
                replayWindowMask = 1L
            } else if (counter > maxSeenCounter) {
                val shift = counter - maxSeenCounter
                replayWindowMask = if (shift >= 64L) {
                    1L
                } else {
                    (replayWindowMask shl shift.toInt()) or 1L
                }
                maxSeenCounter = counter
            } else {
                val diff = (maxSeenCounter - counter).toInt()
                replayWindowMask = replayWindowMask or (1L shl diff)
            }
        }
    }
}
