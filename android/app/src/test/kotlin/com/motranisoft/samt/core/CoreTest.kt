package com.motranisoft.samt.core

import org.json.JSONObject
import org.junit.Assert.assertEquals
import org.junit.Assert.assertNull
import org.junit.Assert.assertThrows
import org.junit.Assert.assertTrue
import org.junit.Rule
import org.junit.Test
import org.junit.rules.TemporaryFolder
import java.time.OffsetDateTime

/** The Kotlin wrapper against the real Rust bridge, built for this computer. */
class CoreTest {
    @get:Rule
    val folder = TemporaryFolder()

    private val core by lazy { Core(folder.root.resolve("settings.json").absolutePath) }

    private fun settings(op: String = "settings.get", args: JSONObject = JSONObject()) =
        Settings.fromJson(core.request(op, args) as JSONObject)

    @Test
    fun `a new install has the defaults`() {
        val settings = settings()
        assertEquals(false, settings.setupCompleted)
        assertEquals("ar", settings.language)
        assertEquals("algeria", settings.method)
        assertEquals(4, settings.locations.size)
        assertEquals(settings.locations.first(), settings.activeLocation)
        assertNull(settings.activeLocation.fixedFridayTime)
    }

    @Test
    fun `a change is read back`() {
        settings("settings.update", JSONObject().put("adjustments", JSONObject().put("Fajr", 2)))
        assertEquals(mapOf("Fajr" to 2), settings().adjustments)
    }

    @Test
    fun `a refused field is named`() {
        val error = assertThrows(CoreException::class.java) {
            settings(
                "settings.saveLocation",
                JSONObject().put("name", "a").put("latitude", "200").put("longitude", "0"),
            )
        }
        assertEquals("latitude", error.invalidField)
    }

    @Test
    fun `an unknown op has no field`() {
        val error = assertThrows(CoreException::class.java) { core.request("nothing.here") }
        assertNull(error.invalidField)
    }

    @Test
    fun `a day of prayers is read`() {
        val now = OffsetDateTime.parse("2026-12-28T10:00:00+01:00").toInstant().toEpochMilli()
        val day = PrayerDay.fromJson(
            core.request("prayer.day", JSONObject().put("nowMs", now)) as JSONObject,
        )
        assertEquals(CivilDate(2026, 12, 28, 1), day.date)
        assertEquals("Dhuhr", day.next?.event)
        assertEquals("Fajr", day.previous?.event)
        assertEquals(6, day.rows.size)
        assertTrue(day.rows.all { Regex("\\d\\d:\\d\\d").matches(it.moment.time) })
        assertTrue(day.rows.all { row -> row.moment.time.all { it.code < 128 } })
    }
}
