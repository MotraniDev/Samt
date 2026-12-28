package com.motranisoft.samt.feature.timetable

import android.annotation.SuppressLint
import android.app.Activity
import android.content.Context
import android.content.ContextWrapper
import android.print.PrintAttributes
import android.print.PrintManager
import android.util.Base64
import android.webkit.RenderProcessGoneDetail
import android.webkit.WebView
import android.webkit.WebViewClient
import androidx.annotation.FontRes
import com.motranisoft.samt.R
import com.motranisoft.samt.core.AppLog

private tailrec fun Context.activity(): Activity? = when (this) {
    is Activity -> this
    is ContextWrapper -> baseContext.activity()
    else -> null
}

// A font resource is a file like any other: its bytes go into the page.
@SuppressLint("ResourceType")
private fun Context.base64(@FontRes font: Int): String =
    resources.openRawResource(font).use { Base64.encodeToString(it.readBytes(), Base64.NO_WRAP) }

/** Amiri, the font of printed documents. */
fun Context.sheetFont() = PageFont(base64(R.font.amiri_regular), base64(R.font.amiri_bold))

/**
 * Hands a page to Android's print dialog, which also saves it as PDF. Keep the printer
 * as long as the screen: the page is drawn by its web view.
 */
class TimetablePrinter {
    private var page: WebView? = null

    /** False when this phone cannot print. */
    fun print(context: Context, html: String, jobName: String): Boolean = runCatching {
        val activity = checkNotNull(context.activity())
        val manager = checkNotNull(activity.getSystemService(PrintManager::class.java))
        // The sheet printed before is done with.
        page?.destroy()
        val view = WebView(activity)
        view.settings.javaScriptEnabled = false
        view.settings.blockNetworkLoads = true
        view.settings.allowFileAccess = false
        view.webViewClient = object : WebViewClient() {
            override fun onPageFinished(view: WebView, url: String?) {
                runCatching {
                    manager.print(
                        jobName,
                        view.createPrintDocumentAdapter(jobName),
                        PrintAttributes.Builder().setMediaSize(PrintAttributes.MediaSize.ISO_A4).build(),
                    )
                }.onFailure { AppLog.failure("print", it) }
            }

            // Without this Android ends the app when it reclaims the engine.
            override fun onRenderProcessGone(view: WebView, detail: RenderProcessGoneDetail): Boolean {
                if (page === view) page = null
                view.destroy()
                return true
            }
        }
        view.loadDataWithBaseURL(null, html, "text/html", "utf-8", null)
        page = view
        AppLog.line("print timetable")
    }.onFailure { AppLog.failure("print", it) }.isSuccess
}
