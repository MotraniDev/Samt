package com.motranisoft.samt.feature.widget

import android.app.Activity
import android.app.AlarmManager
import android.app.Application
import android.app.PendingIntent
import android.appwidget.AppWidgetManager
import android.appwidget.AppWidgetProvider
import android.content.ComponentName
import android.content.Context
import android.content.Intent
import android.os.Build
import android.os.Bundle
import com.motranisoft.samt.SamtApp
import com.motranisoft.samt.core.AppLog
import com.motranisoft.samt.core.Settings
import com.motranisoft.samt.core.SettingsState
import com.motranisoft.samt.core.prayerDay
import com.motranisoft.samt.feature.calendar.hijriMonth
import com.motranisoft.samt.i18n.AppLanguage
import com.motranisoft.samt.i18n.localized
import kotlin.concurrent.thread
import kotlinx.coroutines.flow.distinctUntilChanged
import kotlinx.coroutines.flow.drop
import kotlinx.coroutines.flow.filterIsInstance
import kotlinx.coroutines.flow.map
import kotlinx.coroutines.launch
import kotlinx.coroutines.runBlocking
import org.json.JSONObject

private const val ACTION_REFRESH = "com.motranisoft.samt.widget.REFRESH"

/** The home screen widgets. Both are drawn together: they change at the same moments. */
object Widgets {
    /** Redraws after the app is used and after each change of the settings. */
    fun start(app: SamtApp) {
        app.registerActivityLifecycleCallbacks(object : Application.ActivityLifecycleCallbacks {
            override fun onActivityStopped(activity: Activity) = request(app)
            override fun onActivityResumed(activity: Activity) = Unit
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
                .drop(1)
                .collect { request(app) }
        }
    }

    private fun request(context: Context) {
        val app = context.applicationContext
        thread { refresh(app) }
    }

    /** Blocking. Does nothing when no widget is on the home screen. */
    @Synchronized
    fun refresh(context: Context) {
        runCatching {
            val app = context.applicationContext as SamtApp
            val manager = AppWidgetManager.getInstance(app) ?: return
            val prayers = manager.getAppWidgetIds(ComponentName(app, PrayerWidget::class.java))
            val calendars = manager.getAppWidgetIds(ComponentName(app, CalendarWidget::class.java))
            if (prayers.isEmpty() && calendars.isEmpty()) return

            val core = app.graph.core
            val settings = Settings.fromJson(core.request("settings.get") as JSONObject)
            val language = AppLanguage.fromSetting(settings.language)
            val views = WidgetViews(app.localized(language), language)
            if (!settings.setupCompleted) {
                if (prayers.isNotEmpty()) manager.updateAppWidget(prayers, views.prayersSetup())
                if (calendars.isNotEmpty()) manager.updateAppWidget(calendars, views.calendarSetup())
                return
            }

            val now = System.currentTimeMillis()
            val day = runBlocking { core.prayerDay(now) }
            if (prayers.isNotEmpty()) manager.updateAppWidget(prayers, views.prayers(day))
            if (calendars.isNotEmpty()) {
                val month = runBlocking { core.hijriMonth(null, now) }
                manager.updateAppWidget(calendars, views.calendar(month))
            }
            refreshLater(app, refreshAt(day))
        }.onFailure { AppLog.failure("widget", it) }
    }

    /** Without waking the phone: it is redrawn by the time somebody looks. */
    private fun refreshLater(context: Context, atMs: Long) {
        val alarms = context.getSystemService(AlarmManager::class.java) ?: return
        val intent = PendingIntent.getBroadcast(
            context,
            0,
            Intent(context, PrayerWidget::class.java).setAction(ACTION_REFRESH),
            PendingIntent.FLAG_IMMUTABLE or PendingIntent.FLAG_UPDATE_CURRENT,
        )
        val exact = Build.VERSION.SDK_INT < Build.VERSION_CODES.S || alarms.canScheduleExactAlarms()
        if (exact) alarms.setExact(AlarmManager.RTC, atMs, intent) else alarms.set(AlarmManager.RTC, atMs, intent)
    }
}

/** Android asks for a drawing: a widget was added, the phone started, or it is time. */
abstract class SamtWidget : AppWidgetProvider() {
    override fun onReceive(context: Context, intent: Intent) {
        if (intent.action != AppWidgetManager.ACTION_APPWIDGET_UPDATE && intent.action != ACTION_REFRESH) {
            return super.onReceive(context, intent)
        }
        val pending = goAsync()
        val app = context.applicationContext
        thread {
            try {
                Widgets.refresh(app)
            } finally {
                pending.finish()
            }
        }
    }
}

class PrayerWidget : SamtWidget()

class CalendarWidget : SamtWidget()
