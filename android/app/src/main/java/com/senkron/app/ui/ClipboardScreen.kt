package com.senkron.app.ui

import android.accessibilityservice.AccessibilityServiceInfo
import android.content.Context
import android.content.Intent
import android.graphics.BitmapFactory
import android.net.Uri
import android.provider.Settings
import android.view.accessibility.AccessibilityManager
import androidx.activity.compose.rememberLauncherForActivityResult
import androidx.activity.result.contract.ActivityResultContracts
import androidx.compose.ui.platform.LocalContext
import androidx.lifecycle.Lifecycle
import androidx.lifecycle.LifecycleEventObserver
import androidx.lifecycle.compose.LocalLifecycleOwner
import androidx.compose.foundation.BorderStroke
import androidx.compose.foundation.Image
import androidx.compose.foundation.background
import androidx.compose.foundation.horizontalScroll
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.PaddingValues
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.navigationBarsPadding
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.lazy.items
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.foundation.text.BasicTextField
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.outlined.ContentCopy
import androidx.compose.material.icons.outlined.ContentPasteGo
import androidx.compose.material.icons.outlined.DeleteOutline
import androidx.compose.material.icons.outlined.Download
import androidx.compose.material.icons.outlined.Image
import androidx.compose.material.icons.outlined.PushPin
import androidx.compose.material.icons.rounded.Check
import androidx.compose.material.icons.rounded.PushPin
import androidx.compose.material3.Button
import androidx.compose.material3.ButtonDefaults
import androidx.compose.material3.Icon
import androidx.compose.material3.IconButton
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.OutlinedButton
import androidx.compose.material3.Surface
import androidx.compose.material3.Switch
import androidx.compose.material3.SwitchDefaults
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.DisposableEffect
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableIntStateOf
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.ImageBitmap
import androidx.compose.ui.graphics.SolidColor
import androidx.compose.ui.graphics.asImageBitmap
import androidx.compose.ui.layout.ContentScale
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import com.senkron.app.model.ConnectionStatus
import com.senkron.app.sync.ClipboardItem
import com.senkron.app.sync.ClipboardStore
import com.senkron.app.sync.ConnectionPath
import com.senkron.app.sync.SenkronClipboardAccessibilityService
import com.senkron.app.ui.theme.JetBrainsMonoFamily
import com.senkron.app.ui.theme.SenkronColors
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.delay
import kotlinx.coroutines.withContext
import java.io.File
import java.text.SimpleDateFormat
import java.util.Date
import java.util.Locale

private enum class ClipboardFilter {
    ALL,
    PINNED,
    TEXT,
    URL,
    IMAGE,
}

@Composable
fun ClipboardScreen(
    items: List<ClipboardItem>,
    autoSync: Boolean,
    connectionStatus: ConnectionStatus,
    connectionPath: ConnectionPath = ConnectionPath.SEARCHING,
    p2pConnecting: Boolean = false,
    btConnecting: Boolean = false,
    hasPendingPairChallenge: Boolean = false,
    sessionTrusted: Boolean,
    rttMs: Long?,
    onBackHome: () -> Unit,
    onOpenPeerDialog: () -> Unit,
    onAutoSyncChange: (Boolean) -> Unit,
    onReadSystemClipboard: () -> String?,
    onPushText: (String) -> Boolean,
    onPushImageUri: (Uri) -> Unit,
    onCopyItem: (ClipboardItem) -> Unit,
    onGetImageFile: (ClipboardItem) -> File?,
    onSaveImage: (ClipboardItem) -> String?,
    onTogglePin: (String) -> Unit,
    onDeleteItem: (String) -> Unit,
    onShowMessage: (String) -> Unit,
) {
    val context = LocalContext.current
    val lifecycleOwner = LocalLifecycleOwner.current
    var overlayRefreshTick by remember { mutableIntStateOf(0) }
    DisposableEffect(lifecycleOwner) {
        val obs = LifecycleEventObserver { _, event ->
            if (event == Lifecycle.Event.ON_RESUME) overlayRefreshTick++
        }
        lifecycleOwner.lifecycle.addObserver(obs)
        onDispose { lifecycleOwner.lifecycle.removeObserver(obs) }
    }
    val canDrawOverlays = remember(overlayRefreshTick) { Settings.canDrawOverlays(context) }
    val isA11yBound = remember(overlayRefreshTick) {
        SenkronClipboardAccessibilityService.activeInstance() != null
    }
    val isA11yEnabledInSettings = remember(overlayRefreshTick) {
        val am = context.getSystemService(Context.ACCESSIBILITY_SERVICE) as? AccessibilityManager
        val enabled = am?.getEnabledAccessibilityServiceList(
            AccessibilityServiceInfo.FEEDBACK_ALL_MASK,
        ).orEmpty()
        enabled.any { it.resolveInfo?.serviceInfo?.packageName == context.packageName }
    }

    var draftText by remember { mutableStateOf("") }
    var activeFilter by remember { mutableStateOf(ClipboardFilter.ALL) }
    var copiedItemId by remember { mutableStateOf<String?>(null) }

    val imagePicker = rememberLauncherForActivityResult(
        contract = ActivityResultContracts.GetContent(),
    ) { uri ->
        if (uri != null) {
            onPushImageUri(uri)
        }
    }

    LaunchedEffect(copiedItemId) {
        if (copiedItemId != null) {
            delay(1400L)
            copiedItemId = null
        }
    }

    val filtered = remember(items, activeFilter) {
        when (activeFilter) {
            ClipboardFilter.ALL -> items
            ClipboardFilter.PINNED -> items.filter { it.pinned }
            ClipboardFilter.TEXT -> items.filter { it.kind == ClipboardStore.KIND_TEXT }
            ClipboardFilter.URL -> items.filter { it.kind == ClipboardStore.KIND_URL }
            ClipboardFilter.IMAGE -> items.filter { it.kind == ClipboardStore.KIND_IMAGE }
        }
    }

    Column(
        modifier = Modifier
            .fillMaxSize()
            .background(SenkronColors.WarmPaperCanvas)
            .navigationBarsPadding(),
    ) {
        ModuleSubTopBar(
            title = s("Ortak Pano", "Shared Clipboard"),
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
            verticalArrangement = Arrangement.spacedBy(12.dp),
        ) {
            item(key = "auto_sync_toggle") {
                Surface(
                    color = SenkronColors.PurePaperSurface,
                    shape = RoundedCornerShape(16.dp),
                    border = BorderStroke(1.dp, SenkronColors.WhisperBorder),
                    modifier = Modifier.fillMaxWidth(),
                ) {
                    Row(
                        modifier = Modifier
                            .fillMaxWidth()
                            .padding(horizontal = 14.dp, vertical = 12.dp),
                        verticalAlignment = Alignment.CenterVertically,
                        horizontalArrangement = Arrangement.SpaceBetween,
                    ) {
                        Column(
                            modifier = Modifier
                                .weight(1f)
                                .padding(end = 12.dp),
                            verticalArrangement = Arrangement.spacedBy(2.dp),
                        ) {
                            Text(
                                text = s("Otomatik Pano Senkronu", "Auto Clipboard Sync"),
                                style = MaterialTheme.typography.titleMedium,
                                color = SenkronColors.CharcoalInk,
                            )
                            Text(
                                text = s(
                                    "Metin ve yeni ekran görüntüleri bağlı bilgisayara otomatik aktarılır.",
                                    "Text and new screenshots are automatically synced to your connected PC.",
                                ),
                                style = MaterialTheme.typography.bodyMedium.copy(fontSize = 12.5.sp),
                                color = SenkronColors.MutedSteel,
                            )
                        }
                        Switch(
                            checked = autoSync,
                            onCheckedChange = onAutoSyncChange,
                            colors = SwitchDefaults.colors(
                                checkedThumbColor = SenkronColors.OnAccentWhite,
                                checkedTrackColor = SenkronColors.BurntTerracotta,
                                uncheckedThumbColor = SenkronColors.PurePaperSurface,
                                uncheckedTrackColor = SenkronColors.FocusedStoneBorder,
                            ),
                        )
                    }
                }
            }

            if (!canDrawOverlays) {
                item(key = "overlay_permission_banner") {
                    Surface(
                        color = SenkronColors.TerracottaWash,
                        shape = RoundedCornerShape(14.dp),
                        border = BorderStroke(1.dp, SenkronColors.TerracottaBorder),
                        modifier = Modifier.fillMaxWidth(),
                    ) {
                        Row(
                            modifier = Modifier
                                .fillMaxWidth()
                                .padding(12.dp),
                            verticalAlignment = Alignment.CenterVertically,
                            horizontalArrangement = Arrangement.SpaceBetween,
                        ) {
                            Column(
                                modifier = Modifier
                                    .weight(1f)
                                    .padding(end = 10.dp),
                                verticalArrangement = Arrangement.spacedBy(2.dp),
                            ) {
                                Text(
                                    text = s(
                                        "Arka Plan Otomatik Pano (Üstte Gösterme)",
                                        "Background Auto Clipboard (Display Over Apps)",
                                    ),
                                    style = MaterialTheme.typography.labelLarge,
                                    color = SenkronColors.CharcoalInk,
                                )
                                Text(
                                    text = s(
                                        "Başka uygulamalarda kopyaladıklarınızın anında PC'ye gitmesi için izin verin; ya da metin seçip 'PC'ye Gönder'i kullanın.",
                                        "Grant permission so items copied in other apps sync to your PC instantly; or select text and use 'Send to PC'.",
                                    ),
                                    style = MaterialTheme.typography.bodyMedium.copy(fontSize = 11.5.sp, lineHeight = 15.sp),
                                    color = SenkronColors.GraphiteBody,
                                )
                            }
                            Surface(
                                onClick = {
                                    runCatching {
                                        context.startActivity(
                                            Intent(
                                                Settings.ACTION_MANAGE_OVERLAY_PERMISSION,
                                                Uri.parse("package:${context.packageName}"),
                                            ),
                                        )
                                    }
                                },
                                color = SenkronColors.BurntTerracotta,
                                shape = RoundedCornerShape(8.dp),
                                modifier = Modifier.heightIn(min = 44.dp),
                            ) {
                                Box(
                                    contentAlignment = Alignment.Center,
                                    modifier = Modifier.padding(horizontal = 12.dp, vertical = 10.dp),
                                ) {
                                    Text(
                                        text = s("İzin Ver", "Allow"),
                                        style = MaterialTheme.typography.labelLarge.copy(fontSize = 12.sp),
                                        color = SenkronColors.OnAccentWhite,
                                    )
                                }
                            }
                        }
                    }
                }
            }

            if (autoSync && !isA11yBound) {
                item(key = "a11y_service_warning_banner") {
                    Surface(
                        color = SenkronColors.TerracottaWash,
                        shape = RoundedCornerShape(14.dp),
                        border = BorderStroke(1.dp, SenkronColors.TerracottaBorder),
                        modifier = Modifier.fillMaxWidth(),
                    ) {
                        Row(
                            modifier = Modifier
                                .fillMaxWidth()
                                .padding(12.dp),
                            verticalAlignment = Alignment.CenterVertically,
                            horizontalArrangement = Arrangement.SpaceBetween,
                        ) {
                            Column(
                                modifier = Modifier
                                    .weight(1f)
                                    .padding(end = 10.dp),
                                verticalArrangement = Arrangement.spacedBy(2.dp),
                            ) {
                                Text(
                                    text = if (isA11yEnabledInSettings) {
                                        s(
                                            "Erişilebilirlik Servisi Durduruldu",
                                            "Accessibility Service Stopped",
                                        )
                                    } else {
                                        s(
                                            "Anlık Arka Plan Pano (Erişilebilirlik)",
                                            "Instant Background Clipboard (Accessibility)",
                                        )
                                    },
                                    style = MaterialTheme.typography.labelLarge,
                                    color = SenkronColors.CharcoalInk,
                                )
                                Text(
                                    text = if (isA11yEnabledInSettings) {
                                        s(
                                            "HyperOS/pil yönetimi arka plan pano servisini durdurdu. Anlık aktarım için Erişilebilirlik ayarından Senkron'u kapatıp tekrar açın ve Son Uygulamalar'da kilitleyin.",
                                            "The system stopped the background clipboard service. Toggle Senkron off and on in Accessibility settings and lock it in Recents for instant sync.",
                                        )
                                    } else {
                                        s(
                                            "Başka uygulamalarda kopyaladıklarınızın anında PC'ye gitmesi için Erişilebilirlik ayarından Senkron'u etkinleştirin.",
                                            "Enable Senkron in Accessibility settings so items copied in other apps sync to your PC instantly.",
                                        )
                                    },
                                    style = MaterialTheme.typography.bodyMedium.copy(fontSize = 11.5.sp, lineHeight = 15.sp),
                                    color = SenkronColors.GraphiteBody,
                                )
                            }
                            Surface(
                                onClick = {
                                    runCatching {
                                        context.startActivity(Intent(Settings.ACTION_ACCESSIBILITY_SETTINGS))
                                    }
                                },
                                color = SenkronColors.BurntTerracotta,
                                shape = RoundedCornerShape(8.dp),
                                modifier = Modifier.heightIn(min = 44.dp),
                            ) {
                                Box(
                                    contentAlignment = Alignment.Center,
                                    modifier = Modifier.padding(horizontal = 12.dp, vertical = 10.dp),
                                ) {
                                    Text(
                                        text = if (isA11yEnabledInSettings) {
                                            s("Ayarları Aç", "Open Settings")
                                        } else {
                                            s("İzin Ver", "Enable")
                                        },
                                        style = MaterialTheme.typography.labelLarge.copy(fontSize = 12.sp),
                                        color = SenkronColors.OnAccentWhite,
                                    )
                                }
                            }
                        }
                    }
                }
            }

            item(key = "quick_push_card") {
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
                        Surface(
                            color = SenkronColors.WarmPaperCanvas,
                            shape = RoundedCornerShape(12.dp),
                            border = BorderStroke(1.dp, SenkronColors.WhisperBorder),
                            modifier = Modifier
                                .fillMaxWidth()
                                .height(88.dp),
                        ) {
                            Box(modifier = Modifier.padding(12.dp)) {
                                if (draftText.isEmpty()) {
                                    Text(
                                        text = s("Metin veya bağlantı yapıştırın...", "Paste text or link..."),
                                        style = MaterialTheme.typography.bodyMedium,
                                        color = SenkronColors.MutedSteel,
                                    )
                                }
                                BasicTextField(
                                    value = draftText,
                                    onValueChange = { draftText = it },
                                    textStyle = MaterialTheme.typography.bodyMedium.copy(
                                        color = SenkronColors.CharcoalInk,
                                    ),
                                    cursorBrush = SolidColor(SenkronColors.BurntTerracotta),
                                    modifier = Modifier.fillMaxSize(),
                                )
                            }
                        }

                        Row(
                            modifier = Modifier.fillMaxWidth(),
                            horizontalArrangement = Arrangement.spacedBy(8.dp),
                            verticalAlignment = Alignment.CenterVertically,
                        ) {
                            OutlinedButton(
                                onClick = {
                                    onReadSystemClipboard()?.let { draftText = it }
                                },
                                border = BorderStroke(1.dp, SenkronColors.WhisperBorder),
                                shape = RoundedCornerShape(10.dp),
                                contentPadding = PaddingValues(horizontal = 10.dp, vertical = 8.dp),
                            ) {
                                Icon(
                                    imageVector = Icons.Outlined.ContentPasteGo,
                                    contentDescription = null,
                                    tint = SenkronColors.CharcoalInk,
                                    modifier = Modifier.size(16.dp),
                                )
                                Spacer(modifier = Modifier.width(5.dp))
                                Text(
                                    text = s("Yapıştır", "Paste"),
                                    style = MaterialTheme.typography.labelLarge.copy(fontSize = 12.sp),
                                    color = SenkronColors.CharcoalInk,
                                )
                            }

                            OutlinedButton(
                                onClick = { imagePicker.launch("image/*") },
                                border = BorderStroke(1.dp, SenkronColors.WhisperBorder),
                                shape = RoundedCornerShape(10.dp),
                                contentPadding = PaddingValues(horizontal = 10.dp, vertical = 8.dp),
                            ) {
                                Icon(
                                    imageVector = Icons.Outlined.Image,
                                    contentDescription = null,
                                    tint = SenkronColors.CharcoalInk,
                                    modifier = Modifier.size(16.dp),
                                )
                                Spacer(modifier = Modifier.width(5.dp))
                                Text(
                                    text = s("Görsel", "Image"),
                                    style = MaterialTheme.typography.labelLarge.copy(fontSize = 12.sp),
                                    color = SenkronColors.CharcoalInk,
                                )
                            }

                            Spacer(modifier = Modifier.weight(1f))

                            Button(
                                onClick = {
                                    if (onPushText(draftText)) {
                                        draftText = ""
                                    }
                                },
                                enabled = draftText.isNotBlank(),
                                colors = ButtonDefaults.buttonColors(
                                    containerColor = SenkronColors.BurntTerracotta,
                                    contentColor = SenkronColors.OnAccentWhite,
                                ),
                                shape = RoundedCornerShape(10.dp),
                                contentPadding = PaddingValues(horizontal = 14.dp, vertical = 8.dp),
                            ) {
                                Text(
                                    text = s("Panoyu Gönder", "Send Clipboard"),
                                    style = MaterialTheme.typography.labelLarge.copy(fontSize = 12.sp),
                                )
                            }
                        }
                    }
                }
            }

            item(key = "filter_header") {
                Column(verticalArrangement = Arrangement.spacedBy(8.dp)) {
                    Row(
                        modifier = Modifier.fillMaxWidth(),
                        horizontalArrangement = Arrangement.SpaceBetween,
                        verticalAlignment = Alignment.CenterVertically,
                    ) {
                        Text(
                            text = s("SON PANO ÖĞELERİ (${items.size})", "RECENT CLIPBOARD ITEMS (${items.size})"),
                            style = MaterialTheme.typography.labelMedium,
                            color = SenkronColors.MutedSteel,
                        )
                        Text(
                            text = s("En fazla 30 öğe", "Up to 30 items"),
                            style = MaterialTheme.typography.labelSmall,
                            color = SenkronColors.MutedSteel,
                        )
                    }
                    Row(
                        modifier = Modifier
                            .fillMaxWidth()
                            .horizontalScroll(rememberScrollState()),
                        horizontalArrangement = Arrangement.spacedBy(8.dp),
                    ) {
                        ClipboardFilterChip(
                            label = s("Tümü (${items.size})", "All (${items.size})"),
                            selected = activeFilter == ClipboardFilter.ALL,
                            onClick = { activeFilter = ClipboardFilter.ALL },
                        )
                        ClipboardFilterChip(
                            label = s(
                                "Sabitlenenler (${items.count { it.pinned }})",
                                "Pinned (${items.count { it.pinned }})",
                            ),
                            selected = activeFilter == ClipboardFilter.PINNED,
                            onClick = { activeFilter = ClipboardFilter.PINNED },
                        )
                        ClipboardFilterChip(
                            label = s("Metin", "Text"),
                            selected = activeFilter == ClipboardFilter.TEXT,
                            onClick = { activeFilter = ClipboardFilter.TEXT },
                        )
                        ClipboardFilterChip(
                            label = s("Bağlantı", "Link"),
                            selected = activeFilter == ClipboardFilter.URL,
                            onClick = { activeFilter = ClipboardFilter.URL },
                        )
                        ClipboardFilterChip(
                            label = s(
                                "Görseller (${items.count { it.kind == ClipboardStore.KIND_IMAGE }})",
                                "Images (${items.count { it.kind == ClipboardStore.KIND_IMAGE }})",
                            ),
                            selected = activeFilter == ClipboardFilter.IMAGE,
                            onClick = { activeFilter = ClipboardFilter.IMAGE },
                        )
                    }
                }
            }

            if (filtered.isEmpty()) {
                item(key = "empty_clip") {
                    Surface(
                        color = SenkronColors.PurePaperSurface,
                        shape = RoundedCornerShape(14.dp),
                        border = BorderStroke(1.dp, SenkronColors.WhisperBorder),
                        modifier = Modifier.fillMaxWidth(),
                    ) {
                        Text(
                            text = s("Henüz paylaşılan pano öğesi yok.", "No shared clipboard items yet."),
                            style = MaterialTheme.typography.bodyMedium.copy(fontSize = 13.sp),
                            color = SenkronColors.MutedSteel,
                            modifier = Modifier.padding(16.dp),
                        )
                    }
                }
            } else {
                items(filtered, key = { it.id }) { item ->
                    ClipboardItemCard(
                        item = item,
                        imageFile = if (item.kind == ClipboardStore.KIND_IMAGE) onGetImageFile(item) else null,
                        isJustCopied = copiedItemId == item.id,
                        onCopy = {
                            onCopyItem(item)
                            copiedItemId = item.id
                        },
                        onSaveImage = {
                            val saved = onSaveImage(item)
                            if (saved != null) {
                                onShowMessage(sNow("Kaydedildi: $saved", "Saved: $saved"))
                            } else {
                                onShowMessage(sNow("Görsel kaydedilemedi", "Could not save image"))
                            }
                        },
                        onTogglePin = { onTogglePin(item.id) },
                        onDelete = { onDeleteItem(item.id) },
                    )
                }
            }
        }
    }
}

@Composable
private fun ClipboardFilterChip(
    label: String,
    selected: Boolean,
    onClick: () -> Unit,
) {
    Surface(
        onClick = onClick,
        color = if (selected) SenkronColors.CharcoalInk else SenkronColors.RecessedStone,
        shape = RoundedCornerShape(9999.dp),
    ) {
        Text(
            text = label,
            style = MaterialTheme.typography.labelLarge,
            color = if (selected) SenkronColors.OnInvertedInk else SenkronColors.GraphiteBody,
            modifier = Modifier.padding(horizontal = 13.dp, vertical = 7.dp),
        )
    }
}

@Composable
private fun ClipboardItemCard(
    item: ClipboardItem,
    imageFile: File?,
    isJustCopied: Boolean,
    onCopy: () -> Unit,
    onSaveImage: () -> Unit,
    onTogglePin: () -> Unit,
    onDelete: () -> Unit,
) {
    val timeText = remember(item.createdAt) {
        SimpleDateFormat("HH:mm", Locale.ROOT).format(Date(item.createdAt))
    }
    val isUrl = item.kind == ClipboardStore.KIND_URL
    val isImage = item.kind == ClipboardStore.KIND_IMAGE
    val bgColor = if (item.pinned) SenkronColors.PinnedFill else SenkronColors.PurePaperSurface
    val borderColor = if (item.pinned) SenkronColors.PinnedBorder else SenkronColors.WhisperBorder

    var thumbnailBitmap by remember(item.id, imageFile?.absolutePath) {
        mutableStateOf<ImageBitmap?>(null)
    }
    LaunchedEffect(item.id, imageFile?.absolutePath) {
        thumbnailBitmap = if (isImage && imageFile != null && imageFile.exists()) {
            withContext(Dispatchers.IO) {
                runCatching {
                    val opts = BitmapFactory.Options().apply { inSampleSize = 1 }
                    BitmapFactory.decodeFile(imageFile.absolutePath, opts)?.asImageBitmap()
                }.getOrNull()
            }
        } else {
            null
        }
    }

    Surface(
        color = bgColor,
        shape = RoundedCornerShape(14.dp),
        border = BorderStroke(1.dp, borderColor),
        modifier = Modifier.fillMaxWidth(),
    ) {
        Column(
            modifier = Modifier.padding(14.dp),
            verticalArrangement = Arrangement.spacedBy(8.dp),
        ) {
            Row(
                modifier = Modifier.fillMaxWidth(),
                horizontalArrangement = Arrangement.SpaceBetween,
                verticalAlignment = Alignment.CenterVertically,
            ) {
                Row(
                    verticalAlignment = Alignment.CenterVertically,
                    horizontalArrangement = Arrangement.spacedBy(8.dp),
                ) {
                    Surface(
                        color = when {
                            isImage -> SenkronColors.TerracottaWash
                            isUrl -> SenkronColors.SlateWash
                            else -> SenkronColors.RecessedStone
                        },
                        shape = RoundedCornerShape(6.dp),
                    ) {
                        Text(
                            text = when {
                                isImage -> s("Görsel", "Image")
                                isUrl -> s("Bağlantı", "Link")
                                else -> s("Metin", "Text")
                            },
                            style = MaterialTheme.typography.labelSmall.copy(fontSize = 10.5.sp),
                            color = when {
                                isImage -> SenkronColors.BurntTerracotta
                                isUrl -> SenkronColors.CharcoalInk
                                else -> SenkronColors.GraphiteBody
                            },
                            modifier = Modifier.padding(horizontal = 7.dp, vertical = 3.dp),
                        )
                    }
                    Text(
                        text = "${item.sourceDeviceName} · $timeText",
                        style = MaterialTheme.typography.labelSmall,
                        color = SenkronColors.MutedSteel,
                    )
                }

                IconButton(
                    onClick = onTogglePin,
                    modifier = Modifier.size(30.dp),
                ) {
                    Icon(
                        imageVector = if (item.pinned) Icons.Rounded.PushPin else Icons.Outlined.PushPin,
                        contentDescription = if (item.pinned) s("Sabitlemeyi kaldır", "Unpin") else s("Sabitle", "Pin"),
                        tint = if (item.pinned) SenkronColors.BurntTerracotta else SenkronColors.MutedSteel,
                        modifier = Modifier.size(16.dp),
                    )
                }
            }

            if (isImage) {
                thumbnailBitmap?.let { bmp ->
                    Image(
                        bitmap = bmp,
                        contentDescription = item.content,
                        contentScale = ContentScale.Crop,
                        modifier = Modifier
                            .fillMaxWidth()
                            .heightIn(min = 120.dp, max = 220.dp)
                            .clip(RoundedCornerShape(10.dp)),
                    )
                }
                val dimText = if (item.imageWidth != null && item.imageHeight != null) {
                    "${item.content} · ${item.imageWidth}×${item.imageHeight}"
                } else {
                    item.content
                }
                Text(
                    text = dimText,
                    style = MaterialTheme.typography.labelSmall,
                    color = SenkronColors.MutedSteel,
                )
            } else {
                Text(
                    text = item.content,
                    fontFamily = if (isUrl) JetBrainsMonoFamily else MaterialTheme.typography.bodyMedium.fontFamily,
                    fontSize = if (isUrl) 12.5.sp else 14.sp,
                    lineHeight = 20.sp,
                    color = if (isUrl) SenkronColors.BurntTerracotta else SenkronColors.CharcoalInk,
                    maxLines = 4,
                    overflow = TextOverflow.Ellipsis,
                )
            }

            Row(
                modifier = Modifier.fillMaxWidth(),
                horizontalArrangement = Arrangement.SpaceBetween,
                verticalAlignment = Alignment.CenterVertically,
            ) {
                Row(horizontalArrangement = Arrangement.spacedBy(8.dp)) {
                    Surface(
                        onClick = onCopy,
                        color = if (isJustCopied) SenkronColors.SyncEmeraldWash else SenkronColors.RecessedStone,
                        shape = RoundedCornerShape(8.dp),
                    ) {
                        Row(
                            modifier = Modifier.padding(horizontal = 10.dp, vertical = 6.dp),
                            verticalAlignment = Alignment.CenterVertically,
                            horizontalArrangement = Arrangement.spacedBy(5.dp),
                        ) {
                            Icon(
                                imageVector = if (isJustCopied) Icons.Rounded.Check else Icons.Outlined.ContentCopy,
                                contentDescription = null,
                                tint = if (isJustCopied) SenkronColors.SyncEmerald else SenkronColors.CharcoalInk,
                                modifier = Modifier.size(14.dp),
                            )
                            Text(
                                text = if (isJustCopied) s("Kopyalandı", "Copied") else s("Panoya Kopyala", "Copy to Clipboard"),
                                style = MaterialTheme.typography.labelLarge.copy(fontSize = 12.sp),
                                color = if (isJustCopied) SenkronColors.SyncEmerald else SenkronColors.CharcoalInk,
                            )
                        }
                    }

                    if (isImage) {
                        Surface(
                            onClick = onSaveImage,
                            color = SenkronColors.RecessedStone,
                            shape = RoundedCornerShape(8.dp),
                        ) {
                            Row(
                                modifier = Modifier.padding(horizontal = 10.dp, vertical = 6.dp),
                                verticalAlignment = Alignment.CenterVertically,
                                horizontalArrangement = Arrangement.spacedBy(5.dp),
                            ) {
                                Icon(
                                    imageVector = Icons.Outlined.Download,
                                    contentDescription = null,
                                    tint = SenkronColors.CharcoalInk,
                                    modifier = Modifier.size(14.dp),
                                )
                                Text(
                                    text = s("Kaydet", "Save"),
                                    style = MaterialTheme.typography.labelLarge.copy(fontSize = 12.sp),
                                    color = SenkronColors.CharcoalInk,
                                )
                            }
                        }
                    }
                }

                IconButton(
                    onClick = onDelete,
                    modifier = Modifier.size(32.dp),
                ) {
                    Icon(
                        imageVector = Icons.Outlined.DeleteOutline,
                        contentDescription = s("Sil", "Delete"),
                        tint = SenkronColors.CrimsonDelete,
                        modifier = Modifier.size(18.dp),
                    )
                }
            }
        }
    }
}
