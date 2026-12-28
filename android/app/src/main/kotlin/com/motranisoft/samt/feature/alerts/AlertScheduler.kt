package com.motranisoft.samt.feature.alerts

import android.annotation.SuppressLint
import android.app.AlarmManager
import android.app.Application
import android.app.PendingIntent
import android.content.Context
import android.content.Intent
import android.os.Build
import android.util.Log
import com.motranisoft.samt.SamtApp
import com.motranisoft.samt.core.AppLog
import java.util.concurrent.Executors

private const val TAG = "SamtAlerts"

/** Android 12 and later let the user refuse alarms at an exact time. */
fun Context.canScheduleExact(): Boolean =
    Build.VERSION.SDK_INT < Build.VERSION_CODES.S ||
        getSystemService(AlarmManager::class.java).canScheduleExactAlarms()

/** Turns the decisions of [AlertScheduling] into alarms and notifications. */
object AlertScheduler {
    private const val PREFERENCES = "samt_alerts"
    private const val MEMORY = "memory"

    private val lock = Any()
    private val executor = Executors.newSingleThreadExecutor()

    /** A run soon, off the caller's thread. */
    fun request(context: Context) {
        val app = context.applicationContext as Application
        executor.execute { run(app) }
    }

    /**
     * After the data was replaced whole: what was armed belongs to the old data, and must
     * not ring or be reported missed. Then a run as usual.
     */
    @SuppressLint("ApplySharedPref")
    fun rearm(context: Context) {
        val app = context.applicationContext as Application
        executor.execute {
            synchronized(lock) {
                val preferences = app.getSharedPreferences(PREFERENCES, Context.MODE_PRIVATE)
                val memory = AlarmMemory.fromJson(preferences.getString(MEMORY, null))
                preferences.edit().putString(MEMORY, memory.disarmed().toJson()).commit()
            }
            run(app)
        }
    }

    /**
     * Rings what is due, then sets the alarms ahead. Safe to call at any time and more
     * than once. [mayPlay] is false after a boot: Android does not let audio start there.
     * Blocking.
     */
    @SuppressLint("ApplySharedPref")
    fun run(context: Context, mayPlay: Boolean = true) {
        val app = context.applicationContext as SamtApp
        synchronized(lock) {
            try {
                val now = System.currentTimeMillis()
                val plan = app.graph.core.alertPlan(now, sinceMs = now - AlertScheduling.LOOK_BACK_MS)
                val preferences = app.getSharedPreferences(PREFERENCES, Context.MODE_PRIVATE)
                val memory = AlarmMemory.fromJson(preferences.getString(MEMORY, null))
                val decision = AlertScheduling.decide(now, plan.alerts, memory)
                // Written before anything sounds, so that nothing sounds twice.
                preferences.edit().putString(MEMORY, decision.memory.toJson()).commit()
                setAlarms(app, decision)
                AlertDelivery.deliver(app, plan, decision.ring, decision.missed, mayPlay)
                // Runs often: only what rang or was missed is worth a line.
                if (decision.ring.isNotEmpty() || decision.missed.isNotEmpty()) {
                    AppLog.line(
                        "alerts: ring=${decision.ring.size} missed=${decision.missed.size} " +
                            "set=${decision.set.size} exact=${app.canScheduleExact()} mayPlay=$mayPlay",
                    )
                }
            } catch (e: Exception) {
                Log.e(TAG, "the alerts could not be scheduled", e)
                AppLog.failure("alerts not scheduled", e)
            }
        }
    }

    private fun alarmIntent(context: Context, requestCode: Int, flags: Int): PendingIntent? =
        PendingIntent.getBroadcast(
            context,
            requestCode,
            Intent(context, AlarmReceiver::class.java),
            flags or PendingIntent.FLAG_IMMUTABLE,
        )

    private fun setAlarms(context: Context, decision: Decision) {
        val alarms = context.getSystemService(AlarmManager::class.java)
        decision.cancel.forEach { code ->
            alarmIntent(context, code, PendingIntent.FLAG_NO_CREATE)?.let(alarms::cancel)
        }
        val exact = context.canScheduleExact()
        decision.set.forEach { (code, alert) ->
            val fire = alarmIntent(context, code, PendingIntent.FLAG_UPDATE_CURRENT) ?: return@forEach
            fun inexact() = alarms.setAndAllowWhileIdle(AlarmManager.RTC_WAKEUP, alert.atMs, fire)
            try {
                when {
                    !exact -> inexact()
                    // The alarm clock kind is the one Doze never delays.
                    alert.kind == AlertKind.Prayer -> alarms.setAlarmClock(
                        AlarmManager.AlarmClockInfo(alert.atMs, openApp(context, "today")),
                        fire,
                    )
                    else -> alarms.setExactAndAllowWhileIdle(AlarmManager.RTC_WAKEUP, alert.atMs, fire)
                }
            } catch (e: SecurityException) {
                inexact()
            }
        }
    }
}
