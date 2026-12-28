package com.motranisoft.samt.feature.backup

import com.motranisoft.samt.core.Core
import com.motranisoft.samt.core.CoreException
import com.motranisoft.samt.core.Settings
import java.time.ZoneOffset
import kotlinx.coroutines.runBlocking
import org.json.JSONObject
import org.junit.Assert.assertEquals
import org.junit.Assert.assertNull
import org.junit.Assert.assertThrows
import org.junit.Rule
import org.junit.Test
import org.junit.rules.TemporaryFolder

/** The wrapper against the real bridge; the rules of a backup are tested in Rust. */
class BackupTest {
    @get:Rule
    val folder = TemporaryFolder()

    private val core by lazy { Core(folder.root.resolve("settings.json").absolutePath) }

    private fun language(code: String? = null): String {
        val op = if (code == null) "settings.get" else "settings.update"
        val args = JSONObject().apply { code?.let { put("language", it) } }
        return Settings.fromJson(core.request(op, args) as JSONObject).language
    }

    @Test
    fun `a backup brings the data back`() = runBlocking<Unit> {
        language("fr")
        assertNull(core.previousBackup())
        val export = core.exportBackup()
        language("en")

        val plan = core.inspectBackup(export.text)
        assertEquals(listOf("settings.json"), plan.replace)
        assertEquals("en", language())
        core.restoreBackup(export.text)

        assertEquals("fr", language())
        // What was there before can be had back.
        core.restoreBackup(core.previousBackup()!!.text)
        assertEquals("en", language())
    }

    @Test
    fun `a file that is not a backup is refused by its code`() {
        val error = assertThrows(CoreException::class.java) {
            runBlocking { core.inspectBackup("{}") }
        }
        assertEquals("backup_not_samt", error.message)
    }

    @Test
    fun `no more than the limit is read`() {
        assertEquals(Picked.Text("abc"), readBackup("abc".byteInputStream(), limit = 3))
        assertEquals(Picked.Refused("backup_too_large"), readBackup("abcd".byteInputStream(), limit = 3))
    }

    @Test
    fun `bytes that are not text are damage`() {
        val bytes = byteArrayOf(0x7b, 0xFF.toByte())
        assertEquals(Picked.Refused("backup_damaged"), readBackup(bytes.inputStream()))
    }

    @Test
    fun `names and times use 0-9`() {
        val then = 1_798_452_300_000
        assertEquals("2026-12-28 10:05", momentText(then, ZoneOffset.UTC))
        assertEquals("samt-backup-2026-12-28.json", backupFileName(then, ZoneOffset.UTC))
    }
}
