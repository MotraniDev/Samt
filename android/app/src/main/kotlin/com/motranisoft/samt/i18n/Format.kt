package com.motranisoft.samt.i18n

import androidx.annotation.StringRes
import androidx.compose.runtime.Composable
import androidx.compose.ui.res.stringArrayResource
import androidx.compose.ui.res.stringResource
import com.motranisoft.samt.R
import com.motranisoft.samt.core.CivilDate
import com.motranisoft.samt.core.HijriDate
import com.motranisoft.samt.core.Moment
import java.util.Locale

/*
 * Numbers never go through a locale: they become strings here, with 0-9, and string
 * resources take them as %s. `just check` refuses %d in resources.
 */

fun Int.latin(): String = String.format(Locale.ROOT, "%d", this)

fun Double.latin(decimals: Int = 4): String =
    String.format(Locale.ROOT, "%.${decimals}f", this).trimEnd('0').trimEnd('.')

/** "+3", "-2", "0". */
fun Int.signed(): String = if (this > 0) "+${latin()}" else latin()

/**
 * Keeps a Latin value (a signed number, coordinates) in its own order inside Arabic text,
 * where "-2" would otherwise be drawn "2-".
 */
fun ltr(value: String): String = "\u2066$value\u2069"

@StringRes
fun prayerNameRes(event: String, isIftar: Boolean = false): Int = when (event) {
    "Fajr" -> R.string.prayer_fajr
    "Sunrise" -> R.string.prayer_sunrise
    "Dhuhr" -> R.string.prayer_dhuhr
    "Asr" -> R.string.prayer_asr
    "Maghrib" -> if (isIftar) R.string.prayer_maghrib_iftar else R.string.prayer_maghrib
    "Isha" -> R.string.prayer_isha
    "Jumuah" -> R.string.prayer_jumuah
    "Imsak" -> R.string.prayer_imsak
    else -> R.string.prayer_midnight
}

@Composable
fun prayerName(moment: Moment): String = stringResource(prayerNameRes(moment.event, moment.isIftar))

@Composable
fun hijriText(date: HijriDate): String = stringResource(
    R.string.date_hijri,
    date.day.latin(),
    stringArrayResource(R.array.hijri_months)[date.month - 1],
    date.year.latin(),
)

@Composable
fun civilText(date: CivilDate): String = stringResource(
    R.string.date_civil,
    stringArrayResource(R.array.weekdays)[date.weekday - 1],
    date.day.latin(),
    stringArrayResource(R.array.civil_months)[date.month - 1],
    date.year.latin(),
)

private val methodNames = mapOf(
    "algeria" to R.string.method_algeria,
    "mwl" to R.string.method_mwl,
    "isna" to R.string.method_isna,
    "egypt" to R.string.method_egypt,
    "umm_al_qura" to R.string.method_umm_al_qura,
    "karachi" to R.string.method_karachi,
    "tunisia" to R.string.method_tunisia,
    "morocco" to R.string.method_morocco,
    "jordan" to R.string.method_jordan,
    "kuwait" to R.string.method_kuwait,
    "qatar" to R.string.method_qatar,
    "dubai" to R.string.method_dubai,
    "gulf" to R.string.method_gulf,
    "turkey" to R.string.method_turkey,
    "france" to R.string.method_france,
    "russia" to R.string.method_russia,
    "portugal" to R.string.method_portugal,
    "singapore" to R.string.method_singapore,
    "jakim" to R.string.method_jakim,
    "kemenag" to R.string.method_kemenag,
    "tehran" to R.string.method_tehran,
    "jafari" to R.string.method_jafari,
)

/** An unknown id calculates as Algeria in `samt-core`, so it is named so. */
@StringRes
fun methodNameRes(id: String): Int = methodNames[id] ?: R.string.method_algeria
