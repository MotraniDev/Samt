package com.motranisoft.samt.feature.alerts

import android.app.Notification
import android.app.PendingIntent
import android.app.Service
import android.content.Context
import android.content.Intent
import android.content.pm.ServiceInfo
import android.media.AudioAttributes
import android.media.AudioFocusRequest
import android.media.AudioManager
import android.media.MediaPlayer
import android.os.Build
import android.os.Handler
import android.os.IBinder
import android.os.Looper
import android.os.PowerManager
import android.util.Log
import androidx.core.app.NotificationCompat
import androidx.core.app.NotificationManagerCompat
import androidx.core.app.ServiceCompat
import androidx.core.content.ContextCompat
import com.motranisoft.samt.core.AppLog
import com.motranisoft.samt.R
import com.motranisoft.samt.i18n.AppLanguage
import com.motranisoft.samt.i18n.localized
import java.io.File
import kotlinx.coroutines.flow.MutableStateFlow
import kotlinx.coroutines.flow.StateFlow
import kotlinx.coroutines.flow.asStateFlow

/** One sound to play, with the words of its notification. */
data class PlayRequest(
    val sound: String,
    /** 0 to 100, of the phone's alarm volume. */
    val volume: Int,
    val title: String,
    val text: String,
    val banner: Boolean,
    val language: String,
    /** A test leaves no notification behind. */
    val test: Boolean = false,
)

/** A recording that never reports its end is cut here. */
private const val SAFETY_TIMEOUT_MS = 10 * 60_000L
private const val FOCUS_RETRY_MS = 1_000L
private const val TAG = "SamtAlerts"

/**
 * Plays the Adhan, or the cue before a prayer, as an alarm: it is heard when the ringer is
 * silent, at the alarm volume, and Do Not Disturb decides with its own "alarms" switch.
 * It stops on Stop, on a swipe of the notification, on a phone call and when another app
 * takes the sound.
 */
class AdhanService : Service() {
    private val handler = Handler(Looper.getMainLooper())
    private val audio by lazy { getSystemService(AudioManager::class.java) }
    private val timeout = Runnable { finish() }
    private var request: PlayRequest? = null
    private var player: MediaPlayer? = null
    private var focus: AudioFocusRequest? = null
    private var modeListener: Any? = null

    override fun onBind(intent: Intent?): IBinder? = null

    override fun onStartCommand(intent: Intent?, flags: Int, startId: Int): Int {
        val next = intent?.takeIf { it.action == ACTION_PLAY }?.let(::read)
        if (next == null) {
            stopSelf()
            return START_NOT_STICKY
        }
        release()
        request = next
        val strings = localized(AppLanguage.fromSetting(next.language))
        // A notification on a channel that does not exist yet would crash the service.
        AlertNotifications.createChannels(strings)
        try {
            ServiceCompat.startForeground(
                this,
                AlertNotifications.ID_PLAYING,
                playingNotification(strings, next),
                if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.Q) {
                    ServiceInfo.FOREGROUND_SERVICE_TYPE_MEDIA_PLAYBACK
                } else {
                    0
                },
            )
        } catch (e: Exception) {
            Log.w(TAG, "the player may not run now", e)
            AppLog.failure("adhan may not run now", e)
            keepNotification(next, AlertNotifications.FALLBACK)
            stopSelf()
            return START_NOT_STICKY
        }
        NotificationManagerCompat.from(this).cancel(AlertNotifications.ID_PRAYER)
        if (!play(next)) finish()
        return START_NOT_STICKY
    }

    override fun onDestroy() {
        release()
        super.onDestroy()
    }

    private fun playingNotification(strings: Context, request: PlayRequest): Notification {
        val stop = PendingIntent.getService(
            this,
            0,
            Intent(this, AdhanService::class.java).setAction(ACTION_STOP),
            PendingIntent.FLAG_UPDATE_CURRENT or PendingIntent.FLAG_IMMUTABLE,
        )
        val channel = if (request.banner) AlertNotifications.BANNER else AlertNotifications.PLAIN
        return AlertNotifications.builder(strings, channel, request.title, request.text, "today")
            .setCategory(NotificationCompat.CATEGORY_ALARM)
            .setForegroundServiceBehavior(NotificationCompat.FOREGROUND_SERVICE_IMMEDIATE)
            .addAction(R.drawable.ic_alerts_stop, strings.getString(R.string.alerts_stop), stop)
            .setDeleteIntent(stop)
            .setAutoCancel(false)
            .build()
    }

    private fun keepNotification(request: PlayRequest, channel: String) {
        val strings = localized(AppLanguage.fromSetting(request.language))
        AlertNotifications.post(
            this,
            AlertNotifications.ID_PRAYER,
            AlertNotifications.builder(strings, channel, request.title, request.text, "today")
                .setOnlyAlertOnce(true),
        )
    }

    /** False during a call, or when the sound cannot be read. */
    private fun play(request: PlayRequest): Boolean {
        if (audio.mode != AudioManager.MODE_NORMAL) return false
        val attributes = AudioAttributes.Builder()
            .setUsage(AudioAttributes.USAGE_ALARM)
            .setContentType(AudioAttributes.CONTENT_TYPE_MUSIC)
            .build()
        val asked = AudioFocusRequest.Builder(AudioManager.AUDIOFOCUS_GAIN_TRANSIENT)
            .setAudioAttributes(attributes)
            .setOnAudioFocusChangeListener({ change ->
                if (change == AudioManager.AUDIOFOCUS_LOSS ||
                    change == AudioManager.AUDIOFOCUS_LOSS_TRANSIENT
                ) {
                    finish()
                }
            }, handler)
            .build()
        askForFocus(asked)
        watchForCall()

        val media = MediaPlayer()
        player = media
        return try {
            media.setAudioAttributes(attributes)
            media.setWakeMode(applicationContext, PowerManager.PARTIAL_WAKE_LOCK)
            setSource(media, request.sound)
            // Squared, so that half of the slider sounds like half.
            val gain = (request.volume / 100f).let { it * it }
            media.setVolume(gain, gain)
            media.setOnPreparedListener { it.start() }
            media.setOnCompletionListener { finish() }
            media.setOnErrorListener { _, _, _ ->
                finish()
                true
            }
            media.prepareAsync()
            handler.postDelayed(timeout, SAFETY_TIMEOUT_MS)
            playingState.value = true
            true
        } catch (e: Exception) {
            Log.w(TAG, "the sound could not be read", e)
            AppLog.failure("adhan sound not read", e)
            false
        }
    }

    /**
     * A refusal does not stop the Adhan. Android 15 refuses a background app until it has
     * noticed the foreground service, which can take a moment after an alarm, so it is asked
     * once more. Focus only pauses the sounds of other apps; a call is told by the audio mode.
     */
    private fun askForFocus(asked: AudioFocusRequest, again: Boolean = true) {
        if (audio.requestAudioFocus(asked) == AudioManager.AUDIOFOCUS_REQUEST_GRANTED) {
            focus = asked
        } else if (again) {
            handler.postDelayed({ if (player != null) askForFocus(asked, again = false) }, FOCUS_RETRY_MS)
        } else {
            Log.w(TAG, "playing without the sound focus")
        }
    }

    private fun setSource(media: MediaPlayer, sound: String) {
        when (val source = soundSource(sound)) {
            is SoundSource.Asset -> assets.openFd(source.path).use {
                media.setDataSource(it.fileDescriptor, it.startOffset, it.length)
            }
            is SoundSource.Synth -> {
                val file = File(cacheDir, "${source.name}.wav")
                file.writeBytes(toneWav(source.tones))
                media.setDataSource(file.path)
            }
        }
    }

    /** Some phones keep the sound focus while ringing; the audio mode always changes. */
    private fun watchForCall() {
        if (Build.VERSION.SDK_INT < Build.VERSION_CODES.S) return
        val listener = AudioManager.OnModeChangedListener { mode ->
            if (mode != AudioManager.MODE_NORMAL) finish()
        }
        audio.addOnModeChangedListener(ContextCompat.getMainExecutor(this), listener)
        modeListener = listener
    }

    /** The sound is over: what was announced stays as an ordinary notification. */
    private fun finish() {
        val done = request
        release()
        ServiceCompat.stopForeground(this, ServiceCompat.STOP_FOREGROUND_REMOVE)
        if (done != null && !done.test) keepNotification(done, AlertNotifications.PLAIN)
        stopSelf()
    }

    private fun release() {
        handler.removeCallbacksAndMessages(null)
        player?.release()
        player = null
        focus?.let(audio::abandonAudioFocusRequest)
        focus = null
        if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.S) {
            (modeListener as AudioManager.OnModeChangedListener?)?.let(audio::removeOnModeChangedListener)
        }
        modeListener = null
        request = null
        playingState.value = false
    }

    companion object {
        private const val ACTION_PLAY = "com.motranisoft.samt.alerts.PLAY"
        private const val ACTION_STOP = "com.motranisoft.samt.alerts.STOP"

        private val playingState = MutableStateFlow(false)

        /** Whether a sound is on now. */
        val playing: StateFlow<Boolean> = playingState.asStateFlow()

        private fun read(intent: Intent): PlayRequest? {
            return PlayRequest(
                sound = intent.getStringExtra("sound") ?: return null,
                volume = intent.getIntExtra("volume", 100),
                title = intent.getStringExtra("title").orEmpty(),
                text = intent.getStringExtra("text").orEmpty(),
                banner = intent.getBooleanExtra("banner", true),
                language = intent.getStringExtra("language") ?: "ar",
                test = intent.getBooleanExtra("test", false),
            )
        }

        /** False when Android refuses to start it from the background. */
        fun start(context: Context, request: PlayRequest): Boolean = try {
            ContextCompat.startForegroundService(
                context,
                Intent(context, AdhanService::class.java)
                    .setAction(ACTION_PLAY)
                    .putExtra("sound", request.sound)
                    .putExtra("volume", request.volume)
                    .putExtra("title", request.title)
                    .putExtra("text", request.text)
                    .putExtra("banner", request.banner)
                    .putExtra("language", request.language)
                    .putExtra("test", request.test),
            )
            true
        } catch (e: Exception) {
            Log.w(TAG, "the player could not start", e)
            AppLog.failure("adhan did not start", e)
            false
        }

        fun stop(context: Context) {
            context.stopService(Intent(context, AdhanService::class.java))
        }
    }
}
