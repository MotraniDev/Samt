package com.motranisoft.samt.feature.alerts

import androidx.annotation.StringRes
import com.motranisoft.samt.R

/** A sound that can be chosen. The ids are those of the desktop library. */
data class SoundChoice(val id: String, @StringRes val name: Int)

val ADHAN_CHOICES = listOf(
    SoundChoice("adhan-alaqsa", R.string.alerts_sound_alaqsa),
    SoundChoice("adhan-egypt", R.string.alerts_sound_egypt),
    SoundChoice("adhan-abdul-basit", R.string.alerts_sound_abdul_basit),
    SoundChoice("adhan-abdul-ghaffar", R.string.alerts_sound_abdul_ghaffar),
    SoundChoice("adhan-abdul-hakam", R.string.alerts_sound_abdul_hakam),
    SoundChoice(SILENT_SOUND, R.string.alerts_sound_silent),
)

val PRE_ALERT_CHOICES = listOf(
    SoundChoice("phrase-takbir", R.string.alerts_sound_takbir),
    SoundChoice("phrase-hayya-alas-salah", R.string.alerts_sound_hayya),
    SoundChoice("soft-tone", R.string.alerts_sound_soft),
    SoundChoice(SILENT_SOUND, R.string.alerts_sound_silent),
)
