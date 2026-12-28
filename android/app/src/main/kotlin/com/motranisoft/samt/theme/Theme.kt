package com.motranisoft.samt.theme

import androidx.compose.foundation.isSystemInDarkTheme
import androidx.compose.material3.ColorScheme
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.darkColorScheme
import androidx.compose.material3.lightColorScheme
import androidx.compose.runtime.Composable
import androidx.compose.runtime.CompositionLocalProvider
import androidx.compose.runtime.Immutable
import androidx.compose.runtime.staticCompositionLocalOf
import androidx.compose.ui.graphics.Color

/** The colours Material has no role for. */
@Immutable
data class SamtColors(
    val gold: Color,
    /** The countdown and the next prayer. */
    val goldStrong: Color,
    val heroTop: Color,
    val heroMiddle: Color,
    val heroBottom: Color,
    val urgent: Color,
)

val LocalSamtColors = staticCompositionLocalOf { NightColors }

// Night Mosque: quiet gold on deep navy. The tones are the desktop palette.
private val NightColors = SamtColors(
    gold = Color(0xFFC4A35A),
    goldStrong = Color(0xFFE0C989),
    heroTop = Color(0xFF0B1F33),
    heroMiddle = Color(0xFF14324F),
    heroBottom = Color(0xFF1F4D3A),
    urgent = Color(0xFFF29E4C),
)

private val DayColors = SamtColors(
    gold = Color(0xFF7A5C10),
    goldStrong = Color(0xFF6E5210),
    heroTop = Color(0xFFFBF9F3),
    heroMiddle = Color(0xFFEEF0E6),
    heroBottom = Color(0xFFDCE5DA),
    urgent = Color(0xFF8A4100),
)

private fun night(): ColorScheme {
    val navy = Color(0xFF071525)
    val surface = Color(0xFF0D2135)
    val raised = Color(0xFF182B40)
    val ivory = Color(0xFFF4EFE4)
    val muted = Color(0xFFC9C2B3)
    val gold = Color(0xFFC4A35A)
    return darkColorScheme(
        primary = gold,
        onPrimary = navy,
        primaryContainer = Color(0xFF3A3420),
        onPrimaryContainer = Color(0xFFF1DFAE),
        secondary = Color(0xFFE0C989),
        onSecondary = navy,
        secondaryContainer = Color(0xFF2B3550),
        onSecondaryContainer = ivory,
        background = navy,
        onBackground = ivory,
        surface = navy,
        onSurface = ivory,
        surfaceVariant = raised,
        onSurfaceVariant = muted,
        surfaceContainerLowest = navy,
        surfaceContainerLow = surface,
        surfaceContainer = surface,
        surfaceContainerHigh = raised,
        surfaceContainerHighest = raised,
        outline = Color(0xFF8C8674),
        outlineVariant = Color(0xFF3A4350),
        error = Color(0xFFE5806A),
        onError = navy,
    )
}

private fun day(): ColorScheme {
    val page = Color(0xFFF0F4F9)
    val card = Color(0xFFFBF9F3)
    val raised = Color(0xFFEFE8D5)
    val ink = Color(0xFF14202E)
    val muted = Color(0xFF3D4754)
    return lightColorScheme(
        primary = Color(0xFF6E5210),
        onPrimary = Color.White,
        primaryContainer = Color(0xFFF2E3B8),
        onPrimaryContainer = Color(0xFF3F2E02),
        secondary = Color(0xFF2A6B50),
        onSecondary = Color.White,
        secondaryContainer = Color(0xFFEBDDB4),
        onSecondaryContainer = ink,
        background = page,
        onBackground = ink,
        surface = page,
        onSurface = ink,
        surfaceVariant = raised,
        onSurfaceVariant = muted,
        surfaceContainerLowest = Color.White,
        surfaceContainerLow = card,
        surfaceContainer = card,
        surfaceContainerHigh = raised,
        surfaceContainerHighest = raised,
        outline = Color(0xFF6F7682),
        outlineVariant = Color(0xFFC9CDD4),
        error = Color(0xFFA62F1B),
        onError = Color.White,
    )
}

/** `theme` of settings.json: "system" follows the phone, desktop packages count as dark. */
@Composable
fun isDark(theme: String): Boolean = when (theme) {
    "light" -> false
    "system" -> isSystemInDarkTheme()
    else -> true
}

@Composable
fun SamtTheme(dark: Boolean, content: @Composable () -> Unit) {
    CompositionLocalProvider(LocalSamtColors provides if (dark) NightColors else DayColors) {
        MaterialTheme(
            colorScheme = if (dark) night() else day(),
            typography = samtTypography(),
            content = content,
        )
    }
}

object Samt {
    val colors: SamtColors
        @Composable get() = LocalSamtColors.current
}
