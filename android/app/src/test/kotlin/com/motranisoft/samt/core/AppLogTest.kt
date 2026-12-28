package com.motranisoft.samt.core

import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertTrue
import org.junit.Rule
import org.junit.Test
import org.junit.rules.TemporaryFolder

class AppLogTest {
    @get:Rule
    val folder = TemporaryFolder()

    @Test
    fun `personal data is masked`() {
        val dirty = "at 31.6238, -2.2162 to a.b@example.com +213 669 02 34 03 content://x/y"
        assertEquals("at [number], [number] to [email] [number] [uri]", redact(dirty))
        assertEquals("start 0.1.0, API 34", redact("start 0.1.0, API 34"))
    }

    @Test
    fun `only the code of a refusal is kept`() {
        assertEquals("backup_damaged:settings.json", safeCode("backup_damaged:settings.json"))
        assertEquals("invalid:latitude", safeCode("invalid:latitude"))
        assertEquals("internal error", safeCode("internal error: Kennadsa"))
        assertEquals("other error", safeCode("unknown field `Kennadsa` at line 1"))
    }

    @Test
    fun `the log stays small and keeps the newest lines`() {
        val log = LogFiles(folder.root)
        repeat(3000) { log.line("event $it") }
        val files = folder.root.listFiles().orEmpty()
        assertEquals(2, files.size)
        assertTrue(files.all { it.length() < 40 * 1024 })
        val recent = log.recent(200)
        assertTrue(recent.length <= 200)
        assertTrue(recent.endsWith("event 2999"))
        assertFalse(recent.startsWith("vent"))
    }

    @Test
    fun `a line cannot smuggle in a second one`() {
        val log = LogFiles(folder.root)
        log.line("one\ntwo")
        assertEquals(1, log.recent(1000).lines().size)
    }
}
