package com.motranisoft.samt.feature.calendar

import com.motranisoft.samt.core.CivilDate
import com.motranisoft.samt.core.Core
import kotlinx.coroutines.runBlocking
import org.junit.Assert.assertEquals
import org.junit.Assert.assertNull
import org.junit.Assert.assertTrue
import org.junit.Rule
import org.junit.Test
import org.junit.rules.TemporaryFolder
import java.time.OffsetDateTime

class CalendarTest {
    @get:Rule
    val folder = TemporaryFolder()

    private val core by lazy { Core(folder.root.resolve("settings.json").absolutePath) }

    private fun day(number: Int, weekday: Int) =
        MonthDay(number, CivilDate(2024, 1, number, weekday), today = false, special = emptyList())

    @Test
    fun `weeks start on Sunday and are filled with blanks`() {
        // The first day is a Thursday, as 11 January 2024 was.
        val weeks = monthWeeks((1..5).map { day(it, (3 + it - 1) % 7 + 1) })
        assertEquals(2, weeks.size)
        assertEquals(listOf(null, null, null, null, 1, 2, 3), weeks[0].map { it?.day })
        assertEquals(listOf(4, 5, null, null, null, null, null), weeks[1].map { it?.day })
    }

    @Test
    fun `a month starting on Sunday has no leading blank`() {
        assertEquals(1, monthWeeks(listOf(day(1, 7)))[0][0]?.day)
    }

    @Test
    fun `a month is read from the bridge`() = runBlocking {
        val now = OffsetDateTime.parse("2024-02-06T12:00:00+01:00").toInstant().toEpochMilli()
        val month = core.hijriMonth(null, now)
        assertEquals(MonthRef(1445, 7), month.ref)
        assertEquals(MonthRef(1445, 6), month.previous)
        assertEquals(MonthRef(1445, 8), month.next)
        assertEquals(30, month.days.size)
        val isra = month.days.single { it.today }
        assertEquals(27, isra.day)
        assertEquals(SpecialDay("islamic.isra_miraj", national = false, commonlyObserved = true), isra.special.single())
        assertNull(month.days.first().special.firstOrNull())
    }

    @Test
    fun `every special day of a year has a name`() = runBlocking {
        val ids = (1..12).flatMap { core.hijriMonth(MonthRef(1447, it), 0).days }
            .flatMap { it.special }
            .map { it.id }
            .toSet()
        assertEquals(18, ids.size)
        assertTrue(ids.all { specialDayName(it) != null })
    }
}
