package com.motranisoft.samt.feature.contact

import com.motranisoft.samt.core.LogFiles
import java.net.URLDecoder
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertNull
import org.junit.Assert.assertTrue
import org.junit.Rule
import org.junit.Test
import org.junit.rules.TemporaryFolder

private val facts = AppFacts("0.1.0", "Android 14 (API 34) Maker Model", "ar")

private fun report(
    message: String = "لا يعمل الأذان & more = 100%",
    replyTo: String = "",
    log: String? = null,
    crash: String? = null,
) = Report(ReportKind.Problem, message, replyTo, facts, log, crash)

class ContactTest {
    @get:Rule
    val folder = TemporaryFolder()

    @Test
    fun `a report holds what was written and nothing else`() {
        assertEquals(
            "SAMT 0.1.0 | problem\nAndroid 14 (API 34) Maker Model | ar\n\nلا يعمل الأذان & more = 100%",
            report().text(),
        )
    }

    @Test
    fun `the log and the crash are added only when given`() {
        val log = LogFiles(folder.root).apply { line("print timetable") }.recent(MAX_LOG)
        val text = report(replyTo = " me@example.com ", log = log, crash = "boom").text()
        assertTrue("Reply to: me@example.com\n" in text)
        assertTrue("--- crash ---\nboom" in text)
        // The time of a line stays readable.
        assertTrue(text.endsWith("--- log ---\n$log"))
        assertFalse("---" in report().text())
    }

    @Test
    fun `the links carry exactly the previewed text`() {
        val report = report()
        val whatsapp = report.whatsappUrl()
        assertTrue(whatsapp.startsWith("https://wa.me/213669023403?text="))
        assertEquals(report.text(), URLDecoder.decode(whatsapp.substringAfter("text="), "UTF-8"))

        val mail = report.mailUrl()
        assertTrue(mail.startsWith("mailto:support@motranisoft.com?subject=SAMT%20problem&body="))
        assertEquals(report.text(), URLDecoder.decode(mail.substringAfter("&body="), "UTF-8"))
        assertTrue(mail.all { it.code in 33..126 })
    }

    @Test
    fun `a crash note says where, not what`() {
        val notes = CrashNotes(folder.root)
        assertFalse(notes.unasked())
        assertNull(notes.read())

        val error = IllegalStateException("Kennadsa 31.55", IllegalArgumentException("secret text"))
        notes.write("SAMT 0.1.0", "main", error)

        val note = notes.read()!!
        assertTrue("java.lang.IllegalStateException" in note)
        assertTrue("Caused by: java.lang.IllegalArgumentException" in note)
        assertTrue("ContactTest" in note)
        assertFalse("Kennadsa" in note)
        assertFalse("secret" in note)
    }

    @Test
    fun `the user is asked once per crash`() {
        val notes = CrashNotes(folder.root)
        notes.write("SAMT", "main", RuntimeException())
        assertTrue(notes.unasked())
        notes.markAsked()
        assertFalse(notes.unasked())
        notes.write("SAMT", "main", RuntimeException())
        assertTrue(notes.unasked())
        notes.forget()
        assertNull(notes.read())
        assertFalse(notes.unasked())
    }

    @Test
    fun `the handler keeps a note and lets the process end as before`() {
        var passed: Throwable? = null
        val notes = CrashNotes(folder.root)
        val error = RuntimeException()

        notes.handler("SAMT") { _, e -> passed = e }.uncaughtException(Thread.currentThread(), error)

        assertTrue(notes.unasked())
        assertEquals(error, passed)
    }
}
