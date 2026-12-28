package com.motranisoft.samt.theme

import android.content.res.Resources
import android.graphics.Typeface
import android.os.Build
import androidx.annotation.RequiresApi
import androidx.compose.material3.Typography
import androidx.compose.runtime.Composable
import androidx.compose.runtime.remember
import androidx.compose.ui.platform.LocalConfiguration
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.text.TextStyle
import androidx.compose.ui.text.font.Font
import androidx.compose.ui.text.font.FontFamily
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.unit.sp
import com.motranisoft.samt.R
import android.graphics.fonts.Font as PlatformFont
import android.graphics.fonts.FontFamily as PlatformFamily

/** Prayer names and display text. */
val Amiri = FontFamily(
    Font(R.font.amiri_regular, FontWeight.Normal),
    Font(R.font.amiri_bold, FontWeight.Bold),
)

/** The body of the Adhkar. */
val Naskh = FontFamily(
    Font(R.font.noto_naskh_regular, FontWeight.Normal),
    Font(R.font.noto_naskh_bold, FontWeight.Bold),
)

/**
 * Cairo for the interface. It ships as an Arabic file and a Latin file (digits are in the
 * Latin one). From Android 10 both serve one family; before, the file of the interface
 * language leads and the system draws the rest.
 */
@Composable
fun cairo(): FontFamily {
    val resources = LocalContext.current.resources
    val arabic = LocalConfiguration.current.locales[0].language == "ar"
    return remember(arabic) {
        if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.Q) {
            FontFamily(androidx.compose.ui.text.font.Typeface(cairoBoth(resources)))
        } else if (arabic) {
            FontFamily(
                Font(R.font.cairo_arabic_400, FontWeight.Normal),
                Font(R.font.cairo_arabic_600, FontWeight.SemiBold),
                Font(R.font.cairo_arabic_700, FontWeight.Bold),
            )
        } else {
            FontFamily(
                Font(R.font.cairo_latin_400, FontWeight.Normal),
                Font(R.font.cairo_latin_600, FontWeight.SemiBold),
                Font(R.font.cairo_latin_700, FontWeight.Bold),
            )
        }
    }
}

@RequiresApi(Build.VERSION_CODES.Q)
private fun cairoBoth(resources: Resources): Typeface {
    fun family(vararg ids: Int): PlatformFamily {
        val fonts = ids.map { PlatformFont.Builder(resources, it).build() }
        val builder = PlatformFamily.Builder(fonts.first())
        fonts.drop(1).forEach { builder.addFont(it) }
        return builder.build()
    }
    return Typeface.CustomFallbackBuilder(
        family(R.font.cairo_latin_400, R.font.cairo_latin_600, R.font.cairo_latin_700),
    )
        .addCustomFallback(
            family(R.font.cairo_arabic_400, R.font.cairo_arabic_600, R.font.cairo_arabic_700),
        )
        .setSystemFallback("sans-serif")
        .build()
}

/** Arabic starts at 16 sp with generous lines, so dots and vowel marks have room. */
@Composable
fun samtTypography(): Typography {
    val family = cairo()
    fun style(size: Int, line: Int, weight: FontWeight = FontWeight.Normal) =
        TextStyle(fontFamily = family, fontSize = size.sp, lineHeight = line.sp, fontWeight = weight)
    return Typography(
        displayLarge = style(56, 72, FontWeight.Bold),
        displayMedium = style(44, 60, FontWeight.Bold),
        displaySmall = style(36, 52, FontWeight.Bold),
        headlineLarge = style(30, 44, FontWeight.Bold),
        headlineMedium = style(26, 40, FontWeight.Bold),
        headlineSmall = style(22, 34, FontWeight.Bold),
        titleLarge = style(20, 32, FontWeight.Bold),
        titleMedium = style(17, 28, FontWeight.SemiBold),
        titleSmall = style(15, 24, FontWeight.SemiBold),
        bodyLarge = style(16, 28),
        bodyMedium = style(15, 26),
        bodySmall = style(13, 22),
        labelLarge = style(15, 24, FontWeight.SemiBold),
        labelMedium = style(13, 20, FontWeight.SemiBold),
        labelSmall = style(12, 18, FontWeight.SemiBold),
    )
}
