package com.motranisoft.samt.feature.contact

import com.motranisoft.samt.core.redact
import java.io.File
import java.time.LocalDateTime
import java.time.format.DateTimeFormatter
import java.util.Locale

private const val FRAMES = 12
private const val CAUSES = 4

/**
 * Where a failure happened: class names and lines only. The text of an exception is left
 * out, as it may quote what the user typed or the content of a file.
 */
fun trace(error: Throwable): String = buildString {
    var cause: Throwable? = error
    var depth = 0
    while (cause != null && depth < CAUSES) {
        if (depth > 0) append("Caused by: ")
        appendLine(cause.javaClass.name)
        cause.stackTrace.take(FRAMES).forEach { appendLine("  at $it") }
        cause = cause.cause
        depth++
    }
}

/** The note of the last crash, and whether the user was already asked about it. */
class CrashNotes(private val directory: File) {
    private val note = File(directory, "crash.txt")
    private val asked = File(directory, "crash.asked")

    /** [header] names the app and the phone. */
    fun write(header: String, thread: String, error: Throwable) {
        directory.mkdirs()
        asked.delete()
        val time = LocalDateTime.now()
            .format(DateTimeFormatter.ofPattern("yyyy-MM-dd HH:mm:ss", Locale.ROOT))
        note.writeText("$time | $header | thread ${redact(thread)}\n${trace(error)}")
    }

    fun read(): String? = runCatching { note.readText() }.getOrNull()

    /** True from a crash until the user answers. */
    fun unasked(): Boolean = note.isFile && !asked.exists()

    fun markAsked() {
        runCatching { asked.createNewFile() }
    }

    fun forget() {
        note.delete()
        asked.delete()
    }

    /** Writes the note, then lets [next] end the process as it would have. */
    fun handler(header: String, next: Thread.UncaughtExceptionHandler?) =
        Thread.UncaughtExceptionHandler { thread, error ->
            // Nothing here may stop the process from ending.
            runCatching { write(header, thread.name, error) }
            next?.uncaughtException(thread, error)
        }
}
