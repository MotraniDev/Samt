package com.motranisoft.samt.feature.alerts

import android.content.Context
import com.motranisoft.samt.R
import com.motranisoft.samt.i18n.AppLanguage
import com.motranisoft.samt.i18n.localized
import com.motranisoft.samt.i18n.prayerNameRes

/** Shows and plays what a run found due. */
object AlertDelivery {
    fun deliver(
        context: Context,
        plan: AlertPlan,
        ring: List<PlannedAlert>,
        missed: List<PlannedAlert>,
        mayPlay: Boolean,
    ) {
        val strings = context.localized(AppLanguage.fromSetting(plan.language))
        AlertNotifications.createChannels(strings)
        if (missed.isNotEmpty() && plan.showMissed && !plan.muted) tellMissed(strings, missed)
        val headline = AlertScheduling.headline(ring)
        val adhan = AdhanService.playing.value || headline?.sound != null
        ring.filter { it.kind == AlertKind.Adhkar }.forEach { alert ->
            val (title, text) = alertText(strings, alert, plan.location)
            val channel = when {
                alert.quiet -> AlertNotifications.QUIET
                // Its own sound would fall over the Adhan.
                adhan -> AlertNotifications.PLAIN
                else -> AlertNotifications.ADHKAR
            }
            AlertNotifications.post(
                context,
                AlertNotifications.adhkarId(alert.collection),
                AlertNotifications.builder(strings, channel, title, text, "adhkar/${alert.collection}"),
            )
        }

        val alert = headline ?: return
        val (title, text) = alertText(strings, alert, plan.location)
        val sound = alert.sound
        if (sound != null && mayPlay) {
            val request = PlayRequest(sound, plan.volume, title, text, alert.banner, plan.language)
            if (AdhanService.start(context, request)) return
        }
        val channel = when {
            sound != null -> AlertNotifications.FALLBACK
            alert.quiet -> AlertNotifications.QUIET
            alert.banner -> AlertNotifications.BANNER
            else -> AlertNotifications.PLAIN
        }
        AlertNotifications.post(
            context,
            AlertNotifications.ID_PRAYER,
            AlertNotifications.builder(strings, channel, title, text, "today"),
        )
    }

    private fun tellMissed(strings: Context, missed: List<PlannedAlert>) {
        val lines = missed.joinToString("\n") {
            strings.getString(
                R.string.alerts_missed_line,
                strings.getString(prayerNameRes(it.prayer.orEmpty(), it.isIftar)),
                it.prayerTime.orEmpty(),
            )
        }
        AlertNotifications.post(
            strings,
            AlertNotifications.ID_MISSED,
            AlertNotifications.builder(
                strings,
                AlertNotifications.QUIET,
                strings.getString(R.string.alerts_missed_title),
                lines,
                "today",
            ),
        )
    }
}
