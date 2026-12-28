package com.motranisoft.samt.feature.today

import com.motranisoft.samt.core.CivilDate
import com.motranisoft.samt.core.HijriDate
import com.motranisoft.samt.core.Moment
import com.motranisoft.samt.core.PrayerDay
import java.util.Locale
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertTrue
import org.junit.Test

class CountdownTest {
    private val day = PrayerDay(
        locationName = "x",
        method = "algeria",
        date = CivilDate(2026, 12, 28, 1),
        hijri = HijriDate(1448, 7, 18),
        isFriday = false,
        isRamadan = false,
        rows = emptyList(),
        imsak = null,
        midnight = null,
        next = Moment("Dhuhr", "12:50", 5_000_000, false),
        previous = null,
        computedAtMs = 1_000_000,
        dayEndsAtMs = 9_000_000,
    )

    @Test
    fun `the countdown keeps 0-9 under an Arabic locale`() {
        val before = Locale.getDefault()
        Locale.setDefault(Locale.forLanguageTag("ar-EG"))
        try {
            assertEquals("03:05:09", Countdown.format((3 * 3600 + 5 * 60 + 9) * 1000L + 999))
        } finally {
            Locale.setDefault(before)
        }
    }

    @Test
    fun `the countdown is never negative`() {
        assertEquals("00:00:00", Countdown.format(-4_000))
    }

    @Test
    fun `progress stays between 0 and 1`() {
        assertEquals(0.25f, Countdown.progress(0, 100, 25))
        assertEquals(0f, Countdown.progress(50, 100, 10))
        assertEquals(1f, Countdown.progress(50, 100, 200))
        assertEquals(1f, Countdown.progress(100, 100, 100))
    }

    @Test
    fun `the last ten minutes are the final stretch`() {
        assertTrue(Countdown.isFinalStretch(600_000))
        assertFalse(Countdown.isFinalStretch(600_001))
        assertFalse(Countdown.isFinalStretch(0))
    }

    @Test
    fun `the day is asked again at the next prayer, at midnight, and after a clock set back`() {
        assertFalse(Countdown.isStale(day, 4_999_999))
        assertTrue(Countdown.isStale(day, 5_000_000))
        assertTrue(Countdown.isStale(day.copy(next = null), 9_000_000))
        assertTrue(Countdown.isStale(day, 900_000))
    }
}
