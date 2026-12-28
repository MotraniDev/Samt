package com.motranisoft.samt.feature.contact

const val SUPPORT_EMAIL = "support@motranisoft.com"

/** As wa.me wants it: the international number, digits only. */
const val SUPPORT_WHATSAPP = "213669023403"

/*
 * The limits keep a whole report small enough to travel in a link, so that what the
 * preview shows is what every way of sending carries.
 */
const val MAX_MESSAGE = 2000
const val MAX_REPLY_TO = 100
const val MAX_CRASH = 2500
const val MAX_LOG = 3000

enum class ReportKind(val code: String) {
    Problem("problem"),
    Feature("feature"),
    Question("question"),
    Support("support"),
}

/** What the app may tell about itself and the phone: nothing that identifies either. */
data class AppFacts(val version: String, val system: String, val language: String)

data class Report(
    val kind: ReportKind,
    /** The user's own words and way to answer: sent as typed. */
    val message: String,
    val replyTo: String,
    val facts: AppFacts,
    /** Null unless the user ticked its box. */
    val log: String?,
    val crash: String?,
) {
    val subject get() = "SAMT ${kind.code}"

    /** Everything that leaves the app: the preview shows exactly this. */
    fun text(): String = buildString {
        appendLine("SAMT ${facts.version} | ${kind.code}")
        appendLine("${facts.system} | ${facts.language}")
        if (replyTo.isNotBlank()) appendLine("Reply to: ${replyTo.trim()}")
        appendLine()
        appendLine(message.trim())
        crash?.let {
            appendLine()
            appendLine("--- crash ---")
            appendLine(it.trim().take(MAX_CRASH))
        }
        log?.let {
            appendLine()
            appendLine("--- log ---")
            // Its lines were masked as they were written.
            appendLine(it.trim().takeLast(MAX_LOG))
        }
    }.trimEnd()

    fun mailUrl(): String = "mailto:$SUPPORT_EMAIL?subject=${encode(subject)}&body=${encode(text())}"

    fun whatsappUrl(): String = "https://wa.me/$SUPPORT_WHATSAPP?text=${encode(text())}"
}

private const val HEX = "0123456789ABCDEF"

/** Percent encoding of everything but the unreserved characters. */
internal fun encode(text: String): String = buildString {
    for (byte in text.toByteArray()) {
        val code = byte.toInt() and 0xFF
        val char = code.toChar()
        if (code < 128 && (char.isLetterOrDigit() || char in "-_.~")) {
            append(char)
        } else {
            append('%').append(HEX[code shr 4]).append(HEX[code and 15])
        }
    }
}
