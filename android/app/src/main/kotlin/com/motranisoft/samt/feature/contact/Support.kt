package com.motranisoft.samt.feature.contact

import android.content.Context
import android.content.Intent
import android.net.Uri
import android.os.Build
import com.motranisoft.samt.BuildConfig
import com.motranisoft.samt.core.AppLog
import java.io.File

private fun logDirectory(context: Context) = File(context.filesDir, "logs")

fun crashNotes(context: Context) = CrashNotes(logDirectory(context))

private fun system() = "Android ${Build.VERSION.RELEASE} (API ${Build.VERSION.SDK_INT}) " +
    "${Build.MANUFACTURER} ${Build.MODEL}"

fun appFacts(language: String) = AppFacts(BuildConfig.VERSION_NAME, system(), language)

/** Once, at the start of the process: opens the log and keeps a note of a crash. */
fun startSupport(context: Context) {
    AppLog.start(logDirectory(context))
    AppLog.line("start ${BuildConfig.VERSION_NAME}, API ${Build.VERSION.SDK_INT}")
    Thread.setDefaultUncaughtExceptionHandler(
        crashNotes(context).handler(
            "SAMT ${BuildConfig.VERSION_NAME} | ${system()}",
            Thread.getDefaultUncaughtExceptionHandler(),
        ),
    )
}

/** False when no app of the phone can take it. */
private fun Context.opens(intent: Intent): Boolean = runCatching { startActivity(intent) }.isSuccess

/** The user's mail app, with the report written; the user presses send there. */
fun Context.writeMail(report: Report): Boolean = opens(
    Intent(Intent.ACTION_SENDTO, Uri.parse(report.mailUrl()))
        .putExtra(Intent.EXTRA_EMAIL, arrayOf(SUPPORT_EMAIL))
        .putExtra(Intent.EXTRA_SUBJECT, report.subject)
        .putExtra(Intent.EXTRA_TEXT, report.text()),
)

fun Context.writeWhatsApp(report: Report): Boolean =
    opens(Intent(Intent.ACTION_VIEW, Uri.parse(report.whatsappUrl())))

fun Context.shareReport(report: Report): Boolean = opens(
    Intent.createChooser(
        Intent(Intent.ACTION_SEND)
            .setType("text/plain")
            .putExtra(Intent.EXTRA_SUBJECT, report.subject)
            .putExtra(Intent.EXTRA_TEXT, report.text()),
        null,
    ),
)
