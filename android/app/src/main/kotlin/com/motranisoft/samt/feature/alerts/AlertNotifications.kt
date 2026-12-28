package com.motranisoft.samt.feature.alerts

import android.annotation.SuppressLint
import android.app.PendingIntent
import android.content.Context
import android.content.Intent
import androidx.core.app.NotificationChannelCompat
import androidx.core.app.NotificationCompat
import androidx.core.app.NotificationManagerCompat
import com.motranisoft.samt.MainActivity
import com.motranisoft.samt.R
import com.motranisoft.samt.i18n.latin
import com.motranisoft.samt.i18n.prayerNameRes
import com.motranisoft.samt.nav.OpenRequests

/** Opens the app on `today` or `adhkar/<slug>`. */
fun openApp(context: Context, target: String): PendingIntent = PendingIntent.getActivity(
    context,
    // Extras do not tell intents apart, so each target has its own code.
    target.hashCode(),
    Intent(context, MainActivity::class.java)
        .addFlags(Intent.FLAG_ACTIVITY_NEW_TASK or Intent.FLAG_ACTIVITY_SINGLE_TOP or Intent.FLAG_ACTIVITY_CLEAR_TOP)
        .putExtra(OpenRequests.EXTRA, target),
    PendingIntent.FLAG_UPDATE_CURRENT or PendingIntent.FLAG_IMMUTABLE,
)

object AlertNotifications {
    /** Over other apps, silent: the sound is the player's. */
    const val BANNER = "alerts_banner"
    const val PLAIN = "alerts_plain"
    const val ADHKAR = "alerts_adhkar"

    /** Missed alerts, and everything while muted. */
    const val QUIET = "alerts_quiet"

    /** The Adhan could not be played: the phone's own sound says it is time. */
    const val FALLBACK = "alerts_fallback"

    const val ID_PRAYER = 100
    const val ID_PLAYING = 101
    const val ID_MISSED = 102
    private const val ID_ADHKAR_MORNING = 103
    private const val ID_ADHKAR_EVENING = 104

    fun adhkarId(collection: String?) =
        if (collection == "evening") ID_ADHKAR_EVENING else ID_ADHKAR_MORNING

    /** [strings] is in the app's language; making a channel again only renames it. */
    fun createChannels(strings: Context) {
        fun channel(id: String, importance: Int, name: Int) =
            NotificationChannelCompat.Builder(id, importance).setName(strings.getString(name))
        NotificationManagerCompat.from(strings).createNotificationChannelsCompat(
            listOf(
                channel(BANNER, NotificationManagerCompat.IMPORTANCE_HIGH, R.string.alerts_channel_banner)
                    .setSound(null, null)
                    // Without sound or vibration Android shows no banner.
                    .setVibrationEnabled(true)
                    .build(),
                channel(PLAIN, NotificationManagerCompat.IMPORTANCE_DEFAULT, R.string.alerts_channel_plain)
                    .setSound(null, null)
                    .setVibrationEnabled(false)
                    .build(),
                channel(ADHKAR, NotificationManagerCompat.IMPORTANCE_DEFAULT, R.string.alerts_channel_adhkar)
                    .build(),
                channel(QUIET, NotificationManagerCompat.IMPORTANCE_LOW, R.string.alerts_channel_quiet).build(),
                channel(FALLBACK, NotificationManagerCompat.IMPORTANCE_HIGH, R.string.alerts_channel_fallback)
                    .build(),
            ),
        )
    }

    fun builder(context: Context, channel: String, title: String, text: String, open: String) =
        NotificationCompat.Builder(context, channel)
            .setSmallIcon(R.drawable.ic_alerts)
            .setContentTitle(title)
            .setContentText(text)
            .setStyle(NotificationCompat.BigTextStyle().bigText(text))
            .setContentIntent(openApp(context, open))
            .setAutoCancel(true)

    /** Without the permission this does nothing; the Alerts screen says so. */
    @SuppressLint("MissingPermission")
    fun post(context: Context, id: Int, notification: NotificationCompat.Builder) {
        val manager = NotificationManagerCompat.from(context)
        if (manager.areNotificationsEnabled()) manager.notify(id, notification.build())
    }
}

/** What the notification of an alert says, in the language of [strings]. */
fun alertText(strings: Context, alert: PlannedAlert, location: String): Pair<String, String> {
    if (alert.kind == AlertKind.Adhkar) {
        val title = if (alert.collection == "evening") {
            R.string.alerts_notify_evening
        } else {
            R.string.alerts_notify_morning
        }
        return strings.getString(title) to strings.getString(R.string.alerts_notify_adhkar_text)
    }
    val prayer = strings.getString(prayerNameRes(alert.prayer.orEmpty(), alert.isIftar))
    val title = if (alert.kind == AlertKind.Prayer) {
        strings.getString(R.string.alerts_notify_prayer, prayer)
    } else {
        val minutes = alert.minutes ?: 0
        strings.resources.getQuantityString(R.plurals.alerts_notify_before, minutes, prayer, minutes.latin())
    }
    return title to strings.getString(R.string.alerts_notify_at, alert.prayerTime.orEmpty(), location)
}
