package com.senkron.app.ui.theme

import android.content.Context
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Typography
import androidx.compose.material3.darkColorScheme
import androidx.compose.material3.lightColorScheme
import androidx.compose.runtime.Composable
import androidx.compose.runtime.CompositionLocalProvider
import androidx.compose.runtime.ReadOnlyComposable
import androidx.compose.runtime.staticCompositionLocalOf
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.text.TextStyle
import androidx.compose.ui.text.font.Font
import androidx.compose.ui.text.font.FontFamily
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.unit.sp
import com.senkron.app.R
import com.senkron.app.model.NoteColor
import kotlinx.coroutines.flow.MutableStateFlow
import kotlinx.coroutines.flow.StateFlow
import kotlinx.coroutines.flow.asStateFlow
import java.util.Locale

enum class AppThemeMode(val code: String) {
    DARK("dark"),
    LIGHT("light"),
    ;

    fun toggled(): AppThemeMode = if (this == DARK) LIGHT else DARK

    companion object {
        fun fromCode(raw: String?): AppThemeMode? = when (raw?.trim()?.lowercase(Locale.ROOT)) {
            "dark", "night" -> DARK
            "light", "day" -> LIGHT
            else -> null
        }
    }
}

object AppTheme {
    private const val PREFS_NAME = "senkron_theme_prefs"
    private const val KEY_THEME = "app_theme"

    private val _mode = MutableStateFlow(AppThemeMode.DARK)
    val mode: StateFlow<AppThemeMode> = _mode.asStateFlow()

    val current: AppThemeMode
        get() = _mode.value

    fun init(context: Context, overrideCode: String? = null) {
        val prefs = context.applicationContext.getSharedPreferences(PREFS_NAME, Context.MODE_PRIVATE)
        val override = AppThemeMode.fromCode(overrideCode)
        if (override != null) {
            _mode.value = override
            prefs.edit().putString(KEY_THEME, override.code).apply()
            return
        }
        val saved = AppThemeMode.fromCode(prefs.getString(KEY_THEME, null))
        _mode.value = saved ?: AppThemeMode.DARK
    }

    fun setMode(context: Context, mode: AppThemeMode) {
        _mode.value = mode
        val prefs = context.applicationContext.getSharedPreferences(PREFS_NAME, Context.MODE_PRIVATE)
        prefs.edit().putString(KEY_THEME, mode.code).apply()
    }

    fun toggle(context: Context) {
        setMode(context, _mode.value.toggled())
    }
}

data class SenkronPalette(
    val isDark: Boolean,
    val warmPaperCanvas: Color,
    val purePaperSurface: Color,
    val subtlePaperSurface: Color,
    val recessedStone: Color,
    val charcoalInk: Color,
    val graphiteBody: Color,
    val mutedSteel: Color,
    val whisperBorder: Color,
    val focusedStoneBorder: Color,

    val burntTerracotta: Color,
    val terracottaWash: Color,
    val terracottaBorder: Color,
    val onAccentWhite: Color,
    val onInvertedInk: Color,

    val syncEmerald: Color,
    val syncEmeraldWash: Color,
    val syncEmeraldBorder: Color,
    val searchingAmber: Color,
    val searchingAmberWash: Color,
    val searchingAmberBorder: Color,
    val crimsonDelete: Color,
    val crimsonWash: Color,

    val slateWash: Color,
    val slateInk: Color,
    val slateBorder: Color,

    val pinnedFill: Color,
    val pinnedBorder: Color,
    val videoCanvas: Color,
    val modalScrim: Color,
)

val DarkSenkronPalette = SenkronPalette(
    isDark = true,
    warmPaperCanvas = Color(0xFF121214),
    purePaperSurface = Color(0xFF1B1B1F),
    subtlePaperSurface = Color(0xFF161619),
    recessedStone = Color(0xFF242429),
    charcoalInk = Color(0xFFF4F3EF),
    graphiteBody = Color(0xFFC9C7C0),
    mutedSteel = Color(0xFF94928B),
    whisperBorder = Color(0xFF2C2C32),
    focusedStoneBorder = Color(0xFF43434C),

    burntTerracotta = Color(0xFFDF6D44),
    terracottaWash = Color(0xFF2E1E19),
    terracottaBorder = Color(0xFF5A372B),
    onAccentWhite = Color(0xFFFFFFFF),
    onInvertedInk = Color(0xFF121214),

    syncEmerald = Color(0xFF34C38F),
    syncEmeraldWash = Color(0xFF142A22),
    syncEmeraldBorder = Color(0xFF22503E),
    searchingAmber = Color(0xFFE5A93C),
    searchingAmberWash = Color(0xFF2B2314),
    searchingAmberBorder = Color(0xFF564320),
    crimsonDelete = Color(0xFFF06464),
    crimsonWash = Color(0xFF2E1719),

    slateWash = Color(0xFF182332),
    slateInk = Color(0xFF86B3E8),
    slateBorder = Color(0x4D86B3E8),

    pinnedFill = Color(0xFF242018),
    pinnedBorder = Color(0xFF463B27),
    videoCanvas = Color(0xFF0B0B0D),
    modalScrim = Color(0x99000000),
)

val LightSenkronPalette = SenkronPalette(
    isDark = false,
    warmPaperCanvas = Color(0xFFF7F6F2),
    purePaperSurface = Color(0xFFFFFFFF),
    subtlePaperSurface = Color(0xFFFAF9F6),
    recessedStone = Color(0xFFEFECE5),
    charcoalInk = Color(0xFF18181B),
    graphiteBody = Color(0xFF3F3F46),
    mutedSteel = Color(0xFF71717A),
    whisperBorder = Color(0xFFE4E2DC),
    focusedStoneBorder = Color(0xFFC8C4BA),

    burntTerracotta = Color(0xFFC85A32),
    terracottaWash = Color(0xFFF9EBE5),
    terracottaBorder = Color(0xFFE7C4B6),
    onAccentWhite = Color(0xFFFFFFFF),
    onInvertedInk = Color(0xFFFFFFFF),

    syncEmerald = Color(0xFF1E7A55),
    syncEmeraldWash = Color(0xFFE7F4EE),
    syncEmeraldBorder = Color(0xFFBBE2D0),
    searchingAmber = Color(0xFFA16207),
    searchingAmberWash = Color(0xFFFEF3C7),
    searchingAmberBorder = Color(0xFFF3DFA2),
    crimsonDelete = Color(0xFFB91C1C),
    crimsonWash = Color(0xFFFEE2E2),

    slateWash = Color(0xFFEEF2F6),
    slateInk = Color(0xFF2B4C7E),
    slateBorder = Color(0x402B4C7E),

    pinnedFill = Color(0xFFFBF6EC),
    pinnedBorder = Color(0xFFEAE0CC),
    videoCanvas = Color(0xFF18181B),
    modalScrim = Color(0x6618181B),
)

val LocalSenkronPalette = staticCompositionLocalOf { DarkSenkronPalette }

object SenkronColors {
    val WarmPaperCanvas: Color
        @Composable @ReadOnlyComposable get() = LocalSenkronPalette.current.warmPaperCanvas
    val PurePaperSurface: Color
        @Composable @ReadOnlyComposable get() = LocalSenkronPalette.current.purePaperSurface
    val SubtlePaperSurface: Color
        @Composable @ReadOnlyComposable get() = LocalSenkronPalette.current.subtlePaperSurface
    val RecessedStone: Color
        @Composable @ReadOnlyComposable get() = LocalSenkronPalette.current.recessedStone
    val CharcoalInk: Color
        @Composable @ReadOnlyComposable get() = LocalSenkronPalette.current.charcoalInk
    val GraphiteBody: Color
        @Composable @ReadOnlyComposable get() = LocalSenkronPalette.current.graphiteBody
    val MutedSteel: Color
        @Composable @ReadOnlyComposable get() = LocalSenkronPalette.current.mutedSteel
    val WhisperBorder: Color
        @Composable @ReadOnlyComposable get() = LocalSenkronPalette.current.whisperBorder
    val FocusedStoneBorder: Color
        @Composable @ReadOnlyComposable get() = LocalSenkronPalette.current.focusedStoneBorder

    val BurntTerracotta: Color
        @Composable @ReadOnlyComposable get() = LocalSenkronPalette.current.burntTerracotta
    val TerracottaWash: Color
        @Composable @ReadOnlyComposable get() = LocalSenkronPalette.current.terracottaWash
    val TerracottaBorder: Color
        @Composable @ReadOnlyComposable get() = LocalSenkronPalette.current.terracottaBorder
    val OnAccentWhite: Color
        @Composable @ReadOnlyComposable get() = LocalSenkronPalette.current.onAccentWhite
    val OnInvertedInk: Color
        @Composable @ReadOnlyComposable get() = LocalSenkronPalette.current.onInvertedInk

    val SyncEmerald: Color
        @Composable @ReadOnlyComposable get() = LocalSenkronPalette.current.syncEmerald
    val SyncEmeraldWash: Color
        @Composable @ReadOnlyComposable get() = LocalSenkronPalette.current.syncEmeraldWash
    val SyncEmeraldBorder: Color
        @Composable @ReadOnlyComposable get() = LocalSenkronPalette.current.syncEmeraldBorder
    val SearchingAmber: Color
        @Composable @ReadOnlyComposable get() = LocalSenkronPalette.current.searchingAmber
    val SearchingAmberWash: Color
        @Composable @ReadOnlyComposable get() = LocalSenkronPalette.current.searchingAmberWash
    val SearchingAmberBorder: Color
        @Composable @ReadOnlyComposable get() = LocalSenkronPalette.current.searchingAmberBorder
    val CrimsonDelete: Color
        @Composable @ReadOnlyComposable get() = LocalSenkronPalette.current.crimsonDelete
    val CrimsonWash: Color
        @Composable @ReadOnlyComposable get() = LocalSenkronPalette.current.crimsonWash

    val SlateWash: Color
        @Composable @ReadOnlyComposable get() = LocalSenkronPalette.current.slateWash
    val SlateInk: Color
        @Composable @ReadOnlyComposable get() = LocalSenkronPalette.current.slateInk
    val SlateBorder: Color
        @Composable @ReadOnlyComposable get() = LocalSenkronPalette.current.slateBorder

    val PinnedFill: Color
        @Composable @ReadOnlyComposable get() = LocalSenkronPalette.current.pinnedFill
    val PinnedBorder: Color
        @Composable @ReadOnlyComposable get() = LocalSenkronPalette.current.pinnedBorder
    val VideoCanvas: Color
        @Composable @ReadOnlyComposable get() = LocalSenkronPalette.current.videoCanvas
    val ModalScrim: Color
        @Composable @ReadOnlyComposable get() = LocalSenkronPalette.current.modalScrim
}

data class NoteCardPalette(
    val fill: Color,
    val border: Color,
    val swatch: Color,
    val swatchRing: Color,
)

@Composable
@ReadOnlyComposable
fun NoteColor.toPalette(): NoteCardPalette = toPalette(LocalSenkronPalette.current.isDark)

fun NoteColor.toPalette(isDark: Boolean): NoteCardPalette {
    if (isDark) {
        return when (this) {
            NoteColor.DEFAULT -> NoteCardPalette(
                fill = Color(0xFF1B1B1F),
                border = Color(0xFF2C2C32),
                swatch = Color(0xFF2C2C32),
                swatchRing = Color(0xFF52525B),
            )
            NoteColor.SAND -> NoteCardPalette(
                fill = Color(0xFF242019),
                border = Color(0xFF423828),
                swatch = Color(0xFF5E4E34),
                swatchRing = Color(0xFF8C754F),
            )
            NoteColor.SAGE -> NoteCardPalette(
                fill = Color(0xFF18231D),
                border = Color(0xFF2B4034),
                swatch = Color(0xFF3B5E4A),
                swatchRing = Color(0xFF5D8E72),
            )
            NoteColor.SLATE -> NoteCardPalette(
                fill = Color(0xFF18202A),
                border = Color(0xFF2B3B4E),
                swatch = Color(0xFF3C5675),
                swatchRing = Color(0xFF6287B3),
            )
            NoteColor.AMBER -> NoteCardPalette(
                fill = Color(0xFF272014),
                border = Color(0xFF4A3A1E),
                swatch = Color(0xFF6B5226),
                swatchRing = Color(0xFFA17C3B),
            )
            NoteColor.ROSE -> NoteCardPalette(
                fill = Color(0xFF271A1C),
                border = Color(0xFF4A2D32),
                swatch = Color(0xFF6D3D45),
                swatchRing = Color(0xFFA35E69),
            )
        }
    }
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

private val SenkronDarkScheme = darkColorScheme(
    primary = DarkSenkronPalette.burntTerracotta,
    onPrimary = DarkSenkronPalette.onAccentWhite,
    primaryContainer = DarkSenkronPalette.terracottaWash,
    onPrimaryContainer = DarkSenkronPalette.burntTerracotta,
    secondary = DarkSenkronPalette.charcoalInk,
    onSecondary = DarkSenkronPalette.onInvertedInk,
    background = DarkSenkronPalette.warmPaperCanvas,
    onBackground = DarkSenkronPalette.charcoalInk,
    surface = DarkSenkronPalette.purePaperSurface,
    onSurface = DarkSenkronPalette.charcoalInk,
    surfaceVariant = DarkSenkronPalette.recessedStone,
    onSurfaceVariant = DarkSenkronPalette.mutedSteel,
    outline = DarkSenkronPalette.whisperBorder,
    error = DarkSenkronPalette.crimsonDelete,
    onError = DarkSenkronPalette.onAccentWhite,
)

private val SenkronLightScheme = lightColorScheme(
    primary = LightSenkronPalette.burntTerracotta,
    onPrimary = LightSenkronPalette.onAccentWhite,
    primaryContainer = LightSenkronPalette.terracottaWash,
    onPrimaryContainer = LightSenkronPalette.burntTerracotta,
    secondary = LightSenkronPalette.charcoalInk,
    onSecondary = LightSenkronPalette.onInvertedInk,
    background = LightSenkronPalette.warmPaperCanvas,
    onBackground = LightSenkronPalette.charcoalInk,
    surface = LightSenkronPalette.purePaperSurface,
    onSurface = LightSenkronPalette.charcoalInk,
    surfaceVariant = LightSenkronPalette.recessedStone,
    onSurfaceVariant = LightSenkronPalette.mutedSteel,
    outline = LightSenkronPalette.whisperBorder,
    error = LightSenkronPalette.crimsonDelete,
    onError = LightSenkronPalette.onAccentWhite,
)

@Composable
fun SenkronTheme(
    darkTheme: Boolean = true,
    content: @Composable () -> Unit,
) {
    val palette = if (darkTheme) DarkSenkronPalette else LightSenkronPalette
    val colorScheme = if (darkTheme) SenkronDarkScheme else SenkronLightScheme
    CompositionLocalProvider(LocalSenkronPalette provides palette) {
        MaterialTheme(
            colorScheme = colorScheme,
            typography = SenkronTypography,
            content = content,
        )
    }
}
