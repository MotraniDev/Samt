package com.motranisoft.samt.feature.alerts

import com.motranisoft.samt.core.Core
import java.nio.ByteBuffer
import java.nio.ByteOrder
import java.time.OffsetDateTime
import org.json.JSONObject
import org.junit.Assert.assertEquals
import org.junit.Assert.assertTrue
import org.junit.Rule
import org.junit.Test
import org.junit.rules.TemporaryFolder

/** The models against the real bridge, and the small pure rules of the feature. */
class AlertSupportTest {
    @get:Rule
    val folder = TemporaryFolder()

    private val core by lazy { Core(folder.root.resolve("settings.json").absolutePath) }

    private fun ready() {
        core.request("settings.update", JSONObject().put("setupCompleted", true))
    }

    private val defaults by lazy {
        AlertChoices.fromJson(core.request("alerts.get") as JSONObject)
    }

    @Test
    fun `the choices and the plan of the bridge are read`() {
        ready()
        assertEquals(setOf("Fajr", "Dhuhr", "Asr", "Maghrib", "Isha"), defaults.atPrayer.prayers)
        assertEquals(mapOf("Fajr" to 30), defaults.prayerMinutes)
        assertEquals(15, defaults.minutes)
        assertEquals(null, defaults.fridayTime)

        val now = OffsetDateTime.parse("2026-12-28T00:00:00+01:00").toInstant().toEpochMilli()
        val plan = core.alertPlan(now, sinceMs = now, days = 1)
        assertEquals(10, plan.alerts.size)
        val first = plan.alerts.first()
        assertEquals(AlertKind.Before, first.kind)
        assertEquals(null, first.sound)
        assertEquals(30, first.minutes)
        assertEquals("adhan-alaqsa", plan.alerts[1].sound)
        assertEquals("ar", plan.language)
    }

    @Test
    fun `everything allowed has no problem`() {
        assertEquals(emptyList<AlertProblem>(), problems(PhoneState(), defaults))
    }

    @Test
    fun `what stops the Adhan is named`() {
        val broken = PhoneState(
            notificationsAllowed = false, exactAllowed = false, alarmVolume = 0, totalSilence = true,
        )
        assertEquals(
            listOf(
                AlertProblem.Notifications, AlertProblem.ExactAlarms, AlertProblem.Muted,
                AlertProblem.AppVolume, AlertProblem.AlarmVolume, AlertProblem.DoNotDisturb,
            ),
            problems(broken, defaults.copy(muted = true, volume = 0)),
        )
        assertEquals(
            listOf(AlertProblem.BlockedChannel),
            problems(PhoneState(channelBlocked = true), defaults),
        )
    }

    @Test
    fun `without sound the phone's volume does not matter`() {
        val silent = defaults.copy(adhanSound = "silent")
        assertEquals(emptyList<AlertProblem>(), problems(PhoneState(alarmVolume = 0, totalSilence = true), silent))
    }

    @Test
    fun `minutes step to the next multiple of five`() {
        assertEquals(20, stepMinutes(15, up = true))
        assertEquals(20, stepMinutes(17, up = true))
        assertEquals(15, stepMinutes(17, up = false))
        assertEquals(5, stepMinutes(5, up = false))
        assertEquals(180, stepMinutes(180, up = true))
    }

    @Test
    fun `a tone is a playable wave of its length`() {
        val wav = toneWav(listOf(Tone(440.0, 500), Tone(660.0, 500)))
        assertEquals("RIFF", String(wav, 0, 4))
        assertEquals("WAVE", String(wav, 8, 4))
        val data = ByteBuffer.wrap(wav, 40, 4).order(ByteOrder.LITTLE_ENDIAN).int
        assertEquals(TONE_RATE * 2, data)
        assertEquals(44 + data, wav.size)
        assertTrue(wav.drop(44).any { it.toInt() != 0 })
    }

    @Test
    fun `every offered sound can be played`() {
        ADHAN_CHOICES.map { it.id }.filter { it != "silent" }.forEach {
            assertTrue(it, soundSource(it) is SoundSource.Asset)
        }
        assertEquals(SoundSource.Asset("audio/phrase-hayya-alas-salah.mp3"), soundSource("phrase-hayya-alas-salah"))
        assertTrue(soundSource("phrase-takbir") is SoundSource.Synth)
        assertTrue(soundSource("soft-tone") is SoundSource.Synth)
    }
}
