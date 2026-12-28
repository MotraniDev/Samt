package com.motranisoft.samt.feature.alerts

import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.padding
import androidx.compose.material3.Button
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.OutlinedButton
import androidx.compose.material3.Slider
import androidx.compose.material3.Text
import androidx.compose.material3.TextButton
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableFloatStateOf
import androidx.compose.runtime.mutableIntStateOf
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.saveable.rememberSaveable
import androidx.compose.runtime.setValue
import androidx.compose.ui.Modifier
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.unit.dp
import androidx.lifecycle.compose.collectAsStateWithLifecycle
import com.motranisoft.samt.LocalAppGraph
import com.motranisoft.samt.R
import com.motranisoft.samt.core.Core
import com.motranisoft.samt.core.SettingsState
import com.motranisoft.samt.i18n.latin
import com.motranisoft.samt.i18n.ltr
import com.motranisoft.samt.i18n.prayerNameRes
import com.motranisoft.samt.ui.ChoiceRow
import com.motranisoft.samt.ui.ErrorView
import com.motranisoft.samt.ui.InlineError
import com.motranisoft.samt.ui.LoadingView
import com.motranisoft.samt.ui.Page
import com.motranisoft.samt.ui.PageHeader
import com.motranisoft.samt.ui.SectionCard
import com.motranisoft.samt.ui.Stepper
import com.motranisoft.samt.ui.rememberSaver
import kotlin.math.roundToInt
import kotlinx.coroutines.CancellationException
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.sync.Mutex
import kotlinx.coroutines.sync.withLock
import kotlinx.coroutines.withContext
import org.json.JSONObject

/** Sends one change to `alerts.update`. */
private typealias Change = (JSONObject.() -> Unit) -> Unit

private fun json(build: JSONObject.() -> Unit) = JSONObject().apply(build)

@Composable
fun AlertsScreen(onBack: () -> Unit) {
    val graph = LocalAppGraph.current
    val context = LocalContext.current
    val state by graph.settings.state.collectAsStateWithLifecycle()
    val settings = (state as? SettingsState.Ready)?.settings ?: return LoadingView()
    var choices by remember { mutableStateOf<AlertChoices?>(null) }
    var failed by remember { mutableStateOf(false) }
    var attempt by remember { mutableIntStateOf(0) }
    val saver = rememberSaver()
    val writing = remember { Mutex() }
    val phone = rememberPhoneState()

    LaunchedEffect(settings, attempt) {
        failed = false
        try {
            choices = graph.core.alertChoices()
        } catch (e: CancellationException) {
            throw e
        } catch (e: Exception) {
            failed = true
        }
    }

    val change: Change = { build ->
        saver.run {
            val asked = json(build)
            writing.withLock { choices = graph.core.updateAlerts(asked) }
            // The Friday rules belong to the place, which the settings screens also show.
            if (asked.has("friday")) graph.settings.change("settings.get", JSONObject())
            AlertScheduler.request(context)
        }
    }

    val current = choices
    when {
        current != null -> Page {
            PageHeader(stringResource(R.string.alerts_title), onBack)
            if (saver.failed || saver.invalidField != null) InlineError(stringResource(R.string.error_save))
            Status(phone, current, change)
            NextAndTest(current, settings.language)
            AtPrayerCard(current, change)
            BeforeCard(current, change)
            SoundCard(current, change)
            FridayCard(current, settings.activeLocation.name, change)
            AdhkarCard(current.adhkar, change)
            SectionCard(stringResource(R.string.alerts_missed_section)) {
                SwitchRow(stringResource(R.string.alerts_missed_switch), current.showMissed, {
                    change { put("showMissed", it) }
                })
            }
            if (phone.batteryRestricted) {
                SectionCard(stringResource(R.string.alerts_battery_section)) {
                    Note(stringResource(R.string.alerts_battery_hint))
                    TextButton(
                        onClick = { context.openBatterySettings() },
                        modifier = Modifier.padding(horizontal = 4.dp).heightIn(min = 48.dp),
                    ) { Text(stringResource(R.string.alerts_battery_open)) }
                }
            }
        }
        failed -> ErrorView({ attempt++ })
        else -> LoadingView()
    }
}

/** What would stop the Adhan, each with its remedy. */
@Composable
private fun Status(phone: PhoneState, choices: AlertChoices, change: Change) {
    val context = LocalContext.current
    val ask = rememberNotificationRequest()
    val found = problems(phone, choices)
    if (found.isEmpty()) return
    SectionCard(stringResource(R.string.alerts_problems)) {
        found.forEach { problem ->
            Problem(problem) {
                when (problem) {
                    AlertProblem.Notifications -> ask()
                    AlertProblem.BlockedChannel -> context.openNotificationSettings()
                    AlertProblem.ExactAlarms -> context.openExactAlarmSettings()
                    AlertProblem.Muted -> change { put("muted", false) }
                    AlertProblem.AppVolume -> change { put("volume", 100) }
                    AlertProblem.AlarmVolume, AlertProblem.DoNotDisturb -> context.openSoundSettings()
                }
            }
        }
    }
}

private suspend fun nextAdhan(core: Core): PlannedAlert? =
    withContext(Dispatchers.IO) {
        val now = System.currentTimeMillis()
        runCatching { core.alertPlan(now, sinceMs = now).alerts.firstOrNull { it.kind == AlertKind.Prayer } }
            .getOrNull()
    }

@Composable
private fun NextAndTest(choices: AlertChoices, language: String) {
    val context = LocalContext.current
    val core = LocalAppGraph.current.core
    val playing by AdhanService.playing.collectAsStateWithLifecycle()
    var next by remember { mutableStateOf<PlannedAlert?>(null) }
    LaunchedEffect(choices) { next = nextAdhan(core) }
    val testTitle = stringResource(R.string.alerts_test_title)
    val testText = stringResource(R.string.alerts_test_text)
    val audible = !choices.muted && choices.volume > 0 && choices.adhanSound != SILENT_SOUND

    SectionCard {
        Text(
            next?.let {
                stringResource(
                    R.string.alerts_next,
                    stringResource(prayerNameRes(it.prayer.orEmpty(), it.isIftar)),
                    it.prayerTime.orEmpty(),
                )
            } ?: stringResource(R.string.alerts_next_none),
            style = MaterialTheme.typography.titleMedium,
            modifier = Modifier.padding(horizontal = 16.dp, vertical = 4.dp),
        )
        val button = Modifier.fillMaxWidth().padding(horizontal = 16.dp).heightIn(min = 52.dp)
        if (playing) {
            Button(onClick = { AdhanService.stop(context) }, modifier = button) {
                Text(stringResource(R.string.alerts_stop))
            }
        } else {
            OutlinedButton(
                onClick = {
                    if (audible) {
                        AdhanService.start(
                            context,
                            PlayRequest(
                                choices.adhanSound, choices.volume, testTitle, testText,
                                choices.atPrayer.banner, language, test = true,
                            ),
                        )
                    } else {
                        AlertNotifications.post(
                            context,
                            AlertNotifications.ID_PRAYER,
                            AlertNotifications.builder(
                                context, AlertNotifications.PLAIN, testTitle, testText, "today",
                            ),
                        )
                    }
                },
                modifier = button,
            ) { Text(stringResource(R.string.alerts_test)) }
        }
        if (!audible) Note(stringResource(R.string.alerts_test_silent))
    }
}

@Composable
private fun ChannelRows(card: AlertCard, key: String, change: Change) {
    fun set(name: String, value: Boolean) = change { put(key, json { put(name, value) }) }
    SwitchRow(stringResource(R.string.alerts_sound), card.sound, { set("sound", it) })
    SwitchRow(stringResource(R.string.alerts_banner), card.banner, { set("banner", it) })
}

@Composable
private fun CardRows(title: String, card: AlertCard, key: String, change: Change, content: @Composable () -> Unit) {
    SwitchRow(title, card.enabled, { change { put(key, json { put("enabled", it) }) } })
    if (card.enabled) {
        content()
        PrayerChips(card.prayers) { prayer, on ->
            change { put(key, json { put("prayers", json { put(prayer, on) }) }) }
        }
        ChannelRows(card, key, change)
    }
}

@Composable
private fun AtPrayerCard(choices: AlertChoices, change: Change) {
    SectionCard(stringResource(R.string.alerts_at_prayer)) {
        CardRows(stringResource(R.string.alerts_at_prayer_switch), choices.atPrayer, "atPrayer", change) {}
    }
}

@Composable
private fun BeforeCard(choices: AlertChoices, change: Change) {
    var showOwn by rememberSaveable { mutableStateOf(false) }
    fun minutes(value: Int) = change { put("before", json { put("minutes", value) }) }
    fun own(prayer: String, value: Int?) = change {
        put("before", json { put("prayerMinutes", json { put(prayer, value ?: JSONObject.NULL) }) })
    }
    SectionCard(stringResource(R.string.alerts_before)) {
        CardRows(stringResource(R.string.alerts_before_switch), choices.before, "before", change) {
            val general = choices.minutes
            Stepper(
                label = stringResource(R.string.alerts_minutes),
                value = general.latin(),
                canDecrease = general > 5,
                canIncrease = general < 180,
            ) { step -> minutes(stepMinutes(general, step > 0)) }
            TextButton(
                onClick = { showOwn = !showOwn },
                modifier = Modifier.padding(horizontal = 4.dp).heightIn(min = 48.dp),
            ) {
                Text(stringResource(if (showOwn) R.string.alerts_own_hide else R.string.alerts_own_show))
            }
            if (showOwn) {
                DAILY_PRAYERS.filter { it in choices.before.prayers }.forEach { prayer ->
                    val mine = choices.prayerMinutes[prayer]
                    val value = mine ?: general
                    val name = stringResource(prayerNameRes(prayer))
                    Stepper(
                        label = name,
                        value = value.latin(),
                        canDecrease = value > 5,
                        canIncrease = value < 180,
                    ) { step -> own(prayer, stepMinutes(value, step > 0)) }
                    if (mine != null) {
                        TextButton(
                            onClick = { own(prayer, null) },
                            modifier = Modifier.padding(horizontal = 4.dp).heightIn(min = 48.dp),
                        ) { Text(stringResource(R.string.alerts_own_reset, name)) }
                    }
                }
            }
        }
    }
}

@Composable
private fun SoundCard(choices: AlertChoices, change: Change) {
    SectionCard(stringResource(R.string.alerts_adhan)) {
        ADHAN_CHOICES.forEach { sound ->
            ChoiceRow(stringResource(sound.name), sound.id == choices.adhanSound, {
                change { put("adhanSound", sound.id) }
            })
        }
    }
    SectionCard(stringResource(R.string.alerts_pre_sound)) {
        if (!(choices.before.enabled && choices.before.sound)) {
            Note(stringResource(R.string.alerts_pre_sound_off))
        }
        PRE_ALERT_CHOICES.forEach { sound ->
            ChoiceRow(stringResource(sound.name), sound.id == choices.preAlertSound, {
                change { put("preAlertSound", sound.id) }
            })
        }
    }
    SectionCard(stringResource(R.string.alerts_volume)) {
        var slid by remember(choices.volume) { mutableFloatStateOf(choices.volume.toFloat()) }
        val label = stringResource(R.string.alerts_volume)
        Column(Modifier.padding(horizontal = 16.dp)) {
            Text(ltr("${slid.roundToInt().latin()}%"), style = MaterialTheme.typography.titleMedium)
            Slider(
                value = slid,
                onValueChange = { slid = it },
                onValueChangeFinished = { change { put("volume", slid.roundToInt()) } },
                valueRange = 0f..100f,
                modifier = Modifier.semantics { contentDescription = label },
            )
        }
        Note(stringResource(R.string.alerts_volume_note))
        SwitchRow(stringResource(R.string.alerts_mute), choices.muted, { change { put("muted", it) } })
    }
}

@Composable
private fun FridayCard(choices: AlertChoices, place: String, change: Change) {
    fun friday(name: String, value: Any) = change { put("friday", json { put(name, value) }) }
    SectionCard(stringResource(R.string.alerts_friday)) {
        Note(stringResource(R.string.alerts_friday_place, place))
        val fixed = choices.fridayTime
        SwitchRow(stringResource(R.string.alerts_friday_fixed), fixed != null, {
            friday("fixedTime", if (it) "13:00" else "")
        })
        if (fixed != null) {
            TimeRow(stringResource(R.string.alerts_friday_time), fixed) { friday("fixedTime", it) }
        }
        SwitchRow(stringResource(R.string.alerts_friday_replace), choices.suppressDhuhr, {
            friday("suppressDhuhr", it)
        })
    }
}

@Composable
private fun AdhkarCard(adhkar: AdhkarTimes, change: Change) {
    fun set(name: String, value: Any) = change { put("adhkar", json { put(name, value) }) }
    SectionCard(stringResource(R.string.alerts_adhkar)) {
        SwitchRow(stringResource(R.string.alerts_adhkar_switch), adhkar.enabled, { set("enabled", it) })
        if (adhkar.enabled) {
            SwitchRow(stringResource(R.string.alerts_notify_morning), adhkar.morning, { set("morning", it) })
            if (adhkar.morning) {
                TimeRow(stringResource(R.string.alerts_morning_time), adhkar.morningTime) {
                    set("morningTime", it)
                }
            }
            SwitchRow(stringResource(R.string.alerts_notify_evening), adhkar.evening, { set("evening", it) })
            if (adhkar.evening) {
                TimeRow(stringResource(R.string.alerts_evening_time), adhkar.eveningTime) {
                    set("eveningTime", it)
                }
            }
        }
    }
}
