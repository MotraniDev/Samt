package com.motranisoft.samt.feature.help

import android.annotation.SuppressLint
import android.webkit.RenderProcessGoneDetail
import android.webkit.WebResourceRequest
import android.webkit.WebView
import android.webkit.WebViewClient
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.padding
import androidx.compose.material3.MaterialTheme
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.key
import androidx.compose.runtime.mutableIntStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Modifier
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.toArgb
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.platform.LocalDensity
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.unit.dp
import androidx.compose.ui.viewinterop.AndroidView
import androidx.lifecycle.compose.collectAsStateWithLifecycle
import com.motranisoft.samt.LocalAppGraph
import com.motranisoft.samt.R
import com.motranisoft.samt.core.SettingsState
import com.motranisoft.samt.i18n.AppLanguage
import com.motranisoft.samt.ui.ErrorView
import com.motranisoft.samt.ui.PageHeader
import java.util.Locale

/** Never fetched: it only names the page, so that its own links stay inside it. */
private const val BASE = "https://help.samt.invalid/help.html"

private fun Color.css() = String.format(Locale.ROOT, "#%06x", toArgb() and 0xFFFFFF)

/** The offline help, built from `android/help/` into the assets. */
@Composable
fun HelpScreen(onBack: () -> Unit) {
    val context = LocalContext.current
    val state by LocalAppGraph.current.settings.state.collectAsStateWithLifecycle()
    val language = AppLanguage.fromSetting(
        (state as? SettingsState.Ready)?.settings?.language.orEmpty(),
    ).code
    val scheme = MaterialTheme.colorScheme
    val colors = HelpColors(
        dark = scheme.background.red < 0.5f,
        background = scheme.background.css(),
        card = scheme.surfaceContainer.css(),
        text = scheme.onBackground.css(),
        accent = scheme.primary.css(),
    )
    val page = remember(language, colors) {
        runCatching {
            context.assets.open("help/$language.html").bufferedReader().use { it.readText() }
        }.map { themedHelp(it, colors) }.getOrNull()
    }
    // The page does not follow the phone's font size by itself.
    val zoom = (LocalDensity.current.fontScale * 100).toInt()

    Column(Modifier.fillMaxSize()) {
        Box(Modifier.fillMaxWidth().padding(horizontal = 16.dp, vertical = 8.dp)) {
            PageHeader(stringResource(R.string.help_title), onBack)
        }
        if (page == null) {
            ErrorView(onBack)
        } else {
            // A new web view takes the place of one whose engine Android took away.
            var engine by remember { mutableIntStateOf(0) }
            key(engine) {
                HelpView(page, zoom, scheme.background.toArgb(), Modifier.weight(1f).fillMaxWidth()) {
                    engine++
                }
            }
        }
    }
}

// JavaScript runs the search box of our own page; nothing else is ever loaded.
@SuppressLint("SetJavaScriptEnabled")
@Composable
private fun HelpView(page: String, zoom: Int, background: Int, modifier: Modifier, onGone: () -> Unit) {
    AndroidView(
        modifier = modifier,
        factory = { context ->
            WebView(context).apply {
                settings.javaScriptEnabled = true
                settings.blockNetworkLoads = true
                settings.allowFileAccess = false
                settings.allowContentAccess = false
                webViewClient = object : WebViewClient() {
                    override fun shouldOverrideUrlLoading(view: WebView, request: WebResourceRequest) =
                        request.url.toString().substringBefore('#') != BASE

                    // Without this Android ends the app when it reclaims the engine.
                    override fun onRenderProcessGone(view: WebView, detail: RenderProcessGoneDetail): Boolean {
                        onGone()
                        return true
                    }
                }
            }
        },
        update = { view ->
            view.settings.textZoom = zoom
            view.setBackgroundColor(background)
            // Only when the page changes: an update must not scroll back to the top.
            if (view.tag != page) {
                view.tag = page
                view.loadDataWithBaseURL(BASE, page, "text/html", "utf-8", null)
            }
        },
        onRelease = WebView::destroy,
    )
}
