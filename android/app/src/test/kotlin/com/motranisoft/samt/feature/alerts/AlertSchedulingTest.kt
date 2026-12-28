package com.motranisoft.samt.feature.alerts

import org.junit.Assert.assertEquals
import org.junit.Assert.assertTrue
import org.junit.Test

private const val MINUTE = 60_000L
private const val HOUR = 60 * MINUTE

/** A clock reading well inside a day; every alert is placed around it. */
private const val NOW = 1_000_000 * HOUR

private fun prayer(key: String, atMs: Long) = PlannedAlert(
    key = key, kind = AlertKind.Prayer, prayer = "Dhuhr", collection = null, atMs = atMs,
    prayerAtMs = atMs, prayerTime = "12:40", minutes = null, sound = "adhan-alaqsa",
    banner = true, quiet = false, isIftar = false,
)

private fun before(key: String, atMs: Long, minutes: Int = 15) = prayer(key, atMs).copy(
    kind = AlertKind.Before, prayerAtMs = atMs + minutes * MINUTE, minutes = minutes,
)

private fun adhkar(key: String, atMs: Long) = prayer(key, atMs).copy(
    kind = AlertKind.Adhkar, prayer = null, collection = "morning", prayerAtMs = null,
    prayerTime = null, sound = null,
)

private fun armed(vararg alerts: PlannedAlert) =
    AlarmMemory(alerts.map { ArmedAlarm(it.key, it.atMs) }, emptyMap())

private fun decide(plan: List<PlannedAlert>, memory: AlarmMemory = AlarmMemory(), now: Long = NOW) =
    AlertScheduling.decide(now, plan, memory)

private fun keys(alerts: List<PlannedAlert>) = alerts.map { it.key }

class AlertSchedulingTest {
    @Test
    fun `the next alerts are set, soonest first, up to the window`() {
        val plan = (20 downTo 1).map { prayer("p$it", NOW + it * HOUR) }
        val decision = decide(plan)
        assertEquals((1..AlertScheduling.WINDOW).map { "p$it" }, decision.set.map { it.alert.key })
        assertEquals(decision.set.map { it.alert.key }, decision.memory.armed.map { it.key })
        assertTrue(decision.ring.isEmpty())
    }

    @Test
    fun `every alarm of the window has its own request code, and the others are cancelled`() {
        val full = decide((1..20).map { prayer("p$it", NOW + it * HOUR) })
        val codes = full.set.map { it.requestCode }
        assertEquals(AlertScheduling.WINDOW, codes.distinct().size)
        assertTrue(full.cancel.isEmpty())

        // Fewer alerts than before: the codes left over must not keep an old alarm.
        val fewer = decide(listOf(prayer("p1", NOW + HOUR)))
        assertEquals(codes.first(), fewer.set.single().requestCode)
        assertEquals(codes.drop(1), fewer.cancel)
        assertEquals(codes, decide(emptyList()).cancel)
    }

    @Test
    fun `an alarm that fires on time rings once`() {
        val dhuhr = prayer("dhuhr", NOW)
        val first = decide(listOf(dhuhr), armed(dhuhr))
        assertEquals(listOf("dhuhr"), keys(first.ring))
        assertTrue(first.set.isEmpty())

        // A second delivery, a reboot or a settings change right after.
        val second = decide(listOf(dhuhr), first.memory, NOW + 1000)
        assertTrue(second.ring.isEmpty())
        assertTrue(second.missed.isEmpty())
    }

    @Test
    fun `an alert moved later after it rang does not ring again`() {
        val dhuhr = prayer("dhuhr", NOW)
        val rang = decide(listOf(dhuhr), armed(dhuhr)).memory
        val moved = decide(listOf(dhuhr.copy(atMs = NOW + 10 * MINUTE)), rang, NOW + MINUTE)
        assertTrue(moved.set.isEmpty())
        val later = decide(listOf(dhuhr.copy(atMs = NOW + 10 * MINUTE)), moved.memory, NOW + 10 * MINUTE)
        assertTrue(later.ring.isEmpty())
    }

    @Test
    fun `an alert moved later before it rang is set at the new time`() {
        val dhuhr = prayer("dhuhr", NOW + MINUTE)
        val moved = dhuhr.copy(atMs = NOW + 30 * MINUTE)
        val decision = decide(listOf(moved), armed(dhuhr))
        assertEquals(NOW + 30 * MINUTE, decision.memory.armed.single().atMs)
        assertTrue(decision.ring.isEmpty())
    }

    @Test
    fun `an alarm that fires far too late is missed, not rung`() {
        val dhuhr = prayer("dhuhr", NOW - AlertScheduling.PRAYER_GRACE_MS - 1)
        val decision = decide(listOf(dhuhr), armed(dhuhr))
        assertTrue(decision.ring.isEmpty())
        assertEquals(listOf("dhuhr"), keys(decision.missed))
        // Told once.
        assertTrue(decide(listOf(dhuhr), decision.memory).missed.isEmpty())
    }

    @Test
    fun `a slightly late alarm still rings`() {
        val dhuhr = prayer("dhuhr", NOW - AlertScheduling.PRAYER_GRACE_MS)
        assertEquals(listOf("dhuhr"), keys(decide(listOf(dhuhr), armed(dhuhr)).ring))
    }

    @Test
    fun `a reminder is pointless once the prayer has begun`() {
        val cue = before("cue", NOW - 3 * MINUTE, minutes = 2)
        val decision = decide(listOf(cue), armed(cue))
        assertTrue(decision.ring.isEmpty())
        // Only prayers are reported as missed.
        assertTrue(decision.missed.isEmpty())
    }

    @Test
    fun `adhkar may come an hour late, and are never reported as missed`() {
        val soon = adhkar("a", NOW - 59 * MINUTE)
        assertEquals(listOf("a"), keys(decide(listOf(soon), armed(soon)).ring))
        val old = adhkar("b", NOW - 61 * MINUTE)
        val decision = decide(listOf(old), armed(old))
        assertTrue(decision.ring.isEmpty() && decision.missed.isEmpty())
    }

    @Test
    fun `what was never set neither rings nor counts as missed`() {
        // Alerts switched on a minute after the prayer, or a first launch.
        val plan = listOf(prayer("just", NOW - MINUTE), prayer("old", NOW - 3 * HOUR))
        val decision = decide(plan)
        assertTrue(decision.ring.isEmpty() && decision.missed.isEmpty() && decision.set.isEmpty())
    }

    @Test
    fun `an alarm switched off since it was set stays silent`() {
        val dhuhr = prayer("dhuhr", NOW)
        val decision = decide(emptyList(), armed(dhuhr))
        assertTrue(decision.ring.isEmpty() && decision.missed.isEmpty())
    }

    @Test
    fun `a clock set back does not ring again`() {
        val dhuhr = prayer("dhuhr", NOW)
        val rang = decide(listOf(dhuhr), armed(dhuhr)).memory
        val earlier = decide(listOf(dhuhr), rang, NOW - 2 * HOUR)
        assertTrue(earlier.set.isEmpty())
    }

    @Test
    fun `what was handled long ago is forgotten`() {
        val dhuhr = prayer("dhuhr", NOW)
        val rang = decide(listOf(dhuhr), armed(dhuhr)).memory
        assertTrue("dhuhr" in rang.handled)
        assertTrue("dhuhr" !in decide(emptyList(), rang, NOW + 72 * HOUR).memory.handled)
    }

    @Test
    fun `the memory is read back as it was written`() {
        val memory = AlarmMemory(listOf(ArmedAlarm("a", 1), ArmedAlarm("b", 2)), mapOf("c" to 3L))
        assertEquals(memory, AlarmMemory.fromJson(memory.toJson()))
        assertEquals(AlarmMemory(), AlarmMemory.fromJson("not json"))
        assertEquals(AlarmMemory(), AlarmMemory.fromJson(null))
    }

    @Test
    fun `the prayer of a run is heard before its reminder`() {
        val cue = before("cue", NOW)
        val start = prayer("start", NOW)
        assertEquals("start", AlertScheduling.headline(listOf(cue, start))?.key)
        assertEquals("cue", AlertScheduling.headline(listOf(cue, adhkar("a", NOW)))?.key)
        assertEquals(null, AlertScheduling.headline(listOf(adhkar("a", NOW))))
    }
}
