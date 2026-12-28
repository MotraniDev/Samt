package com.motranisoft.samt.feature.alerts

import java.nio.ByteBuffer
import java.nio.ByteOrder
import kotlin.math.PI
import kotlin.math.min
import kotlin.math.roundToInt
import kotlin.math.sin

const val SILENT_SOUND = "silent"

/** A sine note. */
data class Tone(val hertz: Double, val millis: Int)

sealed interface SoundSource {
    /** A recording copied from the desktop app at build time. */
    data class Asset(val path: String) : SoundSource

    /** The desktop app makes these cues itself; so does the phone, with the same notes. */
    data class Synth(val name: String, val tones: List<Tone>) : SoundSource
}

fun soundSource(id: String): SoundSource = when (id) {
    "phrase-takbir" -> SoundSource.Synth(id, listOf(Tone(523.25, 550), Tone(659.25, 650)))
    "soft-tone" -> SoundSource.Synth(id, listOf(Tone(523.25, 450)))
    else -> SoundSource.Asset("audio/$id.mp3")
}

const val TONE_RATE = 44_100
private const val TONE_LEVEL = 0.4
private const val FADE_SAMPLES = TONE_RATE / 100

/** A mono 16-bit WAV of the notes, each faded at its ends so it does not click. */
fun toneWav(tones: List<Tone>): ByteArray {
    val counts = tones.map { TONE_RATE * it.millis / 1000 }
    val dataBytes = counts.sum() * 2
    val out = ByteBuffer.allocate(44 + dataBytes).order(ByteOrder.LITTLE_ENDIAN)
    out.put("RIFF".toByteArray()).putInt(36 + dataBytes).put("WAVEfmt ".toByteArray())
    out.putInt(16).putShort(1).putShort(1).putInt(TONE_RATE).putInt(TONE_RATE * 2)
    out.putShort(2).putShort(16).put("data".toByteArray()).putInt(dataBytes)
    tones.zip(counts).forEach { (tone, count) ->
        for (i in 0 until count) {
            val fade = min(1.0, min(i, count - i).toDouble() / FADE_SAMPLES)
            val wave = sin(2 * PI * tone.hertz * i / TONE_RATE)
            out.putShort((wave * fade * TONE_LEVEL * Short.MAX_VALUE).roundToInt().toShort())
        }
    }
    return out.array()
}
