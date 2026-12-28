package com.motranisoft.samt.feature.timetable

import com.motranisoft.samt.core.CivilDate
import com.motranisoft.samt.core.Core
import com.motranisoft.samt.core.HijriDate
import com.motranisoft.samt.core.PrayerDay
import com.motranisoft.samt.core.mapObjects
import com.motranisoft.samt.core.stringOrNull
import java.time.YearMonth
import java.util.Locale
import org.json.JSONObject

/** The columns of the timetable. */
val TIMETABLE_EVENTS = listOf("Fajr", "Sunrise", "Dhuhr", "Asr", "Maghrib", "Isha")

private const val FRIDAY = 5

/** One day: its times as `HH:mm`, in the order of [TIMETABLE_EVENTS]. */
data class TimetableDay(
    val date: CivilDate,
    val hijri: HijriDate,
    val times: List<String>,
    /** The Dhuhr column holds the fixed time of the Friday prayer. */
    val fixedFriday: Boolean,
) {
    val isFriday get() = date.weekday == FRIDAY
}

/** The month of the active location, under the settings as they are. */
suspend fun Core.timetable(month: YearMonth): List<TimetableDay> {
    val args = JSONObject()
        .put("date", String.format(Locale.ROOT, "%04d-%02d-01", month.year, month.monthValue))
        .put("days", month.lengthOfMonth())
    return array("prayer.times", args).mapObjects { day ->
        val times = day.getJSONObject("times")
        val dhuhr = times.getString("Dhuhr")
        // As on the Today screen, Friday shows the Friday prayer.
        val jumuah = times.stringOrNull("Jumuah")?.takeIf { it != dhuhr }
        TimetableDay(
            date = PrayerDay.date(day.getJSONObject("date")),
            hijri = PrayerDay.hijri(day.getJSONObject("hijri")),
            times = TIMETABLE_EVENTS.map {
                if (it == "Dhuhr" && jumuah != null) jumuah else times.optString(it)
            },
            fixedFriday = jumuah != null,
        )
    }
}

/** "Jumada al-Akhirah – Rajab 1448": the Hijri months a civil month runs over. */
fun hijriSpan(days: List<TimetableDay>, months: Array<String>): String {
    val first = days.first().hijri
    val last = days.last().hijri
    fun name(date: HijriDate) = months[date.month - 1]
    return when {
        first.year != last.year ->
            "${name(first)} ${first.year} – ${name(last)} ${last.year}"
        first.month != last.month -> "${name(first)} – ${name(last)} ${first.year}"
        else -> "${name(first)} ${first.year}"
    }
}
