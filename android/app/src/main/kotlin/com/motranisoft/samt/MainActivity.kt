package com.motranisoft.samt

import android.content.Intent
import android.graphics.Color
import android.os.Bundle
import androidx.activity.SystemBarStyle
import androidx.activity.compose.setContent
import androidx.activity.enableEdgeToEdge
import androidx.appcompat.app.AppCompatActivity
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.safeDrawingPadding
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Surface
import androidx.compose.runtime.Composable
import androidx.compose.runtime.CompositionLocalProvider
import androidx.compose.runtime.DisposableEffect
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Modifier
import androidx.lifecycle.compose.collectAsStateWithLifecycle
import com.motranisoft.samt.core.Settings
import com.motranisoft.samt.core.SettingsState
import com.motranisoft.samt.feature.setup.SetupScreen
import com.motranisoft.samt.i18n.AppLanguage
import com.motranisoft.samt.nav.AppShell
import com.motranisoft.samt.nav.OpenRequests
import com.motranisoft.samt.theme.SamtTheme
import com.motranisoft.samt.theme.isDark
import com.motranisoft.samt.ui.ErrorView
import com.motranisoft.samt.ui.LoadingView
import kotlinx.coroutines.delay

class MainActivity : AppCompatActivity() {
    override fun onCreate(savedInstanceState: Bundle?) {
        enableEdgeToEdge()
        super.onCreate(savedInstanceState)
        if (savedInstanceState == null) OpenRequests.from(intent)
        val graph = (application as SamtApp).graph
        setContent {
            CompositionLocalProvider(LocalAppGraph provides graph) {
                val state by graph.settings.state.collectAsStateWithLifecycle()
                val settings = (state as? SettingsState.Ready)?.settings
                val dark = isDark(settings?.theme ?: "system")
                SystemBars(dark)
                SamtTheme(dark) {
                    Surface(Modifier.fillMaxSize(), color = MaterialTheme.colorScheme.background) {
                        when {
                            settings != null -> Content(settings)
                            state is SettingsState.Failed ->
                                ErrorView(graph.settings::reload, Modifier.safeDrawingPadding())
                            else -> LoadingView()
                        }
                    }
                }
            }
        }
    }

    override fun onNewIntent(intent: Intent) {
        super.onNewIntent(intent)
        OpenRequests.from(intent)
    }

    /** The bar icons follow the theme of the app, which may differ from the phone's. */
    @Composable
    private fun SystemBars(dark: Boolean) {
        DisposableEffect(dark) {
            val style = if (dark) {
                SystemBarStyle.dark(Color.TRANSPARENT)
            } else {
                SystemBarStyle.light(Color.TRANSPARENT, Color.TRANSPARENT)
            }
            enableEdgeToEdge(statusBarStyle = style, navigationBarStyle = style)
            onDispose {}
        }
    }

    @Composable
    private fun Content(settings: Settings) {
        val graph = LocalAppGraph.current
        // Once per activity: the first run is in Arabic; a language picked in the phone's
        // settings is written to ours.
        var languageReady by remember { mutableStateOf(AppLanguage.applied() != null) }
        LaunchedEffect(Unit) {
            val stored = AppLanguage.fromSetting(settings.language)
            val shown = AppLanguage.applied() ?: stored
            if (shown != stored) {
                runCatching { graph.settings.update { put("language", shown.code) } }
            }
            if (AppLanguage.needsApply(shown)) AppLanguage.apply(shown)
            // Applying usually recreates the activity, which cancels this. A phone already
            // in that very locale changes nothing, and must not wait forever.
            delay(700)
            languageReady = true
        }
        // Nothing is drawn in the phone's language while ours is being applied.
        if (!languageReady) {
            LoadingView()
        } else if (!settings.setupCompleted) {
            SetupScreen(settings)
        } else {
            AppShell()
        }
    }
}
