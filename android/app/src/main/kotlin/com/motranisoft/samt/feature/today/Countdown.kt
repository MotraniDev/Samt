package com.motranisoft.samt.feature.today

import com.motranisoft.samt.core.PrayerDay
import java.util.Locale

/** The arithmetic of the Today screen, apart from Compose so it can be tested. */
object Countdown {
    /** `HH:MM:SS` with 0-9, never negative. Seconds are floored, as on the desktop. */
    fun format(remainingMs: Long): String {
        val seconds = remainingMs.coerceAtLeast(0) / 1000
        return String.format(Locale.ROOT, "%02d:%02d:%02d", seconds / 3600, seconds / 60 % 60, seconds % 60)
    }

    /** How far [nowMs] is from the previous prayer to the next, between 0 and 1. */
    fun progress(previousMs: Long, nextMs: Long, nowMs: Long): Float {
        val total = nextMs - previousMs
        if (total <= 0) return 1f
        return ((nowMs - previousMs).toFloat() / total).coerceIn(0f, 1f)
    }

    /** The last ten minutes before the Adhan. */
    fun isFinalStretch(remainingMs: Long): Boolean = remainingMs in 1..10 * 60_000L

    /**
     * Whether [day] must be asked again: the next prayer arrived, the day of the location
     * ended, or the clock was set back.
     */
    fun isStale(day: PrayerDay, nowMs: Long): Boolean =
        nowMs >= day.dayEndsAtMs ||
            (day.next != null && nowMs >= day.next.epochMs) ||
            nowMs < day.computedAtMs - 60_000
}
