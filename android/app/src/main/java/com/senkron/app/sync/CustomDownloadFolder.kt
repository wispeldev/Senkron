package com.senkron.app.sync

import android.content.Context
import android.content.Intent
import android.net.Uri
import android.provider.DocumentsContract
import java.io.File
import java.io.FileInputStream

data class CustomDownloadFolderConfig(
    val treeUri: String? = null,
    val label: String? = null,
)

object CustomDownloadFolder {

    private const val PREFS_NAME = "senkron_prefs"
    const val KEY_CUSTOM_DOWNLOAD_TREE_URI = "custom_download_tree_uri"
    const val KEY_CUSTOM_DOWNLOAD_LABEL = "custom_download_label"
    const val DEFAULT_LABEL = "Downloads/Senkron"

    fun loadConfig(context: Context): CustomDownloadFolderConfig {
        val prefs = context.getSharedPreferences(PREFS_NAME, Context.MODE_PRIVATE)
        val uriStr = prefs.getString(KEY_CUSTOM_DOWNLOAD_TREE_URI, null)?.takeIf { it.isNotBlank() }
        val label = prefs.getString(KEY_CUSTOM_DOWNLOAD_LABEL, null)?.takeIf { it.isNotBlank() }
        if (uriStr == null) return CustomDownloadFolderConfig()
        val parsed = runCatching { Uri.parse(uriStr) }.getOrNull()
        if (parsed == null || !hasPersistedTreePermission(context, parsed)) {
            prefs.edit()
                .remove(KEY_CUSTOM_DOWNLOAD_TREE_URI)
                .remove(KEY_CUSTOM_DOWNLOAD_LABEL)
                .apply()
            return CustomDownloadFolderConfig()
        }
        return CustomDownloadFolderConfig(treeUri = uriStr, label = label ?: DEFAULT_LABEL)
    }

    fun saveTreeUri(context: Context, treeUri: Uri): CustomDownloadFolderConfig {
        val appContext = context.applicationContext
        val flags = Intent.FLAG_GRANT_READ_URI_PERMISSION or Intent.FLAG_GRANT_WRITE_URI_PERMISSION
        try {
            appContext.contentResolver.takePersistableUriPermission(treeUri, flags)
        } catch (_: Exception) {
        }
        val docId = try {
            DocumentsContract.getTreeDocumentId(treeUri)
        } catch (_: Exception) {
            treeUri.lastPathSegment.orEmpty()
        }
        val label = extractReadableFolderLabelFromDocId(docId)
        val uriString = treeUri.toString()
        appContext.getSharedPreferences(PREFS_NAME, Context.MODE_PRIVATE)
            .edit()
            .putString(KEY_CUSTOM_DOWNLOAD_TREE_URI, uriString)
            .putString(KEY_CUSTOM_DOWNLOAD_LABEL, label)
            .apply()
        return CustomDownloadFolderConfig(treeUri = uriString, label = label)
    }

    fun resetToDefault(context: Context): CustomDownloadFolderConfig {
        val appContext = context.applicationContext
        val prefs = appContext.getSharedPreferences(PREFS_NAME, Context.MODE_PRIVATE)
        val oldUri = prefs.getString(KEY_CUSTOM_DOWNLOAD_TREE_URI, null)?.takeIf { it.isNotBlank() }
        if (oldUri != null) {
            try {
                val flags = Intent.FLAG_GRANT_READ_URI_PERMISSION or Intent.FLAG_GRANT_WRITE_URI_PERMISSION
                appContext.contentResolver.releasePersistableUriPermission(Uri.parse(oldUri), flags)
            } catch (_: Exception) {
            }
        }
        prefs.edit()
            .remove(KEY_CUSTOM_DOWNLOAD_TREE_URI)
            .remove(KEY_CUSTOM_DOWNLOAD_LABEL)
            .apply()
        return CustomDownloadFolderConfig()
    }

    fun hasPersistedTreePermission(context: Context, treeUri: Uri): Boolean {
        return try {
            context.contentResolver.persistedUriPermissions.any {
                it.uri == treeUri && it.isReadPermission && it.isWritePermission
            }
        } catch (_: Exception) {
            false
        }
    }

    fun writeToCustomTree(
        context: Context,
        treeUriString: String,
        folderLabel: String?,
        srcFile: File,
        fileName: String,
        mimeType: String,
    ): Pair<String, String>? {
        val appContext = context.applicationContext
        val treeUri = runCatching { Uri.parse(treeUriString) }.getOrNull() ?: return null
        if (!hasPersistedTreePermission(appContext, treeUri)) {
            return null
        }
        val resolver = appContext.contentResolver
        val treeDocId = try {
            DocumentsContract.getTreeDocumentId(treeUri)
        } catch (_: Exception) {
            return null
        }
        val parentDocUri = DocumentsContract.buildDocumentUriUsingTree(treeUri, treeDocId)
        val safeName = FileTransferManager.sanitizeFileName(fileName)
        val effectiveMime = mimeType.ifBlank { "application/octet-stream" }
        val docUri = try {
            DocumentsContract.createDocument(resolver, parentDocUri, effectiveMime, safeName)
        } catch (_: Exception) {
            null
        } ?: return null

        return try {
            resolver.openOutputStream(docUri)?.use { out ->
                FileInputStream(srcFile).use { input ->
                    input.copyTo(out, bufferSize = 65_536)
                }
                out.flush()
            } ?: throw IllegalStateException("SAF output stream null")
            val displayBase = folderLabel?.takeIf { it.isNotBlank() } ?: "Özel Klasör"
            docUri.toString() to "$displayBase/$safeName"
        } catch (_: Exception) {
            try {
                DocumentsContract.deleteDocument(resolver, docUri)
            } catch (_: Exception) {
            }
            null
        }
    }

    fun extractReadableFolderLabelFromDocId(docId: String): String {
        val decoded = runCatching {
            java.net.URLDecoder.decode(docId.replace("+", "%2B"), "UTF-8")
        }.getOrDefault(docId).trim()
        if (decoded.isEmpty()) return "Özel Klasör"
        val afterColon = if (decoded.contains(':')) decoded.substringAfter(':') else decoded
        val cleaned = afterColon.trim().trim('/')
        return cleaned.ifEmpty { "Dahili Depolama" }
    }
}
