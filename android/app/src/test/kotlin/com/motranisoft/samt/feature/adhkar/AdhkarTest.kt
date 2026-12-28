package com.motranisoft.samt.feature.adhkar

import com.motranisoft.samt.core.Core
import com.motranisoft.samt.feature.challenge.DailyAdhkar
import kotlinx.coroutines.runBlocking
import org.junit.Assert.assertEquals
import org.junit.Assert.assertNull
import org.junit.Assert.assertTrue
import org.junit.Rule
import org.junit.Test
import org.junit.rules.TemporaryFolder

class AdhkarTest {
    @get:Rule
    val folder = TemporaryFolder()

    private val core by lazy { Core(folder.root.resolve("settings.json").absolutePath) }

    @Test
    fun `an open request names the library or a collection`() {
        assertEquals(AdhkarRequest.Library, adhkarRequest("adhkar"))
        assertEquals(AdhkarRequest.Collection("morning"), adhkarRequest("adhkar/morning"))
        assertEquals(AdhkarRequest.Library, adhkarRequest("adhkar/no-such"))
        assertNull(adhkarRequest("today"))
        assertNull(adhkarRequest(null))
    }

    @Test
    fun `only morning and evening count for the challenge`() {
        assertEquals(DailyAdhkar.Morning, dailyAdhkar("morning"))
        assertEquals(DailyAdhkar.Evening, dailyAdhkar("evening"))
        assertNull(dailyAdhkar("sleep"))
    }

    @Test
    fun `every collection of the library has a name in the app`() = runBlocking {
        val slugs = core.adhkarLibrary().flatMap { group -> group.collections.map { it.slug } }
        assertEquals(21, slugs.size)
        assertTrue(slugs.all { adhkarTitle(it) != null })
    }

    @Test
    fun `reading a collection to its end is seen once`() = runBlocking {
        val opened = core.adhkarReader("home")
        assertEquals(3, opened.items.size)
        assertTrue(opened.autoAdvance)
        val answers = opened.items.map { core.countDhikr("home", it.id) }
        assertEquals(listOf(false, false, true), answers.map { it.completedNow })
        assertEquals(listOf(1, 2, null), answers.map { it.advanceTo })
        val again = core.adhkarReader("home")
        assertTrue(again.complete)
        assertEquals(2, again.index)
    }

    @Test
    fun `absent opening lines are null`() = runBlocking {
        val items = core.adhkarReader("morning").items
        assertEquals("بسم الله الرحمن الرحيم", items.first().basmala)
        assertNull(items.first { it.id == "m04" }.istiadhah)
    }
}
