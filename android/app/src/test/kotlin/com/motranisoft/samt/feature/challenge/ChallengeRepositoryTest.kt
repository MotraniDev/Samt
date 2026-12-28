package com.motranisoft.samt.feature.challenge

import com.motranisoft.samt.core.Core
import java.io.File
import java.time.OffsetDateTime
import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.SupervisorJob
import kotlinx.coroutines.awaitAll
import kotlinx.coroutines.runBlocking
import org.junit.Assert.assertEquals
import org.junit.Assert.assertNull
import org.junit.Assert.assertTrue
import org.junit.Rule
import org.junit.Test
import org.junit.rules.TemporaryFolder

/** The holder of the challenge against the real Rust bridge, built for this computer. */
class ChallengeRepositoryTest {
    @get:Rule
    val folder = TemporaryFolder()

    private val scope = CoroutineScope(SupervisorJob() + Dispatchers.Default)
    private val repository by lazy {
        ChallengeRepository(Core(folder.root.resolve("settings.json").absolutePath), scope)
    }
    private val morning = OffsetDateTime.parse("2026-12-28T10:00:00+01:00").toInstant().toEpochMilli()

    private val view get() = (repository.state.value as ChallengeLoad.Ready).view

    @Test
    fun `a day is read with its locked prayers and no Arabic-Indic digits`() = runBlocking {
        repository.refresh(morning)
        assertEquals(10, view.day.tasks.size)
        assertEquals(false, view.day.state(Task.Fajr)!!.locked)
        assertEquals(true, view.day.state(Task.Dhuhr)!!.locked)
        assertTrue(view.times.getValue(Task.Dhuhr).all { it.code < 128 })
    }

    @Test
    fun `the Adhkar reader may call twice`() = runBlocking {
        repository.adhkarDone(DailyAdhkar.Morning, morning)
        val first = repository.reward.value!!
        assertEquals(listOf<Earned>(Earned.TaskDone(Task.AdhkarMorning)), first.earned)
        repository.dismiss(first)

        repository.adhkarDone(DailyAdhkar.Morning, morning)
        assertNull(repository.reward.value)
        assertEquals(10, view.day.points)
    }

    @Test
    fun `taps made faster than they are written are all counted, in order`() = runBlocking {
        repository.refresh(morning)
        val taps = List(20) { repository.count(CounterMode.Tasbih, 1, morning) } +
            repository.count(CounterMode.Tasbih, -1, morning)
        // The number on screen moves at once.
        assertEquals(19, repository.counter.value.shown(CounterMode.Tasbih))

        assertTrue(taps.awaitAll().all { it })
        assertEquals(19, repository.counter.value.shown(CounterMode.Tasbih))
        assertEquals(19, view.day.state(Task.Tasbih)!!.count)
        assertEquals(mapOf(CounterMode.Tasbih to 0), repository.counter.value.pending)
    }

    @Test
    fun `a history that cannot be read is reported and left alone`() = runBlocking {
        val file = File(folder.root, "challenge.json").apply { writeText("broken") }

        repository.refresh(morning)
        assertEquals(ChallengeLoad.Unreadable(newer = false), repository.state.value)
        assertEquals(false, repository.count(CounterMode.Tasbih, 1, morning).await())
        assertTrue(repository.count(CounterMode.Free, 1, morning).await())
        assertEquals(1, repository.counter.value.shown(CounterMode.Free))
        repository.adhkarDone(DailyAdhkar.Evening, morning)
        assertEquals("broken", file.readText())
    }

    @Test
    fun `starting over keeps a copy`() = runBlocking {
        File(folder.root, "challenge.json").writeText("broken")
        repository.startOver()
        assertEquals(0, view.day.points)
        val kept = folder.root.listFiles()!!.single { it.name.startsWith("challenge-unreadable") }
        assertEquals("broken", kept.readText())
    }
}
