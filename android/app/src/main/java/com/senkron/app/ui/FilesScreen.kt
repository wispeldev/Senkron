package com.senkron.app.ui

import android.app.DownloadManager
import android.content.Context
import android.content.Intent
import android.net.Uri
import android.os.Environment
import android.provider.DocumentsContract
import android.provider.OpenableColumns
import androidx.activity.compose.rememberLauncherForActivityResult
import androidx.activity.result.contract.ActivityResultContracts
import androidx.compose.animation.core.FastOutSlowInEasing
import androidx.compose.animation.core.RepeatMode
import androidx.compose.animation.core.animateFloat
import androidx.compose.animation.core.infiniteRepeatable
import androidx.compose.animation.core.rememberInfiniteTransition
import androidx.compose.animation.core.tween
import androidx.compose.foundation.BorderStroke
import androidx.compose.foundation.background
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.PaddingValues
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.navigationBarsPadding
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.statusBarsPadding
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.lazy.items
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.automirrored.rounded.ArrowBack
import androidx.compose.material.icons.outlined.FolderOpen
import androidx.compose.material.icons.outlined.UploadFile
import androidx.compose.material.icons.rounded.ArrowDownward
import androidx.compose.material.icons.rounded.ArrowUpward
import androidx.compose.material.icons.rounded.CheckCircleOutline
import androidx.compose.material.icons.rounded.ErrorOutline
import androidx.compose.material3.Button
import androidx.compose.material3.ButtonDefaults
import androidx.compose.material3.HorizontalDivider
import androidx.compose.material3.Icon
import androidx.compose.material3.LinearProgressIndicator
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.OutlinedButton
import androidx.compose.material3.Surface
import androidx.compose.material3.Switch
import androidx.compose.material3.SwitchDefaults
import androidx.compose.material3.Text
import androidx.compose.material3.TextButton
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import com.senkron.app.model.ConnectionStatus
import com.senkron.app.sync.ConnectionPath
import com.senkron.app.sync.CustomDownloadFolder
import com.senkron.app.sync.CustomDownloadFolderConfig
import com.senkron.app.sync.FileTransferEntry
import com.senkron.app.sync.TransferDirection
import com.senkron.app.sync.TransferStatus
import com.senkron.app.ui.theme.JetBrainsMonoFamily
import com.senkron.app.ui.theme.PlusJakartaSansFamily
import com.senkron.app.ui.theme.SenkronColors
import java.text.SimpleDateFormat
import java.util.Date
import java.util.Locale

private const val BT_LARGE_FILE_WARN_BYTES = 25L * 1024L * 1024L

@Composable
fun FilesScreen(
    transfers: List<FileTransferEntry>,
    autoAccept: Boolean,
    customDownloadFolder: CustomDownloadFolderConfig,
    connectionStatus: ConnectionStatus,
    connectionPath: ConnectionPath = ConnectionPath.SEARCHING,
    p2pConnecting: Boolean = false,
    btConnecting: Boolean = false,
    hasPendingPairChallenge: Boolean = false,
    sessionTrusted: Boolean,
    rttMs: Long?,
    connectedPeerName: String?,
    onBackHome: () -> Unit,
    onOpenPeerDialog: () -> Unit,
    onAutoAcceptChange: (Boolean) -> Unit,
    onSelectCustomFolder: (Uri) -> Unit,
    onResetCustomFolder: () -> Unit,
    onSendFiles: (List<Uri>) -> Unit,
    onAcceptTransfer: (String) -> Unit,
    onRejectTransfer: (String) -> Unit,
    onCancelTransfer: (String) -> Unit,
    onClearCompleted: () -> Unit,
    onShowMessage: (String) -> Unit,
) {
    val context = LocalContext.current
    var pickedLargeOverBt by remember { mutableStateOf(false) }

    LaunchedEffect(connectionPath) {
        if (connectionPath != ConnectionPath.BLUETOOTH) {
            pickedLargeOverBt = false
        }
    }

    val filePicker = rememberLauncherForActivityResult(
        contract = ActivityResultContracts.OpenMultipleDocuments(),
    ) { uris ->
        if (uris.isNotEmpty()) {
            if (connectionPath == ConnectionPath.BLUETOOTH) {
                val hasLarge = uris.any { queryUriFileSize(context, it) > BT_LARGE_FILE_WARN_BYTES }
                if (hasLarge) {
                    pickedLargeOverBt = true
                }
            }
            onSendFiles(uris)
        }
    }
    val folderPicker = rememberLauncherForActivityResult(
        contract = ActivityResultContracts.OpenDocumentTree(),
    ) { treeUri ->
        if (treeUri != null) {
            onSelectCustomFolder(treeUri)
            onShowMessage(sNow("Özel kayıt klasörü güncellendi", "Custom save folder updated"))
        }
    }

    val activeTransfers = remember(transfers) {
        transfers.filter {
            it.status == TransferStatus.PREPARING ||
                it.status == TransferStatus.AWAITING_ACCEPTANCE ||
                it.status == TransferStatus.TRANSFERRING ||
                it.status == TransferStatus.VERIFYING
        }
    }
    val completedTransfers = remember(transfers) {
        transfers.filter {
            it.status == TransferStatus.COMPLETED ||
                it.status == TransferStatus.FAILED ||
                it.status == TransferStatus.REJECTED ||
                it.status == TransferStatus.CANCELLED
        }
    }

    val showBtLargeFileNotice = connectionPath == ConnectionPath.BLUETOOTH &&
        (pickedLargeOverBt || activeTransfers.any { it.fileSize > BT_LARGE_FILE_WARN_BYTES })

    Column(
        modifier = Modifier
            .fillMaxSize()
            .background(SenkronColors.WarmPaperCanvas)
            .navigationBarsPadding(),
    ) {
        ModuleSubTopBar(
            title = s("Dosya Transferi", "File Transfer"),
            connectionStatus = connectionStatus,
            connectionPath = connectionPath,
            p2pConnecting = p2pConnecting,
            btConnecting = btConnecting,
            hasPendingPairChallenge = hasPendingPairChallenge,
            sessionTrusted = sessionTrusted,
            rttMs = rttMs,
            onBackHome = onBackHome,
            onStatusClick = onOpenPeerDialog,
        )

        LazyColumn(
            modifier = Modifier.fillMaxSize(),
            contentPadding = PaddingValues(16.dp),
            verticalArrangement = Arrangement.spacedBy(14.dp),
        ) {
            if (showBtLargeFileNotice) {
                item(key = "bt_large_file_strip") {
                    Surface(
                        color = SenkronColors.SlateWash,
                        shape = RoundedCornerShape(12.dp),
                        border = BorderStroke(1.dp, SenkronColors.SlateBorder),
                        modifier = Modifier.fillMaxWidth(),
                    ) {
                        Row(
                            modifier = Modifier
                                .fillMaxWidth()
                                .padding(horizontal = 12.dp, vertical = 10.dp),
                            verticalAlignment = Alignment.CenterVertically,
                            horizontalArrangement = Arrangement.spacedBy(8.dp),
                        ) {
                            Box(
                                modifier = Modifier
                                    .size(7.dp)
                                    .clip(CircleShape)
                                    .background(SenkronColors.SlateInk),
                            )
                            Text(
                                text = s(
                                    "Bluetooth üzerinden büyük dosya aktarımı yavaş olabilir (~200 KB/sn). Ev Wi-Fi veya USB önerilir.",
                                    "Large file transfers over Bluetooth can be slow (~200 KB/s). Home Wi-Fi or USB is recommended.",
                                ),
                                style = MaterialTheme.typography.bodyMedium.copy(
                                    fontSize = 12.5.sp,
                                    lineHeight = 18.sp,
                                ),
                                color = SenkronColors.SlateInk,
                                modifier = Modifier.weight(1f),
                            )
                        }
                    }
                }
            }

            item(key = "send_box") {
                Surface(
                    color = SenkronColors.PurePaperSurface,
                    shape = RoundedCornerShape(18.dp),
                    border = BorderStroke(1.5.dp, SenkronColors.FocusedStoneBorder),
                    modifier = Modifier.fillMaxWidth(),
                ) {
                    Column(
                        modifier = Modifier.padding(16.dp),
                        verticalArrangement = Arrangement.spacedBy(12.dp),
                    ) {
                        Text(
                            text = s(
                                "Bağlı bilgisayarınızla anında dosya paylaşın",
                                "Share files instantly with your connected PC",
                            ),
                            style = MaterialTheme.typography.titleMedium.copy(fontSize = 16.sp),
                            color = SenkronColors.CharcoalInk,
                        )
                        Text(
                            text = if (sessionTrusted) {
                                val peer = connectedPeerName ?: s("Masaüstü", "Desktop")
                                when (connectionPath) {
                                    ConnectionPath.USB -> s(
                                        "$peer ile kablolu USB dosya aktarımı aktif — bulut yok.",
                                        "Wired USB file transfer active with $peer — no cloud.",
                                    )
                                    ConnectionPath.BLUETOOTH -> s(
                                        "$peer ile şifreli Bluetooth dosya aktarımı aktif.",
                                        "Encrypted Bluetooth file transfer active with $peer.",
                                    )
                                    ConnectionPath.P2P -> s(
                                        "$peer ile şifreli uzaktan P2P dosya aktarımı aktif — bulut yok.",
                                        "Encrypted remote P2P file transfer active with $peer — no cloud.",
                                    )
                                    else -> s(
                                        "$peer ile yerel ağ dosya aktarımı aktif — bulut yok.",
                                        "Local network file transfer active with $peer — no cloud.",
                                    )
                                }
                            } else {
                                s(
                                    "Dosya göndermek için önce bilgisayarınızla bağlantı kurun.",
                                    "Connect to your PC first to send files.",
                                )
                            },
                            style = MaterialTheme.typography.bodyMedium.copy(fontSize = 13.sp),
                            color = SenkronColors.MutedSteel,
                        )
                        Button(
                            onClick = { filePicker.launch(arrayOf("*/*")) },
                            enabled = sessionTrusted,
                            colors = ButtonDefaults.buttonColors(
                                containerColor = SenkronColors.BurntTerracotta,
                                contentColor = SenkronColors.OnAccentWhite,
                                disabledContainerColor = SenkronColors.RecessedStone,
                                disabledContentColor = SenkronColors.MutedSteel,
                            ),
                            shape = RoundedCornerShape(12.dp),
                            modifier = Modifier
                                .fillMaxWidth()
                                .height(48.dp),
                        ) {
                            Icon(
                                imageVector = Icons.Outlined.UploadFile,
                                contentDescription = null,
                                modifier = Modifier.size(18.dp),
                            )
                            Spacer(modifier = Modifier.width(8.dp))
                            Text(
                                text = s("Dosya Seç ve Gönder", "Select & Send Files"),
                                style = MaterialTheme.typography.labelLarge,
                            )
                        }

                        Surface(
                            color = SenkronColors.WarmPaperCanvas,
                            shape = RoundedCornerShape(12.dp),
                            border = BorderStroke(1.dp, SenkronColors.WhisperBorder),
                            modifier = Modifier.fillMaxWidth(),
                        ) {
                            Row(
                                modifier = Modifier
                                    .fillMaxWidth()
                                    .padding(horizontal = 12.dp, vertical = 8.dp),
                                verticalAlignment = Alignment.CenterVertically,
                                horizontalArrangement = Arrangement.SpaceBetween,
                            ) {
                                Column(modifier = Modifier.weight(1f)) {
                                    Text(
                                        text = s("Otomatik Kabul", "Auto Accept"),
                                        style = MaterialTheme.typography.labelLarge,
                                        color = SenkronColors.CharcoalInk,
                                    )
                                    Text(
                                        text = if (customDownloadFolder.treeUri != null) {
                                            s(
                                                "Kayıt konumu: ${customDownloadFolder.label ?: "Özel Klasör"}",
                                                "Save location: ${customDownloadFolder.label ?: "Custom Folder"}",
                                            )
                                        } else {
                                            s(
                                                "Kayıt konumu: Varsayılan (Downloads/Senkron)",
                                                "Save location: Default (Downloads/Senkron)",
                                            )
                                        },
                                        style = MaterialTheme.typography.labelSmall,
                                        color = SenkronColors.MutedSteel,
                                        maxLines = 1,
                                        overflow = TextOverflow.Ellipsis,
                                    )
                                }
                                Switch(
                                    checked = autoAccept,
                                    onCheckedChange = onAutoAcceptChange,
                                    colors = SwitchDefaults.colors(
                                        checkedThumbColor = SenkronColors.OnAccentWhite,
                                        checkedTrackColor = SenkronColors.BurntTerracotta,
                                        uncheckedThumbColor = SenkronColors.PurePaperSurface,
                                        uncheckedTrackColor = SenkronColors.FocusedStoneBorder,
                                    ),
                                )
                            }
                        }

                        Surface(
                            color = SenkronColors.WarmPaperCanvas,
                            shape = RoundedCornerShape(12.dp),
                            border = BorderStroke(1.dp, SenkronColors.WhisperBorder),
                            modifier = Modifier.fillMaxWidth(),
                        ) {
                            Column(
                                modifier = Modifier
                                    .fillMaxWidth()
                                    .padding(horizontal = 12.dp, vertical = 10.dp),
                                verticalArrangement = Arrangement.spacedBy(8.dp),
                            ) {
                                Row(
                                    verticalAlignment = Alignment.CenterVertically,
                                    horizontalArrangement = Arrangement.spacedBy(8.dp),
                                ) {
                                    Icon(
                                        imageVector = Icons.Outlined.FolderOpen,
                                        contentDescription = null,
                                        tint = SenkronColors.BurntTerracotta,
                                        modifier = Modifier.size(18.dp),
                                    )
                                    Column(modifier = Modifier.weight(1f)) {
                                        Text(
                                            text = s("Dosya & Görsel Kayıt Klasörü", "File & Image Save Folder"),
                                            style = MaterialTheme.typography.labelLarge,
                                            color = SenkronColors.CharcoalInk,
                                        )
                                        Text(
                                            text = if (customDownloadFolder.treeUri != null) {
                                                customDownloadFolder.label ?: s("Özel Klasör", "Custom Folder")
                                            } else {
                                                s(
                                                    "Varsayılan: ${CustomDownloadFolder.DEFAULT_LABEL}",
                                                    "Default: ${CustomDownloadFolder.DEFAULT_LABEL}",
                                                )
                                            },
                                            style = MaterialTheme.typography.labelSmall,
                                            color = SenkronColors.MutedSteel,
                                            maxLines = 1,
                                            overflow = TextOverflow.Ellipsis,
                                        )
                                    }
                                }
                                Row(
                                    modifier = Modifier.fillMaxWidth(),
                                    horizontalArrangement = Arrangement.spacedBy(8.dp),
                                ) {
                                    OutlinedButton(
                                        onClick = { folderPicker.launch(null) },
                                        shape = RoundedCornerShape(10.dp),
                                        border = BorderStroke(1.dp, SenkronColors.FocusedStoneBorder),
                                        modifier = Modifier.weight(1f),
                                    ) {
                                        Text(
                                            text = s("Klasör Seç", "Choose Folder"),
                                            style = MaterialTheme.typography.labelLarge.copy(fontSize = 12.5.sp),
                                            color = SenkronColors.CharcoalInk,
                                        )
                                    }
                                    if (customDownloadFolder.treeUri != null) {
                                        OutlinedButton(
                                            onClick = {
                                                onResetCustomFolder()
                                                onShowMessage(
                                                    sNow(
                                                        "Varsayılan klasöre (Downloads/Senkron) dönüldü",
                                                        "Reset to default folder (Downloads/Senkron)",
                                                    ),
                                                )
                                            },
                                            shape = RoundedCornerShape(10.dp),
                                            border = BorderStroke(1.dp, SenkronColors.WhisperBorder),
                                        ) {
                                            Text(
                                                text = s("Varsayılan", "Default"),
                                                style = MaterialTheme.typography.labelLarge.copy(fontSize = 12.5.sp),
                                                color = SenkronColors.MutedSteel,
                                            )
                                        }
                                    }
                                }
                            }
                        }
                    }
                }
            }

            if (activeTransfers.isNotEmpty()) {
                item(key = "active_hdr") {
                    Text(
                        text = s(
                            "AKTİF TRANSFERLER (${activeTransfers.size})",
                            "ACTIVE TRANSFERS (${activeTransfers.size})",
                        ),
                        style = MaterialTheme.typography.labelMedium,
                        color = SenkronColors.MutedSteel,
                    )
                }
                items(activeTransfers, key = { it.transferId }) { item ->
                    ActiveTransferCard(
                        entry = item,
                        onAccept = { onAcceptTransfer(item.transferId) },
                        onReject = { onRejectTransfer(item.transferId) },
                        onCancel = { onCancelTransfer(item.transferId) },
                    )
                }
            }

            item(key = "completed_hdr") {
                Row(
                    modifier = Modifier.fillMaxWidth(),
                    horizontalArrangement = Arrangement.SpaceBetween,
                    verticalAlignment = Alignment.CenterVertically,
                ) {
                    Text(
                        text = s(
                            "TAMAMLANANLAR (${completedTransfers.size})",
                            "COMPLETED (${completedTransfers.size})",
                        ),
                        style = MaterialTheme.typography.labelMedium,
                        color = SenkronColors.MutedSteel,
                    )
                    if (completedTransfers.isNotEmpty()) {
                        TextButton(onClick = onClearCompleted) {
                            Text(
                                text = s("Tümünü Temizle", "Clear All"),
                                style = MaterialTheme.typography.labelLarge.copy(fontSize = 12.sp),
                                color = SenkronColors.MutedSteel,
                            )
                        }
                    }
                }
            }

            if (completedTransfers.isEmpty()) {
                item(key = "completed_empty") {
                    Surface(
                        color = SenkronColors.PurePaperSurface,
                        shape = RoundedCornerShape(14.dp),
                        border = BorderStroke(1.dp, SenkronColors.WhisperBorder),
                        modifier = Modifier.fillMaxWidth(),
                    ) {
                        Text(
                            text = s(
                                "Henüz tamamlanan dosya transferi yok.",
                                "No completed file transfers yet.",
                            ),
                            style = MaterialTheme.typography.bodyMedium.copy(fontSize = 13.sp),
                            color = SenkronColors.MutedSteel,
                            modifier = Modifier.padding(16.dp),
                        )
                    }
                }
            } else {
                items(completedTransfers, key = { it.transferId }) { item ->
                    CompletedTransferCard(
                        entry = item,
                        onOpenFile = {
                            val uriStr = item.savedUri
                            if (uriStr.isNullOrBlank()) {
                                onShowMessage(item.savedDisplayPath ?: "Downloads/Senkron")
                            } else {
                                try {
                                    val intent = Intent(Intent.ACTION_VIEW).apply {
                                        setDataAndType(Uri.parse(uriStr), item.mimeType.ifBlank { "*/*" })
                                        addFlags(Intent.FLAG_GRANT_READ_URI_PERMISSION)
                                    }
                                    context.startActivity(intent)
                                } catch (_: Exception) {
                                    onShowMessage(
                                        sNow(
                                            "Dosyayı açacak uygulama bulunamadı: ${item.savedDisplayPath ?: "Downloads/Senkron"}",
                                            "No app found to open file: ${item.savedDisplayPath ?: "Downloads/Senkron"}",
                                        ),
                                    )
                                }
                            }
                        },
                        onOpenFolder = {
                            val opened = runCatching {
                                val dlIntent = Intent(DownloadManager.ACTION_VIEW_DOWNLOADS)
                                context.startActivity(dlIntent)
                            }.isSuccess || runCatching {
                                val docsUri = Uri.parse(
                                    "content://com.android.externalstorage.documents/document/primary:${Environment.DIRECTORY_DOWNLOADS}%2FSenkron",
                                )
                                val docsIntent = Intent(Intent.ACTION_VIEW).apply {
                                    setDataAndType(docsUri, DocumentsContract.Document.MIME_TYPE_DIR)
                                }
                                context.startActivity(docsIntent)
                            }.isSuccess
                            if (!opened) {
                                onShowMessage(
                                    sNow(
                                        "Klasör: ${item.savedDisplayPath ?: "Downloads/Senkron"}",
                                        "Folder: ${item.savedDisplayPath ?: "Downloads/Senkron"}",
                                    ),
                                )
                            }
                        },
                    )
                }
            }
        }
    }
}

@Composable
private fun ActiveTransferCard(
    entry: FileTransferEntry,
    onAccept: () -> Unit,
    onReject: () -> Unit,
    onCancel: () -> Unit,
) {
    val lang = LocalAppLang.current
    val pct = (entry.progress * 100f).toInt().coerceIn(0, 100)
    val pctText = if (lang == AppLang.EN) "$pct%" else "%$pct"
    val directionLabel = if (entry.direction == TransferDirection.OUTGOING) {
        s("Bu Cihaz -> ${entry.peerName}", "This Device -> ${entry.peerName}")
    } else {
        s("${entry.peerName} -> Bu Cihaz", "${entry.peerName} -> This Device")
    }

    Surface(
        color = SenkronColors.PurePaperSurface,
        shape = RoundedCornerShape(16.dp),
        border = BorderStroke(1.dp, SenkronColors.WhisperBorder),
        modifier = Modifier.fillMaxWidth(),
    ) {
        Column(
            modifier = Modifier.padding(14.dp),
            verticalArrangement = Arrangement.spacedBy(10.dp),
        ) {
            Row(
                modifier = Modifier.fillMaxWidth(),
                horizontalArrangement = Arrangement.SpaceBetween,
                verticalAlignment = Alignment.Top,
            ) {
                Row(
                    verticalAlignment = Alignment.CenterVertically,
                    horizontalArrangement = Arrangement.spacedBy(10.dp),
                    modifier = Modifier.weight(1f),
                ) {
                    Surface(
                        color = SenkronColors.TerracottaWash,
                        shape = RoundedCornerShape(10.dp),
                    ) {
                        Box(
                            modifier = Modifier.size(38.dp),
                            contentAlignment = Alignment.Center,
                        ) {
                            Icon(
                                imageVector = if (entry.direction == TransferDirection.OUTGOING) {
                                    Icons.Rounded.ArrowUpward
                                } else {
                                    Icons.Rounded.ArrowDownward
                                },
                                contentDescription = null,
                                tint = SenkronColors.BurntTerracotta,
                                modifier = Modifier.size(18.dp),
                            )
                        }
                    }
                    Column(modifier = Modifier.weight(1f)) {
                        Text(
                            text = entry.fileName,
                            style = MaterialTheme.typography.titleMedium,
                            color = SenkronColors.CharcoalInk,
                            maxLines = 1,
                            overflow = TextOverflow.Ellipsis,
                        )
                        Text(
                            text = "${formatFileSize(entry.fileSize, lang)} · $directionLabel",
                            style = MaterialTheme.typography.labelSmall,
                            color = SenkronColors.MutedSteel,
                            maxLines = 1,
                            overflow = TextOverflow.Ellipsis,
                        )
                    }
                }
                Text(
                    text = if (entry.status == TransferStatus.TRANSFERRING && entry.speedBytesPerSec > 0) {
                        "${formatSpeed(entry.speedBytesPerSec, lang)} · $pctText"
                    } else {
                        when (entry.status) {
                            TransferStatus.PREPARING -> s("Hazırlanıyor", "Preparing")
                            TransferStatus.AWAITING_ACCEPTANCE -> s("Onay bekliyor", "Awaiting approval")
                            TransferStatus.VERIFYING -> "SHA-256..."
                            else -> pctText
                        }
                    },
                    style = MaterialTheme.typography.labelSmall,
                    color = SenkronColors.BurntTerracotta,
                )
            }

            LinearProgressIndicator(
                progress = { entry.progress },
                color = SenkronColors.BurntTerracotta,
                trackColor = SenkronColors.RecessedStone,
                modifier = Modifier
                    .fillMaxWidth()
                    .height(6.dp)
                    .clip(RoundedCornerShape(9999.dp)),
            )

            if (entry.direction == TransferDirection.INCOMING && entry.status == TransferStatus.AWAITING_ACCEPTANCE) {
                Row(
                    modifier = Modifier.fillMaxWidth(),
                    horizontalArrangement = Arrangement.spacedBy(10.dp),
                ) {
                    OutlinedButton(
                        onClick = onReject,
                        border = BorderStroke(1.dp, SenkronColors.WhisperBorder),
                        shape = RoundedCornerShape(10.dp),
                        modifier = Modifier.weight(1f),
                    ) {
                        Text(
                            text = s("Reddet", "Reject"),
                            style = MaterialTheme.typography.labelLarge,
                            color = SenkronColors.CrimsonDelete,
                        )
                    }
                    Button(
                        onClick = onAccept,
                        colors = ButtonDefaults.buttonColors(
                            containerColor = SenkronColors.BurntTerracotta,
                            contentColor = SenkronColors.OnAccentWhite,
                        ),
                        shape = RoundedCornerShape(10.dp),
                        modifier = Modifier.weight(1f),
                    ) {
                        Text(
                            text = s("Kabul Et", "Accept"),
                            style = MaterialTheme.typography.labelLarge,
                        )
                    }
                }
            } else {
                Row(
                    modifier = Modifier.fillMaxWidth(),
                    horizontalArrangement = Arrangement.SpaceBetween,
                    verticalAlignment = Alignment.CenterVertically,
                ) {
                    Text(
                        text = "${formatFileSize(entry.bytesTransferred, lang)} / ${formatFileSize(entry.fileSize, lang)}",
                        style = MaterialTheme.typography.labelSmall,
                        color = SenkronColors.MutedSteel,
                    )
                    TextButton(onClick = onCancel) {
                        Text(
                            text = s("İptal Et", "Cancel"),
                            style = MaterialTheme.typography.labelLarge,
                            color = SenkronColors.CrimsonDelete,
                        )
                    }
                }
            }
        }
    }
}

@Composable
private fun CompletedTransferCard(
    entry: FileTransferEntry,
    onOpenFile: () -> Unit,
    onOpenFolder: () -> Unit,
) {
    val lang = LocalAppLang.current
    val timeText = remember(entry.createdAt) {
        SimpleDateFormat("HH:mm", Locale.ROOT).format(Date(entry.createdAt))
    }
    val isSuccess = entry.status == TransferStatus.COMPLETED

    Surface(
        color = SenkronColors.PurePaperSurface,
        shape = RoundedCornerShape(14.dp),
        border = BorderStroke(1.dp, SenkronColors.WhisperBorder),
        modifier = Modifier.fillMaxWidth(),
    ) {
        Column(
            modifier = Modifier
                .fillMaxWidth()
                .padding(14.dp),
            verticalArrangement = Arrangement.spacedBy(10.dp),
        ) {
            Row(
                verticalAlignment = Alignment.CenterVertically,
                horizontalArrangement = Arrangement.spacedBy(10.dp),
                modifier = Modifier.fillMaxWidth(),
            ) {
                Surface(
                    color = if (isSuccess) SenkronColors.SyncEmeraldWash else SenkronColors.CrimsonWash,
                    shape = RoundedCornerShape(10.dp),
                ) {
                    Box(
                        modifier = Modifier.size(36.dp),
                        contentAlignment = Alignment.Center,
                    ) {
                        Icon(
                            imageVector = if (isSuccess) Icons.Rounded.CheckCircleOutline else Icons.Rounded.ErrorOutline,
                            contentDescription = null,
                            tint = if (isSuccess) SenkronColors.SyncEmerald else SenkronColors.CrimsonDelete,
                            modifier = Modifier.size(18.dp),
                        )
                    }
                }
                Column(
                    modifier = Modifier.weight(1f),
                    verticalArrangement = Arrangement.spacedBy(2.dp),
                ) {
                    Text(
                        text = entry.fileName,
                        style = MaterialTheme.typography.titleMedium.copy(fontSize = 14.sp),
                        color = SenkronColors.CharcoalInk,
                        maxLines = 1,
                        overflow = TextOverflow.Ellipsis,
                    )
                    Row(
                        verticalAlignment = Alignment.CenterVertically,
                        horizontalArrangement = Arrangement.spacedBy(6.dp),
                    ) {
                        Text(
                            text = "${formatFileSize(entry.fileSize, lang)} · $timeText",
                            style = MaterialTheme.typography.labelSmall,
                            color = SenkronColors.MutedSteel,
                        )
                        Surface(
                            color = if (isSuccess) SenkronColors.SyncEmeraldWash else SenkronColors.CrimsonWash,
                            shape = RoundedCornerShape(9999.dp),
                        ) {
                            Text(
                                text = when (entry.status) {
                                    TransferStatus.COMPLETED -> s("Doğrulandı", "Verified")
                                    TransferStatus.REJECTED -> s("Reddedildi", "Rejected")
                                    TransferStatus.CANCELLED -> s("İptal", "Cancelled")
                                    else -> s("Hata", "Error")
                                },
                                style = MaterialTheme.typography.labelSmall.copy(fontSize = 10.sp),
                                color = if (isSuccess) SenkronColors.SyncEmerald else SenkronColors.CrimsonDelete,
                                modifier = Modifier.padding(horizontal = 6.dp, vertical = 2.dp),
                            )
                        }
                    }
                    if (!isSuccess && !entry.errorReason.isNullOrBlank()) {
                        Text(
                            text = entry.errorReason,
                            style = MaterialTheme.typography.bodyMedium.copy(fontSize = 11.5.sp),
                            color = SenkronColors.CrimsonDelete,
                            maxLines = 1,
                            overflow = TextOverflow.Ellipsis,
                        )
                    }
                }
            }

            if (isSuccess && entry.direction == TransferDirection.INCOMING) {
                Row(
                    modifier = Modifier.fillMaxWidth(),
                    horizontalArrangement = Arrangement.spacedBy(8.dp),
                ) {
                    Surface(
                        onClick = onOpenFile,
                        color = SenkronColors.BurntTerracotta,
                        shape = RoundedCornerShape(8.dp),
                        modifier = Modifier.weight(1f),
                    ) {
                        Box(
                            modifier = Modifier.padding(horizontal = 10.dp, vertical = 8.dp),
                            contentAlignment = Alignment.Center,
                        ) {
                            Text(
                                text = s("Dosyayı Aç", "Open File"),
                                style = MaterialTheme.typography.labelLarge.copy(fontSize = 12.sp),
                                color = SenkronColors.OnAccentWhite,
                            )
                        }
                    }
                    Surface(
                        onClick = onOpenFolder,
                        color = SenkronColors.RecessedStone,
                        shape = RoundedCornerShape(8.dp),
                        border = BorderStroke(1.dp, SenkronColors.WhisperBorder),
                        modifier = Modifier.weight(1f),
                    ) {
                        Box(
                            modifier = Modifier.padding(horizontal = 10.dp, vertical = 8.dp),
                            contentAlignment = Alignment.Center,
                        ) {
                            Text(
                                text = s("Klasörü Aç", "Open Folder"),
                                style = MaterialTheme.typography.labelLarge.copy(fontSize = 12.sp),
                                color = SenkronColors.CharcoalInk,
                            )
                        }
                    }
                }
            }
        }
    }
}

@Composable
internal fun ConnectionPathStatusPill(
    connectionStatus: ConnectionStatus,
    connectionPath: ConnectionPath,
    p2pConnecting: Boolean = false,
    sessionTrusted: Boolean,
    rttMs: Long?,
    onClick: () -> Unit,
    btConnecting: Boolean = false,
    hasPendingPairChallenge: Boolean = false,
) {
    val isLive = connectionStatus == ConnectionStatus.CONNECTED && sessionTrusted
    val bgColor: Color
    val borderColor: Color
    val textColor: Color
    val dotColor: Color
    val labelText: String

    if (isLive) {
        when (connectionPath) {
            ConnectionPath.USB -> {
                bgColor = SenkronColors.RecessedStone
                borderColor = SenkronColors.FocusedStoneBorder
                textColor = SenkronColors.CharcoalInk
                dotColor = SenkronColors.SyncEmerald
                val base = s("USB Kablolu", "USB Wired")
                labelText = if (rttMs != null) "$base · $rttMs ms" else base
            }
            ConnectionPath.P2P -> {
                bgColor = SenkronColors.TerracottaWash
                borderColor = SenkronColors.BurntTerracotta.copy(alpha = 0.30f)
                textColor = SenkronColors.BurntTerracotta
                dotColor = SenkronColors.BurntTerracotta
                val base = s("Uzaktan P2P", "Remote P2P")
                labelText = if (rttMs != null) "$base · $rttMs ms" else base
            }
            ConnectionPath.BLUETOOTH -> {
                bgColor = SenkronColors.SlateWash
                borderColor = SenkronColors.SlateBorder
                textColor = SenkronColors.SlateInk
                dotColor = SenkronColors.SlateInk
                labelText = if (rttMs != null) "Bluetooth · $rttMs ms" else "Bluetooth"
            }
            ConnectionPath.LAN, ConnectionPath.SEARCHING -> {
                bgColor = SenkronColors.SyncEmeraldWash
                borderColor = SenkronColors.SyncEmerald.copy(alpha = 0.25f)
                textColor = SenkronColors.SyncEmerald
                dotColor = SenkronColors.SyncEmerald
                val base = s("Ev Wi-Fi", "Home Wi-Fi")
                labelText = if (rttMs != null) "$base · $rttMs ms" else base
            }
        }
    } else if (hasPendingPairChallenge) {
        bgColor = SenkronColors.SearchingAmberWash
        borderColor = SenkronColors.SearchingAmber.copy(alpha = 0.25f)
        textColor = SenkronColors.SearchingAmber
        dotColor = SenkronColors.SearchingAmber
        labelText = s("Onay Bekliyor...", "Awaiting Approval...")
    } else if (btConnecting) {
        bgColor = SenkronColors.SlateWash
        borderColor = SenkronColors.SlateBorder
        textColor = SenkronColors.SlateInk
        dotColor = SenkronColors.SlateInk
        labelText = s("Bluetooth Bağlanıyor...", "Connecting Bluetooth...")
    } else if (p2pConnecting) {
        bgColor = SenkronColors.SearchingAmberWash
        borderColor = SenkronColors.SearchingAmber.copy(alpha = 0.25f)
        textColor = SenkronColors.SearchingAmber
        dotColor = SenkronColors.SearchingAmber
        labelText = s("Uzaktan Bağlanıyor...", "Connecting Remotely...")
    } else if (connectionStatus == ConnectionStatus.CONNECTING) {
        bgColor = SenkronColors.SearchingAmberWash
        borderColor = SenkronColors.SearchingAmber.copy(alpha = 0.25f)
        textColor = SenkronColors.SearchingAmber
        dotColor = SenkronColors.SearchingAmber
        labelText = s("Onay Bekliyor...", "Awaiting Approval...")
    } else {
        bgColor = SenkronColors.SearchingAmberWash
        borderColor = SenkronColors.SearchingAmber.copy(alpha = 0.25f)
        textColor = SenkronColors.SearchingAmber
        dotColor = SenkronColors.SearchingAmber
        labelText = s("PC Aranıyor...", "Searching for PC...")
    }

    val dotAlpha = if (isLive) {
        val transition = rememberInfiniteTransition(label = "status_pill_breath")
        val animated by transition.animateFloat(
            initialValue = 1.0f,
            targetValue = 0.4f,
            animationSpec = infiniteRepeatable(
                animation = tween(durationMillis = 1200, easing = FastOutSlowInEasing),
                repeatMode = RepeatMode.Reverse,
            ),
            label = "status_dot_alpha",
        )
        animated
    } else {
        1.0f
    }

    Surface(
        onClick = onClick,
        color = bgColor,
        shape = RoundedCornerShape(9999.dp),
        border = BorderStroke(1.dp, borderColor),
    ) {
        Row(
            modifier = Modifier.padding(horizontal = 10.dp, vertical = 7.dp),
            verticalAlignment = Alignment.CenterVertically,
            horizontalArrangement = Arrangement.spacedBy(6.dp),
        ) {
            Box(
                modifier = Modifier
                    .size(8.dp)
                    .clip(CircleShape)
                    .background(dotColor.copy(alpha = dotAlpha)),
            )
            Text(
                text = labelText,
                fontFamily = if (isLive) JetBrainsMonoFamily else PlusJakartaSansFamily,
                fontWeight = FontWeight.Medium,
                fontSize = 11.5.sp,
                color = textColor,
                maxLines = 1,
                overflow = TextOverflow.Ellipsis,
            )
        }
    }
}

@Composable
internal fun ModuleSubTopBar(
    title: String,
    connectionStatus: ConnectionStatus,
    connectionPath: ConnectionPath = ConnectionPath.SEARCHING,
    p2pConnecting: Boolean = false,
    sessionTrusted: Boolean,
    rttMs: Long?,
    onBackHome: () -> Unit,
    onStatusClick: () -> Unit,
    btConnecting: Boolean = false,
    hasPendingPairChallenge: Boolean = false,
) {
    Surface(
        color = SenkronColors.PurePaperSurface,
        modifier = Modifier.fillMaxWidth(),
    ) {
        Column(modifier = Modifier.statusBarsPadding()) {
            Row(
                modifier = Modifier
                    .fillMaxWidth()
                    .padding(horizontal = 12.dp, vertical = 10.dp),
                verticalAlignment = Alignment.CenterVertically,
                horizontalArrangement = Arrangement.SpaceBetween,
            ) {
                Row(
                    verticalAlignment = Alignment.CenterVertically,
                    horizontalArrangement = Arrangement.spacedBy(8.dp),
                    modifier = Modifier
                        .weight(1f)
                        .padding(end = 6.dp),
                ) {
                    Surface(
                        onClick = onBackHome,
                        color = SenkronColors.RecessedStone,
                        shape = RoundedCornerShape(9999.dp),
                    ) {
                        Row(
                            modifier = Modifier.padding(horizontal = 10.dp, vertical = 7.dp),
                            verticalAlignment = Alignment.CenterVertically,
                            horizontalArrangement = Arrangement.spacedBy(4.dp),
                        ) {
                            Icon(
                                imageVector = Icons.AutoMirrored.Rounded.ArrowBack,
                                contentDescription = s("Ana Sayfa", "Home"),
                                tint = SenkronColors.CharcoalInk,
                                modifier = Modifier.size(16.dp),
                            )
                            Text(
                                text = s("Ana Sayfa", "Home"),
                                style = MaterialTheme.typography.labelLarge.copy(fontSize = 12.sp),
                                color = SenkronColors.CharcoalInk,
                                maxLines = 1,
                            )
                        }
                    }
                    Text(
                        text = title,
                        style = MaterialTheme.typography.titleMedium.copy(fontSize = 16.sp),
                        color = SenkronColors.CharcoalInk,
                        maxLines = 1,
                        overflow = TextOverflow.Ellipsis,
                    )
                }

                ConnectionPathStatusPill(
                    connectionStatus = connectionStatus,
                    connectionPath = connectionPath,
                    p2pConnecting = p2pConnecting,
                    btConnecting = btConnecting,
                    hasPendingPairChallenge = hasPendingPairChallenge,
                    sessionTrusted = sessionTrusted,
                    rttMs = rttMs,
                    onClick = onStatusClick,
                )
            }
            HorizontalDivider(thickness = 1.dp, color = SenkronColors.WhisperBorder)
        }
    }
}

private fun queryUriFileSize(context: Context, uri: Uri): Long {
    return runCatching {
        context.contentResolver.query(uri, arrayOf(OpenableColumns.SIZE), null, null, null)?.use { cursor ->
            val idx = cursor.getColumnIndex(OpenableColumns.SIZE)
            if (idx >= 0 && cursor.moveToFirst() && !cursor.isNull(idx)) cursor.getLong(idx) else -1L
        } ?: -1L
    }.getOrDefault(-1L)
}

private fun formatFileSize(bytes: Long, lang: AppLang = AppI18n.current): String {
    if (bytes < 1024L) return "$bytes B"
    val locale = if (lang == AppLang.EN) Locale.US else Locale("tr", "TR")
    val kb = bytes / 1024.0
    if (kb < 1024.0) return String.format(locale, "%.1f KB", kb)
    val mb = kb / 1024.0
    if (mb < 1024.0) return String.format(locale, "%.1f MB", mb)
    val gb = mb / 1024.0
    return String.format(locale, "%.2f GB", gb)
}

private fun formatSpeed(bytesPerSec: Long, lang: AppLang = AppI18n.current): String {
    val locale = if (lang == AppLang.EN) Locale.US else Locale("tr", "TR")
    val mbPerSec = bytesPerSec / (1024.0 * 1024.0)
    return if (mbPerSec >= 0.1) {
        val unit = if (lang == AppLang.EN) "MB/s" else "MB/sn"
        String.format(locale, "%.1f %s", mbPerSec, unit)
    } else {
        val kbPerSec = bytesPerSec / 1024.0
        val unit = if (lang == AppLang.EN) "KB/s" else "KB/sn"
        String.format(locale, "%.0f %s", kbPerSec, unit)
    }
}
