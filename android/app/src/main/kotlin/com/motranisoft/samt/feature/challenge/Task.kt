package com.motranisoft.samt.feature.challenge

import androidx.annotation.StringRes
import com.motranisoft.samt.R

/** The daily tasks, in the order they are listed. */
enum class Task(val id: String, @StringRes val title: Int) {
    Fajr("fajr", R.string.prayer_fajr),
    Dhuhr("dhuhr", R.string.prayer_dhuhr),
    Asr("asr", R.string.prayer_asr),
    Maghrib("maghrib", R.string.prayer_maghrib),
    Isha("isha", R.string.prayer_isha),
    AdhkarMorning("adhkar_morning", R.string.challenge_task_adhkar_morning),
    AdhkarEvening("adhkar_evening", R.string.challenge_task_adhkar_evening),
    Tasbih("tasbih", R.string.challenge_task_tasbih),
    Istighfar("istighfar", R.string.challenge_task_istighfar),
    Wird("wird", R.string.challenge_task_wird),
    ;

    val isPrayer get() = ordinal <= Isha.ordinal

    companion object {
        fun of(id: String): Task = entries.first { it.id == id }
    }
}

/** What the Tasbih counter counts. [task] is null for the free counter. */
enum class CounterMode(val id: String, val task: Task?) {
    Tasbih("tasbih", Task.Tasbih),
    Istighfar("istighfar", Task.Istighfar),
    Free("free", null),
}
