package com.senkron.app.ui.theme

import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Typography
import androidx.compose.material3.lightColorScheme
import androidx.compose.runtime.Composable
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.text.TextStyle
import androidx.compose.ui.text.font.Font
import androidx.compose.ui.text.font.FontFamily
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.unit.sp
import com.senkron.app.R
import com.senkron.app.model.NoteColor

object SenkronColors {
    val WarmPaperCanvas = Color(0xFFF7F6F2)
    val PurePaperSurface = Color(0xFFFFFFFF)
    val RecessedStone = Color(0xFFEFECE5)
    val CharcoalInk = Color(0xFF18181B)
    val GraphiteBody = Color(0xFF3F3F46)
    val MutedSteel = Color(0xFF71717A)
    val WhisperBorder = Color(0xFFE4E2DC)
    val FocusedStoneBorder = Color(0xFFC8C4BA)

    val BurntTerracotta = Color(0xFFC85A32)
    val TerracottaWash = Color(0xFFF9EBE5)
    val OnAccentWhite = Color(0xFFFFFFFF)

    val SyncEmerald = Color(0xFF1E7A55)
    val SyncEmeraldWash = Color(0xFFE7F4EE)
    val SearchingAmber = Color(0xFFA16207)
    val SearchingAmberWash = Color(0xFFFEF3C7)
    val CrimsonDelete = Color(0xFFB91C1C)
    val CrimsonWash = Color(0xFFFEE2E2)

    val SlateWash = Color(0xFFEEF2F6)
    val SlateInk = Color(0xFF2B4C7E)
    val SlateBorder = Color(0x402B4C7E)
}

data class NoteCardPalette(
    val fill: Color,
    val border: Color,
    val swatch: Color,
    val swatchRing: Color,
)

fun NoteColor.toPalette(): NoteCardPalette {
    return when (this) {
        NoteColor.DEFAULT -> NoteCardPalette(
            fill = Color(0xFFFFFFFF),
            border = Color(0xFFE4E2DC),
            swatch = Color(0xFFFFFFFF),
            swatchRing = Color(0xFFC8C4BA),
        )
        NoteColor.SAND -> NoteCardPalette(
            fill = Color(0xFFFBF6EC),
            border = Color(0xFFEAE0CC),
            swatch = Color(0xFFEFE3C8),
            swatchRing = Color(0xFFD5C4A1),
        )
        NoteColor.SAGE -> NoteCardPalette(
            fill = Color(0xFFEEF4EE),
            border = Color(0xFFD4E2D4),
            swatch = Color(0xFFCFE0CF),
            swatchRing = Color(0xFFA8C5A8),
        )
        NoteColor.SLATE -> NoteCardPalette(
            fill = Color(0xFFEEF2F6),
            border = Color(0xFFD5DFEA),
            swatch = Color(0xFFCDD9E6),
            swatchRing = Color(0xFFA7BBD1),
        )
        NoteColor.AMBER -> NoteCardPalette(
            fill = Color(0xFFFDF3DF),
            border = Color(0xFFEFE0BC),
            swatch = Color(0xFFF5DFAA),
            swatchRing = Color(0xFFD9B972),
        )
        NoteColor.ROSE -> NoteCardPalette(
            fill = Color(0xFFFBF0F0),
            border = Color(0xFFECD5D5),
            swatch = Color(0xFFEFCBCB),
            swatchRing = Color(0xFFD4A0A0),
        )
    }
}

val SpaceGroteskFamily = FontFamily(
    Font(R.font.space_grotesk_medium, FontWeight.Medium),
    Font(R.font.space_grotesk_bold, FontWeight.Bold),
)

val PlusJakartaSansFamily = FontFamily(
    Font(R.font.plus_jakarta_sans_regular, FontWeight.Normal),
    Font(R.font.plus_jakarta_sans_medium, FontWeight.Medium),
    Font(R.font.plus_jakarta_sans_semibold, FontWeight.SemiBold),
)

val JetBrainsMonoFamily = FontFamily(
    Font(R.font.jetbrains_mono_regular, FontWeight.Normal),
    Font(R.font.jetbrains_mono_medium, FontWeight.Medium),
)

private val SenkronTypography = Typography(
    headlineSmall = TextStyle(
        fontFamily = SpaceGroteskFamily,
        fontWeight = FontWeight.Bold,
        fontSize = 20.sp,
        lineHeight = 24.sp,
        letterSpacing = (-0.5).sp,
    ),
    titleLarge = TextStyle(
        fontFamily = SpaceGroteskFamily,
        fontWeight = FontWeight.Bold,
        fontSize = 22.sp,
        lineHeight = 28.sp,
        letterSpacing = (-0.4).sp,
    ),
    titleMedium = TextStyle(
        fontFamily = SpaceGroteskFamily,
        fontWeight = FontWeight.Medium,
        fontSize = 15.sp,
        lineHeight = 20.sp,
        letterSpacing = (-0.2).sp,
    ),
    labelMedium = TextStyle(
        fontFamily = SpaceGroteskFamily,
        fontWeight = FontWeight.Medium,
        fontSize = 12.sp,
        lineHeight = 16.sp,
        letterSpacing = 0.7.sp,
    ),
    bodyMedium = TextStyle(
        fontFamily = PlusJakartaSansFamily,
        fontWeight = FontWeight.Normal,
        fontSize = 14.sp,
        lineHeight = 21.sp,
    ),
    bodyLarge = TextStyle(
        fontFamily = PlusJakartaSansFamily,
        fontWeight = FontWeight.Normal,
        fontSize = 15.sp,
        lineHeight = 24.sp,
    ),
    labelLarge = TextStyle(
        fontFamily = PlusJakartaSansFamily,
        fontWeight = FontWeight.SemiBold,
        fontSize = 13.sp,
        lineHeight = 16.sp,
    ),
    labelSmall = TextStyle(
        fontFamily = JetBrainsMonoFamily,
        fontWeight = FontWeight.Medium,
        fontSize = 11.5.sp,
        lineHeight = 15.sp,
    ),
)

private val SenkronLightScheme = lightColorScheme(
    primary = SenkronColors.BurntTerracotta,
    onPrimary = SenkronColors.OnAccentWhite,
    primaryContainer = SenkronColors.TerracottaWash,
    onPrimaryContainer = SenkronColors.BurntTerracotta,
    secondary = SenkronColors.CharcoalInk,
    onSecondary = SenkronColors.OnAccentWhite,
    background = SenkronColors.WarmPaperCanvas,
    onBackground = SenkronColors.CharcoalInk,
    surface = SenkronColors.PurePaperSurface,
    onSurface = SenkronColors.CharcoalInk,
    surfaceVariant = SenkronColors.RecessedStone,
    onSurfaceVariant = SenkronColors.MutedSteel,
    outline = SenkronColors.WhisperBorder,
    error = SenkronColors.CrimsonDelete,
    onError = SenkronColors.OnAccentWhite,
)

@Composable
fun SenkronTheme(content: @Composable () -> Unit) {
    MaterialTheme(
        colorScheme = SenkronLightScheme,
        typography = SenkronTypography,
        content = content,
    )
}
