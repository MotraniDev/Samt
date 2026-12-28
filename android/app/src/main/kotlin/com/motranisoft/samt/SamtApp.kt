package com.motranisoft.samt

import android.app.Application
import android.content.Context
import androidx.compose.runtime.staticCompositionLocalOf
import com.motranisoft.samt.core.Core
import com.motranisoft.samt.core.SettingsRepository
import com.motranisoft.samt.feature.alerts.AlertsStartup
import com.motranisoft.samt.feature.contact.startSupport
import com.motranisoft.samt.feature.widget.Widgets
import java.io.File
import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.SupervisorJob

/** What lives as long as the process. A feature builds its own holders on [core]. */
class AppGraph(context: Context) {
    val core = Core(File(context.filesDir, "settings.json").absolutePath)
    val scope = CoroutineScope(SupervisorJob() + Dispatchers.Default)
    val settings by lazy { SettingsRepository(core, scope) }
}

class SamtApp : Application() {
    val graph by lazy { AppGraph(this) }

    override fun onCreate() {
        super.onCreate()
        startSupport(this)
        AlertsStartup.start(this)
        Widgets.start(this)
    }
}

val LocalAppGraph = staticCompositionLocalOf<AppGraph> { error("no AppGraph") }
