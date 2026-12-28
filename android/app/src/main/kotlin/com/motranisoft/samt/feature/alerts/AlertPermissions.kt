package com.motranisoft.samt.feature.alerts

import android.Manifest
import android.app.Activity
import android.app.NotificationManager
import android.content.Context
import android.content.ContextWrapper
import android.content.Intent
import android.content.pm.PackageManager
import android.media.AudioManager
import android.net.Uri
import android.os.Build
import android.os.PowerManager
import android.provider.Settings
import androidx.activity.compose.rememberLauncherForActivityResult
import androidx.activity.result.contract.ActivityResultContracts
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.platform.LocalContext
import androidx.core.app.ActivityCompat
import androidx.core.app.NotificationManagerCompat
import androidx.lifecycle.compose.LifecycleResumeEffect

fun readPhoneState(context: Context): PhoneState {
    val notifications = NotificationManagerCompat.from(context)
    return PhoneState(
        notificationsAllowed = notifications.areNotificationsEnabled(),
        channelBlocked = listOf(AlertNotifications.BANNER, AlertNotifications.PLAIN).any {
            notifications.getNotificationChannelCompat(it)?.importance == NotificationManagerCompat.IMPORTANCE_NONE
        },
        exactAllowed = context.canScheduleExact(),
        alarmVolume = context.getSystemService(AudioManager::class.java)
            .getStreamVolume(AudioManager.STREAM_ALARM),
        totalSilence = context.getSystemService(NotificationManager::class.java)
            .currentInterruptionFilter == NotificationManager.INTERRUPTION_FILTER_NONE,
        batteryRestricted = !context.getSystemService(PowerManager::class.java)
            .isIgnoringBatteryOptimizations(context.packageName),
    )
}

/** Read again each time the screen comes back, as from the phone's settings. */
@Composable
fun rememberPhoneState(): PhoneState {
    val context = LocalContext.current
    var state by remember { mutableStateOf(readPhoneState(context)) }
    LifecycleResumeEffect(Unit) {
        state = readPhoneState(context)
        onPauseOrDispose {}
    }
    return state
}

private tailrec fun Context.activity(): Activity? = when (this) {
    is Activity -> this
    is ContextWrapper -> baseContext.activity()
    else -> null
}

/** Opens a page of the phone's settings; some phones miss some of them. */
private fun Context.open(intent: Intent) {
    runCatching { startActivity(intent) }
}

private fun Context.packageUri() = Uri.fromParts("package", packageName, null)

fun Context.openNotificationSettings() = open(
    Intent(Settings.ACTION_APP_NOTIFICATION_SETTINGS).putExtra(Settings.EXTRA_APP_PACKAGE, packageName),
)

fun Context.openExactAlarmSettings() {
    if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.S) {
        open(Intent(Settings.ACTION_REQUEST_SCHEDULE_EXACT_ALARM, packageUri()))
    }
}

fun Context.openSoundSettings() = open(Intent(Settings.ACTION_SOUND_SETTINGS))

fun Context.openBatterySettings() = open(Intent(Settings.ACTION_IGNORE_BATTERY_OPTIMIZATION_SETTINGS))

/**
 * Asks for the right to notify. Once Android no longer shows the question, the settings
 * page is opened instead. The question pauses the screen, so [rememberPhoneState] sees
 * the answer.
 */
@Composable
fun rememberNotificationRequest(): () -> Unit {
    val context = LocalContext.current
    val launcher = rememberLauncherForActivityResult(ActivityResultContracts.RequestPermission()) { granted ->
        val activity = context.activity()
        if (!granted && activity != null && Build.VERSION.SDK_INT >= Build.VERSION_CODES.TIRAMISU &&
            !ActivityCompat.shouldShowRequestPermissionRationale(activity, Manifest.permission.POST_NOTIFICATIONS)
        ) {
            context.openNotificationSettings()
        }
    }
    return {
        if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.TIRAMISU &&
            context.checkSelfPermission(Manifest.permission.POST_NOTIFICATIONS) !=
            PackageManager.PERMISSION_GRANTED
        ) {
            launcher.launch(Manifest.permission.POST_NOTIFICATIONS)
        } else {
            context.openNotificationSettings()
        }
    }
}
