package com.motranisoft.samt.feature.widget

import com.motranisoft.samt.core.CivilDate
import com.motranisoft.samt.core.HijriDate
import com.motranisoft.samt.core.Moment
import com.motranisoft.samt.core.PrayerDay
import com.motranisoft.samt.core.PrayerRow
import org.junit.Assert.assertEquals
import org.junit.Test

class WidgetModelsTest {
    private val events = listOf("Fajr", "Sunrise", "Dhuhr", "Asr", "Maghrib", "Isha")

    /** The rows are at 100, 200 … 600; the day ends at 1000. */
    private fun day(now: Long, next: Moment?) = PrayerDay(
        locationName = "Kennadsa",
        method = "algeria",
        date = CivilDate(2026, 12, 28, 1),
        hijri = HijriDate(1448, 7, 19),
        isFriday = false,
        isRamadan = false,
        rows = events.mapIndexed { i, event ->
            val at = (i + 1) * 100L
            PrayerRow(Moment(event, "0$i:00", at, false), next?.epochMs == at, at <= now, 0)
        },
        imsak = null,
        midnight = null,
        next = next,
        previous = null,
        computedAtMs = now,
        dayEndsAtMs = 1000,
    )

    private fun moment(event: String, at: Long) = Moment(event, "09:00", at, false)

    @Test
    fun `the five prayers, without sunrise, with the next one marked`() {
        val five = fivePrayers(day(150, moment("Sunrise", 200)))
        assertEquals(listOf("Fajr", "Dhuhr", "Asr", "Maghrib", "Isha"), five.map { it.moment.event })
        assertEquals(listOf("Dhuhr"), five.filter { it.next }.map { it.moment.event })
    }

    @Test
    fun `after Isha the Fajr of tomorrow is marked, with its own time`() {
        val five = fivePrayers(day(700, moment("Fajr", 1100)))
        assertEquals("09:00", five.first().moment.time)
        assertEquals(listOf("Fajr"), five.filter { it.next }.map { it.moment.event })
    }

    @Test
    fun `it is redrawn when the marked prayer begins`() {
        assertEquals(1300L, refreshAt(day(150, moment("Sunrise", 200))))
    }

    @Test
    fun `after Isha it is redrawn when the day ends`() {
        assertEquals(2000L, refreshAt(day(700, moment("Fajr", 1100))))
    }
}
