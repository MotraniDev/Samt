package com.motranisoft.samt.feature.widget

import com.motranisoft.samt.core.Moment
import com.motranisoft.samt.core.PrayerDay

/** One of the five columns of the prayer widget. */
data class WidgetPrayer(val moment: Moment, val next: Boolean)

/**
 * The five prayers of the day, the coming one marked. After Isha that is tomorrow's Fajr,
 * shown with tomorrow's time.
 */
fun fivePrayers(day: PrayerDay): List<WidgetPrayer> {
    val rows = day.rows.map { it.moment }.filter { it.event != "Sunrise" }
    val upcoming = day.rows.firstOrNull { !it.passed && it.moment.event != "Sunrise" }?.moment
    if (upcoming != null) return rows.map { WidgetPrayer(it, it == upcoming) }
    val tomorrow = day.next
    return rows.map {
        if (tomorrow != null && it.event == tomorrow.event) {
            WidgetPrayer(tomorrow, next = true)
        } else {
            WidgetPrayer(it, next = false)
        }
    }
}

/** When what the widgets show stops being right: the marked prayer begins, or the day ends. */
fun refreshAt(day: PrayerDay): Long {
    val upcoming = day.rows.firstOrNull { !it.passed && it.moment.event != "Sunrise" }
    // A second late, so that the prayer has passed when it is asked for again.
    return minOf(upcoming?.moment?.epochMs ?: day.dayEndsAtMs, day.dayEndsAtMs) + 1_000
}
