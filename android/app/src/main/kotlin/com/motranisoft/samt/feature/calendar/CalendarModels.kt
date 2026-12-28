package com.motranisoft.samt.feature.calendar

import com.motranisoft.samt.core.CivilDate
import com.motranisoft.samt.core.Core
import com.motranisoft.samt.core.PrayerDay
import com.motranisoft.samt.core.mapObjects
import org.json.JSONObject

data class MonthRef(val year: Int, val month: Int)

/** [national]: from the country's holidays rather than the Islamic observances. */
data class SpecialDay(val id: String, val national: Boolean, val commonlyObserved: Boolean)

/** One day of a Hijri month: [day] in it, [date] on the civil calendar. */
data class MonthDay(val day: Int, val date: CivilDate, val today: Boolean, val special: List<SpecialDay>)

data class HijriMonth(
    val ref: MonthRef,
    val previous: MonthRef,
    val next: MonthRef,
    val days: List<MonthDay>,
)

private fun ref(json: JSONObject) = MonthRef(json.getInt("year"), json.getInt("month"))

/** The month [shown], or the month of [nowMs] when null. */
suspend fun Core.hijriMonth(shown: MonthRef?, nowMs: Long): HijriMonth {
    val args = JSONObject().put("nowMs", nowMs)
    shown?.let { args.put("year", it.year).put("month", it.month) }
    val json = obj("library.month", args)
    return HijriMonth(
        ref = ref(json),
        previous = ref(json.getJSONObject("previous")),
        next = ref(json.getJSONObject("next")),
        days = json.getJSONArray("cells").mapObjects { cell ->
            MonthDay(
                day = cell.getInt("day"),
                date = PrayerDay.date(cell.getJSONObject("date")),
                today = cell.getBoolean("today"),
                special = cell.getJSONArray("special").mapObjects {
                    SpecialDay(
                        id = it.getString("id"),
                        national = it.getString("source") == "country",
                        commonlyObserved = it.getBoolean("commonlyObserved"),
                    )
                },
            )
        },
    )
}

/** Rows of seven, Sunday first as on the desktop; null is a blank cell. */
fun monthWeeks(days: List<MonthDay>): List<List<MonthDay?>> {
    val first = days.firstOrNull() ?: return emptyList()
    // Weekday 7 is Sunday, so it gets no blank before it.
    val cells = List<MonthDay?>(first.date.weekday % 7) { null } + days
    return cells.chunked(7) { week -> week + List(7 - week.size) { null } }
}
