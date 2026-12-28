package com.motranisoft.samt.feature.alerts

import android.content.BroadcastReceiver
import android.content.Context
import android.content.Intent
import com.motranisoft.samt.feature.widget.Widgets
import kotlin.concurrent.thread

/** Runs [work] off the main thread and keeps the phone awake for it. */
private fun BroadcastReceiver.inBackground(context: Context, work: (Context) -> Unit) {
    val pending = goAsync()
    val app = context.applicationContext
    thread {
        try {
            work(app)
        } finally {
            pending.finish()
        }
    }
}

/** An alarm of the window went off. Which one does not matter: the run finds what is due. */
class AlarmReceiver : BroadcastReceiver() {
    override fun onReceive(context: Context, intent: Intent) =
        inBackground(context) {
            AlertScheduler.run(it)
            Widgets.refresh(it)
        }
}

/** Boot, update, a change of clock or time zone, or exact alarms allowed again. */
class RescheduleReceiver : BroadcastReceiver() {
    override fun onReceive(context: Context, intent: Intent) {
        if (intent.action !in ACTIONS) return
        val mayPlay = intent.action != Intent.ACTION_BOOT_COMPLETED
        inBackground(context) {
            AlertScheduler.run(it, mayPlay)
            Widgets.refresh(it)
        }
    }

    private companion object {
        val ACTIONS = setOf(
            Intent.ACTION_BOOT_COMPLETED,
            Intent.ACTION_MY_PACKAGE_REPLACED,
            Intent.ACTION_TIME_CHANGED,
            Intent.ACTION_TIMEZONE_CHANGED,
            "android.app.action.SCHEDULE_EXACT_ALARM_PERMISSION_STATE_CHANGED",
        )
    }
}
