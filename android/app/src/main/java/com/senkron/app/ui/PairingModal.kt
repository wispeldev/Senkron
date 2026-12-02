package com.senkron.app.ui

import android.os.SystemClock
import androidx.compose.foundation.BorderStroke
import androidx.compose.foundation.background
import androidx.compose.foundation.clickable
import androidx.compose.foundation.interaction.MutableInteractionSource
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.navigationBarsPadding
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.outlined.VerifiedUser
import androidx.compose.material.icons.rounded.Computer
import androidx.compose.material3.ButtonDefaults
import androidx.compose.material3.Icon
import androidx.compose.material3.LinearProgressIndicator
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.OutlinedButton
import androidx.compose.material3.Surface
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableLongStateOf
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.style.TextAlign
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import com.senkron.app.sync.ActivePairChallenge
import com.senkron.app.sync.ConnectionPath
import com.senkron.app.ui.theme.JetBrainsMonoFamily
import com.senkron.app.ui.theme.SenkronColors
import kotlinx.coroutines.delay

private val MAC_ADDRESS_REGEX = Regex("^([0-9A-Fa-f]{2}[:-]){5}[0-9A-Fa-f]{2}$")

private fun isMacLike(value: String?): Boolean {
    val cleaned = value?.trim()?.removePrefix("bt://")?.removePrefix("BT://") ?: return false
    return MAC_ADDRESS_REGEX.matches(cleaned)
}

@Composable
fun PairingApprovalModal(
    challenge: ActivePairChallenge,
    peerIp: String?,
    connectionPath: ConnectionPath = ConnectionPath.LAN,
    btConnecting: Boolean = false,
    onSelectNumber: (Int) -> Unit,
    onCancel: () -> Unit,
) {
    val isBluetoothPairing = connectionPath == ConnectionPath.BLUETOOTH ||
        btConnecting ||
        isMacLike(peerIp)
    val isUsbPairing = !isBluetoothPairing && connectionPath == ConnectionPath.USB
    val isP2pPairing = !isBluetoothPairing && connectionPath == ConnectionPath.P2P
    val verificationSubtitle = when {
        isBluetoothPairing -> s("Bluetooth doğrulaması", "Bluetooth verification")
        isUsbPairing -> s("USB kablolu doğrulaması", "USB wired verification")
        isP2pPairing -> s("Uzaktan P2P doğrulaması", "Remote P2P verification")
        else -> s("Yerel Wi-Fi doğrulaması", "Local Wi-Fi verification")
    }
    var nowElapsed by remember(challenge.challengeId) {
        mutableLongStateOf(SystemClock.elapsedRealtime())
    }
    var selectedNumber by remember(challenge.challengeId) {
        mutableStateOf<Int?>(null)
    }

    LaunchedEffect(challenge.challengeId) {
        while (true) {
            nowElapsed = SystemClock.elapsedRealtime()
            delay(250L)
        }
    }

    val remainingSecs = challenge.remainingSeconds(nowElapsed)
    val progress = challenge.progressFraction(nowElapsed)
    val countdownText = ActivePairChallenge.formatCountdown(remainingSecs)

    Box(
        modifier = Modifier
            .fillMaxSize()
            .background(SenkronColors.ModalScrim)
            .clickable(
                interactionSource = remember { MutableInteractionSource() },
                indication = null,
                onClick = {},
            ),
        contentAlignment = Alignment.BottomCenter,
    ) {
        Surface(
            color = SenkronColors.PurePaperSurface,
            shape = RoundedCornerShape(topStart = 24.dp, topEnd = 24.dp),
            border = BorderStroke(1.dp, SenkronColors.WhisperBorder),
            shadowElevation = 12.dp,
            modifier = Modifier
                .fillMaxWidth()
                .navigationBarsPadding(),
        ) {
            Column(
                modifier = Modifier
                    .fillMaxWidth()
                    .padding(horizontal = 20.dp, vertical = 16.dp),
                verticalArrangement = Arrangement.spacedBy(16.dp),
            ) {
                Box(
                    modifier = Modifier
                        .width(40.dp)
                        .height(4.dp)
                        .clip(CircleShape)
                        .background(SenkronColors.FocusedStoneBorder)
                        .align(Alignment.CenterHorizontally),
                )

                Row(
                    modifier = Modifier.fillMaxWidth(),
                    verticalAlignment = Alignment.CenterVertically,
                    horizontalArrangement = Arrangement.spacedBy(12.dp),
                ) {
                    Surface(
                        color = SenkronColors.TerracottaWash,
                        shape = CircleShape,
                    ) {
                        Box(
                            modifier = Modifier.size(40.dp),
                            contentAlignment = Alignment.Center,
                        ) {
                            Icon(
                                imageVector = Icons.Outlined.VerifiedUser,
                                contentDescription = null,
                                tint = SenkronColors.BurntTerracotta,
                                modifier = Modifier.size(20.dp),
                            )
                        }
                    }
                    Column {
                        Text(
                            text = s("Güvenli Eşleşme", "Secure Pairing"),
                            style = MaterialTheme.typography.titleLarge.copy(
                                fontSize = 18.sp,
                                fontWeight = FontWeight.Bold,
                            ),
                            color = SenkronColors.CharcoalInk,
                        )
                        Text(
                            text = verificationSubtitle,
                            style = MaterialTheme.typography.bodyMedium.copy(fontSize = 12.5.sp),
                            color = SenkronColors.MutedSteel,
                        )
                    }
                }

                // Desktop Peer Identity Card
                Surface(
                    color = SenkronColors.RecessedStone,
                    shape = RoundedCornerShape(14.dp),
                    border = BorderStroke(1.dp, SenkronColors.WhisperBorder),
                    modifier = Modifier.fillMaxWidth(),
                ) {
                    Row(
                        modifier = Modifier.padding(horizontal = 14.dp, vertical = 12.dp),
                        verticalAlignment = Alignment.CenterVertically,
                        horizontalArrangement = Arrangement.spacedBy(12.dp),
                    ) {
                        Surface(
                            color = SenkronColors.PurePaperSurface,
                            shape = RoundedCornerShape(10.dp),
                            border = BorderStroke(1.dp, SenkronColors.WhisperBorder),
                        ) {
                            Box(
                                modifier = Modifier.size(38.dp),
                                contentAlignment = Alignment.Center,
                            ) {
                                Icon(
                                    imageVector = Icons.Rounded.Computer,
                                    contentDescription = null,
                                    tint = SenkronColors.CharcoalInk,
                                    modifier = Modifier.size(20.dp),
                                )
                            }
                        }
                        Column {
                            Text(
                                text = challenge.deviceName,
                                style = MaterialTheme.typography.titleMedium,
                                color = SenkronColors.CharcoalInk,
                            )
                            val btDeviceSuffix = s(" · Bluetooth Cihazı", " · Bluetooth Device")
                            val usbWiredSuffix = s(" · USB Kablolu", " · USB Wired")
                            Text(
                                text = buildString {
                                    append(if (challenge.platform == "windows") "Windows" else challenge.platform)
                                    when {
                                        isBluetoothPairing -> append(btDeviceSuffix)
                                        isUsbPairing -> append(usbWiredSuffix)
                                        !peerIp.isNullOrBlank() && !isMacLike(peerIp) -> {
                                            append(" · ")
                                            append(peerIp)
                                        }
                                    }
                                },
                                style = MaterialTheme.typography.labelSmall,
                                color = SenkronColors.MutedSteel,
                            )
                        }
                    }
                }

                Column(
                    modifier = Modifier.fillMaxWidth(),
                    horizontalAlignment = Alignment.CenterHorizontally,
                    verticalArrangement = Arrangement.spacedBy(4.dp),
                ) {
                    Text(
                        text = s("Bilgisayar ekranındaki sayıyı seçin", "Select the number shown on your computer"),
                        style = MaterialTheme.typography.titleMedium.copy(fontSize = 16.sp),
                        color = SenkronColors.CharcoalInk,
                        textAlign = TextAlign.Center,
                    )
                    Text(
                        text = s(
                            "Onaylandıktan sonra bu cihaz kalıcı olarak güvenilir sayılır.",
                            "Once approved, this device will be permanently trusted.",
                        ),
                        style = MaterialTheme.typography.bodyMedium.copy(fontSize = 13.sp),
                        color = SenkronColors.MutedSteel,
                        textAlign = TextAlign.Center,
                    )
                }

                // Three neutral equal-weight 2-digit number buttons (>= 64dp touch height)
                Row(
                    modifier = Modifier.fillMaxWidth(),
                    horizontalArrangement = Arrangement.spacedBy(12.dp),
                ) {
                    challenge.options.take(3).forEach { option ->
                        val isChosen = selectedNumber == option
                        Surface(
                            onClick = {
                                if (!challenge.submitting) {
                                    selectedNumber = option
                                    onSelectNumber(option)
                                }
                            },
                            enabled = !challenge.submitting,
                            color = if (isChosen) SenkronColors.TerracottaWash else SenkronColors.SubtlePaperSurface,
                            shape = RoundedCornerShape(16.dp),
                            border = BorderStroke(
                                width = if (isChosen) 2.dp else 1.5.dp,
                                color = if (isChosen) SenkronColors.BurntTerracotta else SenkronColors.FocusedStoneBorder,
                            ),
                            modifier = Modifier
                                .weight(1f)
                                .height(68.dp),
                        ) {
                            Box(contentAlignment = Alignment.Center) {
                                Text(
                                    text = option.toString(),
                                    fontFamily = JetBrainsMonoFamily,
                                    fontWeight = FontWeight.Bold,
                                    fontSize = 28.sp,
                                    color = if (isChosen) SenkronColors.BurntTerracotta else SenkronColors.CharcoalInk,
                                )
                            }
                        }
                    }
                }

                // Live 03:00 countdown progress bar + timer
                Column(verticalArrangement = Arrangement.spacedBy(6.dp)) {
                    LinearProgressIndicator(
                        progress = { progress },
                        color = SenkronColors.BurntTerracotta,
                        trackColor = SenkronColors.WhisperBorder,
                        modifier = Modifier
                            .fillMaxWidth()
                            .height(4.dp)
                            .clip(RoundedCornerShape(9999.dp)),
                    )
                    Row(
                        modifier = Modifier.fillMaxWidth(),
                        horizontalArrangement = Arrangement.SpaceBetween,
                        verticalAlignment = Alignment.CenterVertically,
                    ) {
                        Text(
                            text = if (challenge.submitting) {
                                s("Doğrulanıyor...", "Verifying...")
                            } else {
                                s("Onay süresi", "Approval window")
                            },
                            style = MaterialTheme.typography.bodyMedium.copy(fontSize = 12.sp),
                            color = SenkronColors.MutedSteel,
                        )
                        Text(
                            text = s("Kalan süre: $countdownText", "Time left: $countdownText"),
                            style = MaterialTheme.typography.labelSmall.copy(fontSize = 12.sp),
                            color = SenkronColors.CharcoalInk,
                        )
                    }
                }

                OutlinedButton(
                    onClick = onCancel,
                    border = BorderStroke(1.dp, SenkronColors.WhisperBorder),
                    colors = ButtonDefaults.outlinedButtonColors(
                        containerColor = SenkronColors.PurePaperSurface,
                        contentColor = SenkronColors.CrimsonDelete,
                    ),
                    shape = RoundedCornerShape(12.dp),
                    modifier = Modifier
                        .fillMaxWidth()
                        .height(48.dp),
                ) {
                    Text(
                        text = s("İptal Et", "Cancel"),
                        style = MaterialTheme.typography.labelLarge,
                    )
                }

                Spacer(modifier = Modifier.height(4.dp))
            }
        }
    }
}
