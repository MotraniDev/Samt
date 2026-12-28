package com.motranisoft.samt.feature.location

import android.Manifest
import android.annotation.SuppressLint
import android.content.Context
import android.content.pm.PackageManager
import android.location.Location
import android.location.LocationManager
import android.os.Build
import android.os.CancellationSignal
import android.os.SystemClock
import androidx.core.content.ContextCompat
import androidx.core.location.LocationManagerCompat
import kotlin.coroutines.resume
import kotlinx.coroutines.channels.Channel
import kotlinx.coroutines.coroutineScope
import kotlinx.coroutines.launch
import kotlinx.coroutines.suspendCancellableCoroutine
import kotlinx.coroutines.withTimeoutOrNull

sealed interface Fix {
    data class Found(val latitude: Double, val longitude: Double) : Fix
    data object Off : Fix
    data object NotFound : Fix
}

fun Context.mayUseLocation(): Boolean = ContextCompat.checkSelfPermission(
    this,
    Manifest.permission.ACCESS_COARSE_LOCATION,
) == PackageManager.PERMISSION_GRANTED

/** A rough position is enough for prayer times: the coarse permission is all we ask. */
@SuppressLint("MissingPermission")
suspend fun Context.findLocation(timeoutMs: Long = 20_000): Fix {
    if (!mayUseLocation()) return Fix.NotFound
    val manager = getSystemService(Context.LOCATION_SERVICE) as LocationManager
    if (!LocationManagerCompat.isLocationEnabled(manager)) return Fix.Off

    // Before Android 12 the GPS provider asks for the fine permission.
    val wanted = if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.S) {
        listOf(LocationManager.FUSED_PROVIDER, LocationManager.NETWORK_PROVIDER, LocationManager.GPS_PROVIDER)
    } else {
        listOf(LocationManager.NETWORK_PROVIDER)
    }
    val providers = wanted.filter { it in manager.allProviders && manager.isProviderEnabled(it) }
    val last = (providers + LocationManager.PASSIVE_PROVIDER)
        .filter { it in manager.allProviders }
        .mapNotNull { runCatching { manager.getLastKnownLocation(it) }.getOrNull() }
        .maxByOrNull { it.elapsedRealtimeNanos }

    fun Location.ageMs() = (SystemClock.elapsedRealtimeNanos() - elapsedRealtimeNanos) / 1_000_000
    fun Location.fix() = Fix.Found(latitude, longitude)
    if (last != null && last.ageMs() < 10 * 60_000) return last.fix()

    // Offline, one provider may never answer: ask them all and take the first.
    val fresh = withTimeoutOrNull(timeoutMs) {
        coroutineScope {
            val answers = Channel<Location?>(Channel.UNLIMITED)
            val asking = providers.map { launch { answers.send(current(manager, it)) } }
            var found: Location? = null
            var waiting = asking.size
            while (found == null && waiting > 0) {
                found = answers.receive()
                waiting--
            }
            asking.forEach { it.cancel() }
            found
        }
    }
    return (fresh ?: last?.takeIf { it.ageMs() < 24 * 60 * 60_000 })?.fix() ?: Fix.NotFound
}

@SuppressLint("MissingPermission")
private suspend fun Context.current(manager: LocationManager, provider: String): Location? =
    suspendCancellableCoroutine { waiting ->
        val cancel = CancellationSignal()
        waiting.invokeOnCancellation { cancel.cancel() }
        try {
            LocationManagerCompat.getCurrentLocation(
                manager,
                provider,
                cancel,
                ContextCompat.getMainExecutor(this),
            ) { waiting.resume(it) }
        } catch (e: SecurityException) {
            waiting.resume(null)
        }
    }
