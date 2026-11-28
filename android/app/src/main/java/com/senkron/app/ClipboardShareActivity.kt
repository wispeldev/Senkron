package com.senkron.app

import android.app.Activity
import android.content.Intent
import android.net.Uri
import android.os.Build
import android.os.Bundle
import android.widget.Toast
import java.io.File
import java.io.FileOutputStream

class ClipboardShareActivity : Activity() {

    private var handled = false

    override fun onCreate(savedInstanceState: Bundle?) {
        super.onCreate(savedInstanceState)
        val engine = (application as SenkronApplication).syncEngine
        engine.start()
        if (handleIncomingShareIntent(intent)) {
            handled = true
            finish()
        }
    }

    override fun onWindowFocusChanged(hasFocus: Boolean) {
        super.onWindowFocusChanged(hasFocus)
        if (hasFocus && !handled) {
            handled = true
            val engine = (application as SenkronApplication).syncEngine
            val sent = engine.pushCurrentSystemClipboardInternal(onlyIfChanged = false)
            val message = if (sent) {
                "Pano PC'ye gönderildi"
            } else {
                "Panoda gönderilecek yeni içerik yok"
            }
            Toast.makeText(applicationContext, message, Toast.LENGTH_SHORT).show()
            finish()
        }
    }

    private fun handleIncomingShareIntent(incoming: Intent?): Boolean {
        if (incoming == null) return false
        val engine = (application as SenkronApplication).syncEngine
        return when (incoming.action) {
            Intent.ACTION_PROCESS_TEXT -> {
                val selectedText = incoming.getCharSequenceExtra(Intent.EXTRA_PROCESS_TEXT)?.toString()
                if (!selectedText.isNullOrBlank() && engine.pushClipboardText(selectedText) != null) {
                    Toast.makeText(applicationContext, "PC panosuna gönderildi", Toast.LENGTH_SHORT).show()
                }
                true
            }

            Intent.ACTION_SEND -> {
                val mime = incoming.type.orEmpty()
                if (mime.startsWith("image/", ignoreCase = true)) {
                    val streamUri = extractStreamUri(incoming)
                    if (streamUri != null) {
                        val cachedUri = copySharedImageToCache(streamUri) ?: streamUri
                        engine.pushClipboardImageUriAsync(cachedUri, label = "Paylaşılan görsel")
                        Toast.makeText(applicationContext, "Görsel PC panosuna gönderildi", Toast.LENGTH_SHORT).show()
                    }
                    true
                } else {
                    val sharedText = incoming.getStringExtra(Intent.EXTRA_TEXT)
                        ?: incoming.getCharSequenceExtra(Intent.EXTRA_TEXT)?.toString()
                    if (!sharedText.isNullOrBlank() && engine.pushClipboardText(sharedText) != null) {
                        Toast.makeText(applicationContext, "PC panosuna gönderildi", Toast.LENGTH_SHORT).show()
                    }
                    true
                }
            }

            else -> false
        }
    }

    @Suppress("DEPRECATION")
    private fun extractStreamUri(intent: Intent): Uri? {
        return if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.TIRAMISU) {
            intent.getParcelableExtra(Intent.EXTRA_STREAM, Uri::class.java)
        } else {
            intent.getParcelableExtra(Intent.EXTRA_STREAM)
        }
    }

    private fun copySharedImageToCache(sourceUri: Uri): Uri? {
        return runCatching {
            val now = System.currentTimeMillis()
            cacheDir.listFiles()?.forEach { f ->
                if (f.name.startsWith("shared_clip_") && now - f.lastModified() > 10 * 60 * 1000L) {
                    runCatching { f.delete() }
                }
            }
            val tempFile = File(cacheDir, "shared_clip_${now}.img")
            val maxBytes = 20L * 1024L * 1024L
            var copied = 0L
            contentResolver.openInputStream(sourceUri)?.use { input ->
                FileOutputStream(tempFile).use { output ->
                    val buf = ByteArray(16 * 1024)
                    while (true) {
                        val n = input.read(buf)
                        if (n <= 0) break
                        copied += n
                        if (copied > maxBytes) {
                            runCatching { tempFile.delete() }
                            return null
                        }
                        output.write(buf, 0, n)
                    }
                }
            } ?: return null
            if (copied <= 0L) {
                runCatching { tempFile.delete() }
                return null
            }
            Uri.fromFile(tempFile)
        }.getOrNull()
    }
}
