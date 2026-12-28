package com.motranisoft.samt.core

import java.io.File
import java.time.LocalDateTime
import java.time.format.DateTimeFormatter
import java.util.Locale

/** Each of the two log files stops growing here. */
private const val LOG_BYTES = 32 * 1024L

private val patterns = listOf(
    Regex("(content|file)://\\S+") to "[uri]",
    Regex("[\\w.+-]+@[\\w-]+(\\.[\\w-]+)+") to "[email]",
    // A decimal with two places or more: coordinates.
    Regex("[-+]?\\b\\d{1,3}[.,]\\d{2,}") to "[number]",
    // Six digits or more, however they are spaced: phones, identity numbers. Arabic-Indic too.
    Regex("\\+?[\\d\\u0660-\\u0669\\u06F0-\\u06F9]([ .-]?[\\d\\u0660-\\u0669\\u06F0-\\u06F9]){5,}") to "[number]",
)

/**
 * Masks what a line must never hold. It cannot recognise a name, of a person or of a place:
 * lines are written from fixed words, numbers and class names only.
 */
fun redact(text: String): String =
    patterns.fold(text) { done, (pattern, with) -> pattern.replace(done, with) }

private val opCode = Regex("[a-z_]+(:[A-Za-z]+(\\.json)?)?")

/** The code of a refused op. Other texts may quote what the user typed, so are not kept. */
fun safeCode(error: String): String = when {
    opCode.matches(error) -> error
    error.startsWith("internal error") -> "internal error"
    else -> "other error"
}

/** Two small files in the app's own folder; the older one is dropped. */
class LogFiles(private val directory: File) {
    private val current = File(directory, "app.log")
    private val older = File(directory, "app.log.1")
    private val stamp = DateTimeFormatter.ofPattern("yyyy-MM-dd HH:mm:ss", Locale.ROOT)

    /** A line that cannot be written is lost: logging never breaks the app. */
    @Synchronized
    fun line(message: String) {
        runCatching {
            directory.mkdirs()
            if (current.length() >= LOG_BYTES) current.renameTo(older)
            val clean = redact(message).replace('\n', ' ')
            current.appendText("${LocalDateTime.now().format(stamp)} $clean\n")
        }
    }

    /** The newest whole lines, at most [maxChars]. */
    @Synchronized
    fun recent(maxChars: Int): String {
        val lines = listOf(older, current)
            .flatMap { file -> runCatching { file.readLines() }.getOrDefault(emptyList()) }
        var size = 0
        val kept = lines.asReversed().takeWhile {
            size += it.length + 1
            size <= maxChars
        }
        return kept.asReversed().joinToString("\n")
    }
}

/**
 * The log of the app. It stays on the phone; the user may attach it to a message. Never
 * pass a name, a place, coordinates, a file name or the text of an exception.
 */
object AppLog {
    @Volatile
    private var files: LogFiles? = null

    fun start(directory: File) {
        files = LogFiles(directory)
    }

    fun line(message: String) {
        files?.line(message)
    }

    /** What happened and the class of the failure, without its text. */
    fun failure(what: String, error: Throwable) = line("$what: ${error.javaClass.name}")

    fun recent(maxChars: Int): String = files?.recent(maxChars).orEmpty()
}
