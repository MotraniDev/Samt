package com.motranisoft.samt.feature.alerts

/** What the phone allows, as far as the app can know. */
data class PhoneState(
    val notificationsAllowed: Boolean = true,
    /** The user switched off the prayer notifications in the phone's settings. */
    val channelBlocked: Boolean = false,
    val exactAllowed: Boolean = true,
    val alarmVolume: Int = 1,
    /** Do Not Disturb that silences alarms too. */
    val totalSilence: Boolean = false,
    /** The phone may stop the app to save power, which can delay the Adhan. */
    val batteryRestricted: Boolean = false,
)

/** Why the Adhan would not be heard, or come on time. */
enum class AlertProblem {
    Notifications, BlockedChannel, ExactAlarms, Muted, AppVolume, AlarmVolume, DoNotDisturb,
}

fun AlertChoices.wantsSound(): Boolean =
    (atPrayer.enabled && atPrayer.sound && adhanSound != SILENT_SOUND) ||
        (before.enabled && before.sound && preAlertSound != SILENT_SOUND)

fun problems(phone: PhoneState, choices: AlertChoices): List<AlertProblem> {
    val sound = choices.wantsSound()
    return listOfNotNull(
        AlertProblem.Notifications.takeIf { !phone.notificationsAllowed },
        AlertProblem.BlockedChannel.takeIf { phone.notificationsAllowed && phone.channelBlocked },
        AlertProblem.ExactAlarms.takeIf { !phone.exactAllowed },
        AlertProblem.Muted.takeIf { choices.muted },
        AlertProblem.AppVolume.takeIf { sound && choices.volume == 0 },
        AlertProblem.AlarmVolume.takeIf { sound && phone.alarmVolume == 0 },
        AlertProblem.DoNotDisturb.takeIf { sound && phone.totalSilence },
    )
}

/** The next multiple of five above or below, within 5 to 180 minutes. */
fun stepMinutes(minutes: Int, up: Boolean): Int {
    val next = if (up) (minutes / 5 + 1) * 5 else (minutes - 1) / 5 * 5
    return next.coerceIn(5, 180)
}
