package com.motranisoft.samt.feature.timetable

import com.motranisoft.samt.core.Core
import java.time.YearMonth
import kotlinx.coroutines.runBlocking
import org.json.JSONObject
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertTrue
import org.junit.Rule
import org.junit.Test
import org.junit.rules.TemporaryFolder

private val months = Array(12) { "h${it + 1}" }

class TimetableTest {
    @get:Rule
    val folder = TemporaryFolder()

    private val core by lazy { Core(folder.root.resolve("settings.json").absolutePath) }

    private fun month(year: Int, month: Int) = runBlocking { core.timetable(YearMonth.of(year, month)) }

    @Test
    fun `a month has every day with six times`() {
        val days = month(2027, 2)

        assertEquals((1..28).toList(), days.map { it.date.day })
        assertTrue(days.all { it.date.month == 2 && it.times.size == 6 })
        assertTrue(days.all { day -> day.times.all { Regex("[0-2][0-9]:[0-5][0-9]").matches(it) } })
        // 2027-02-05 is a Friday.
        assertEquals(listOf(5, 12, 19, 26), days.filter { it.isFriday }.map { it.date.day })
        assertFalse(days.any { it.fixedFriday })
    }

    @Test
    fun `a fixed friday time takes the place of dhuhr on fridays`() {
        core.request(
            "settings.saveLocation",
            JSONObject().put("name", "Place").put("latitude", "31.5").put("longitude", "-2.2")
                .put("fridayMode", "FixedTime").put("fixedFridayTime", "13:30"),
        )

        val days = month(2027, 2)

        assertEquals("13:30", days[4].times[2])
        assertTrue(days[4].fixedFriday)
        assertFalse(days[3].fixedFriday)
        assertFalse(days[3].times[2] == "13:30")
    }

    @Test
    fun `the hijri months of a civil month are named`() {
        val days = month(2027, 2)
        val first = days.first().hijri
        val last = days.last().hijri

        val expected = "h${first.month} – h${last.month} ${first.year}"
        assertEquals(expected, hijriSpan(days, months))
        assertEquals("h${first.month} ${first.year}", hijriSpan(days.take(1), months))
    }

    @Test
    fun `the printed page is right to left in arabic and escapes its text`() {
        val sheet = Sheet(
            language = "ar",
            title = "مواقيت",
            facts = listOf("<b>\"A & B\"</b>"),
            headers = listOf("x"),
            rows = listOf(SheetRow(listOf("05:00"), friday = true)),
            notes = listOf("note"),
        )

        val html = timetableHtml(sheet, PageFont("AAAA", "BBBB"))

        assertTrue("<html lang=\"ar\" dir=\"rtl\">" in html)
        assertTrue("&lt;b&gt;&quot;A &amp; B&quot;&lt;/b&gt;" in html)
        assertTrue("base64,AAAA" in html && "base64,BBBB" in html)
        assertTrue("<tr class=\"friday\"><td>05:00</td></tr>" in html)
        assertTrue("dir=\"ltr\"" in timetableHtml(sheet.copy(language = "fr"), null))
    }
}
