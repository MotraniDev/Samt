package com.motranisoft.samt.feature.setup

import androidx.activity.compose.BackHandler
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.safeDrawingPadding
import androidx.compose.foundation.layout.widthIn
import androidx.compose.material3.Button
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Text
import androidx.compose.material3.TextButton
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.key
import androidx.compose.runtime.mutableIntStateOf
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.saveable.rememberSaveable
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.unit.dp
import com.motranisoft.samt.LocalAppGraph
import com.motranisoft.samt.R
import com.motranisoft.samt.core.PrayerDay
import com.motranisoft.samt.core.Settings
import com.motranisoft.samt.core.prayerDay
import com.motranisoft.samt.feature.alerts.NotificationStep
import com.motranisoft.samt.feature.location.LocationChooser
import com.motranisoft.samt.feature.settings.AsrChoice
import com.motranisoft.samt.feature.settings.MethodList
import com.motranisoft.samt.i18n.AppLanguage
import com.motranisoft.samt.i18n.latin
import com.motranisoft.samt.i18n.prayerName
import com.motranisoft.samt.ui.ChoiceRow
import com.motranisoft.samt.ui.InlineError
import com.motranisoft.samt.ui.Page
import com.motranisoft.samt.ui.PageHeader
import com.motranisoft.samt.ui.SectionCard
import com.motranisoft.samt.ui.rememberSaver

private const val STEPS = 4

/** The first run: language, place, method, notifications. Every choice is saved as it is made. */
@Composable
fun SetupScreen(settings: Settings, firstStep: Int = 0) {
    val repository = LocalAppGraph.current.settings
    val saver = rememberSaver()
    var step by rememberSaveable { mutableIntStateOf(firstStep) }
    BackHandler(enabled = step > 0) { step-- }

    Column(Modifier.fillMaxSize().safeDrawingPadding(), horizontalAlignment = Alignment.CenterHorizontally) {
        // Each step starts at its top.
        key(step) {
            Page(Modifier.weight(1f)) {
                Text(
                    stringResource(R.string.setup_step, (step + 1).latin(), STEPS.latin()),
                    style = MaterialTheme.typography.labelMedium,
                    color = MaterialTheme.colorScheme.primary,
                )
                when (step) {
                    0 -> LanguageStep(settings) { language ->
                        saver.run {
                            repository.update { put("language", language.code) }
                            AppLanguage.apply(language)
                        }
                    }
                    1 -> {
                        Heading(R.string.location_title, R.string.location_hint)
                        LocationChooser(settings)
                    }
                    2 -> MethodStep(settings, onMethod = { id ->
                        saver.run { repository.update { put("method", id) } }
                    }, onAsr = { madhab ->
                        saver.run { repository.update { put("asrMadhab", madhab) } }
                    })
                    else -> NotificationStep()
                }
            }
        }
        if (saver.failed) InlineError(stringResource(R.string.error_save))
        // Fixed under the step, so it never scrolls away.
        Row(
            Modifier.widthIn(max = 600.dp).fillMaxWidth().padding(horizontal = 16.dp, vertical = 8.dp),
            horizontalArrangement = Arrangement.SpaceBetween,
            verticalAlignment = Alignment.CenterVertically,
        ) {
            if (step > 0) {
                TextButton(onClick = { step-- }) { Text(stringResource(R.string.action_back)) }
            } else {
                Spacer(Modifier)
            }
            Button(
                onClick = {
                    if (step < STEPS - 1) {
                        step++
                    } else {
                        saver.run { repository.update { put("setupCompleted", true) } }
                    }
                },
                modifier = Modifier.heightIn(min = 52.dp).widthIn(min = 140.dp),
            ) {
                Text(stringResource(if (step < STEPS - 1) R.string.action_next else R.string.action_finish))
            }
        }
    }
}

@Composable
private fun Heading(title: Int, hint: Int) {
    PageHeader(stringResource(title))
    Text(
        stringResource(hint),
        style = MaterialTheme.typography.bodyLarge,
        color = MaterialTheme.colorScheme.onSurfaceVariant,
    )
}

@Composable
private fun LanguageStep(settings: Settings, onPick: (AppLanguage) -> Unit) {
    Heading(R.string.setup_language_title, R.string.setup_language_hint)
    SectionCard {
        val shown = AppLanguage.fromSetting(settings.language)
        AppLanguage.entries.forEach { language ->
            ChoiceRow(language.endonym, language == shown, { onPick(language) })
        }
    }
}

@Composable
private fun MethodStep(settings: Settings, onMethod: (String) -> Unit, onAsr: (String) -> Unit) {
    val core = LocalAppGraph.current.core
    Heading(R.string.setup_method_title, R.string.setup_method_hint)
    var day by remember { mutableStateOf<PrayerDay?>(null) }
    LaunchedEffect(settings) {
        day = runCatching { core.prayerDay(System.currentTimeMillis()) }.getOrNull()
    }
    day?.let { today ->
        SectionCard(stringResource(R.string.setup_preview_title)) {
            today.rows.forEach { row ->
                Row(
                    Modifier.fillMaxWidth().padding(horizontal = 16.dp),
                    horizontalArrangement = Arrangement.SpaceBetween,
                ) {
                    Text(prayerName(row.moment), style = MaterialTheme.typography.bodyLarge)
                    Text(row.moment.time, style = MaterialTheme.typography.bodyLarge)
                }
            }
        }
    }
    SectionCard(stringResource(R.string.settings_asr)) { AsrChoice(settings.asrMadhab, onAsr) }
    SectionCard(stringResource(R.string.settings_method)) { MethodList(settings.method, onMethod) }
}
