package com.motranisoft.samt.feature.alerts

import android.app.Activity
import android.app.Application
import android.os.Bundle
import com.motranisoft.samt.SamtApp
import com.motranisoft.samt.core.SettingsState
import kotlinx.coroutines.flow.distinctUntilChanged
import kotlinx.coroutines.flow.drop
import kotlinx.coroutines.flow.filterIsInstance
import kotlinx.coroutines.flow.map
import kotlinx.coroutines.launch

/**
 * Keeps the alarms right while the app is used: on coming and going, and after each change
 * of the settings. Without the app open, the receivers do it.
 */
object AlertsStartup {
    fun start(app: SamtApp) {
        app.registerActivityLifecycleCallbacks(object : Application.ActivityLifecycleCallbacks {
            override fun onActivityResumed(activity: Activity) = AlertScheduler.request(activity)
            override fun onActivityStopped(activity: Activity) = AlertScheduler.request(activity)
            override fun onActivityCreated(activity: Activity, state: Bundle?) = Unit
            override fun onActivityStarted(activity: Activity) = Unit
            override fun onActivityPaused(activity: Activity) = Unit
            override fun onActivitySaveInstanceState(activity: Activity, state: Bundle) = Unit
            override fun onActivityDestroyed(activity: Activity) = Unit
        })
        app.graph.scope.launch {
            app.graph.settings.state
                .filterIsInstance<SettingsState.Ready>()
                .map { it.settings }
                .distinctUntilChanged()
                // The first value is the file as it was, not a change.
                .drop(1)
                .collect { AlertScheduler.request(app) }
        }
    }
}
