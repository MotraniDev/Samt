package com.motranisoft.samt.feature.challenge

import android.content.Context
import android.media.AudioAttributes
import android.media.AudioFormat
import android.media.AudioManager
import android.media.AudioTrack
import android.os.Handler
import android.os.Looper
import kotlin.math.PI
import kotlin.math.exp
import kotlin.math.roundToInt
import kotlin.math.sin

/**
 * The two reward tones, made here: one soft note each, no melody and no sound files. They
 * go out as a system sound and only when the ringer is on.
 */
object Tones {
    const val RATE = 22050

    /** A finished task, and then the daily goal, a badge or a challenge. */
    private val small by lazy { soft(frequency = 784.0, millis = 220) }
    private val large by lazy { soft(frequency = 523.25, millis = 900) }

    /** A sine with a little of its octave: a short rise, then a decay to silence. */
    fun soft(frequency: Double, millis: Int): ShortArray {
        val count = RATE * millis / 1000
        val attack = RATE * 15 / 1000
        val release = RATE * 30 / 1000
        return ShortArray(count) { i ->
            val time = i.toDouble() / RATE
            val rise = minOf(1.0, i.toDouble() / attack)
            val fall = minOf(1.0, (count - 1 - i).toDouble() / release)
            val decay = exp(-4.0 * i / count)
            val wave = sin(2 * PI * frequency * time) + 0.18 * sin(4 * PI * frequency * time)
            (wave * rise * fall * decay * 0.28 * Short.MAX_VALUE).roundToInt().toShort()
        }
    }

    /** Silent and vibrate modes are respected. A phone that cannot play says nothing. */
    fun play(context: Context, big: Boolean) {
        val audio = context.getSystemService(Context.AUDIO_SERVICE) as? AudioManager ?: return
        if (audio.ringerMode != AudioManager.RINGER_MODE_NORMAL) return
        runCatching {
            val samples = if (big) large else small
            val track = AudioTrack.Builder()
                .setAudioAttributes(
                    AudioAttributes.Builder()
                        .setUsage(AudioAttributes.USAGE_ASSISTANCE_SONIFICATION)
                        .setContentType(AudioAttributes.CONTENT_TYPE_SONIFICATION)
                        .build(),
                )
                .setAudioFormat(
                    AudioFormat.Builder()
                        .setEncoding(AudioFormat.ENCODING_PCM_16BIT)
                        .setSampleRate(RATE)
                        .setChannelMask(AudioFormat.CHANNEL_OUT_MONO)
                        .build(),
                )
                .setTransferMode(AudioTrack.MODE_STATIC)
                .setBufferSizeInBytes(samples.size * 2)
                .build()
            track.write(samples, 0, samples.size)
            track.play()
            Handler(Looper.getMainLooper()).postDelayed(
                { runCatching { track.release() } },
                samples.size * 1000L / RATE + 200,
            )
        }
    }
}
