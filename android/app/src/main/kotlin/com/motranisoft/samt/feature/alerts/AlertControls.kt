package com.motranisoft.samt.feature.alerts

import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.ExperimentalLayoutApi
import androidx.compose.foundation.layout.FlowRow
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.selection.toggleable
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.filled.Check
import androidx.compose.material.icons.filled.Warning
import androidx.compose.material3.AlertDialog
import androidx.compose.material3.ExperimentalMaterial3Api
import androidx.compose.material3.FilledTonalButton
import androidx.compose.material3.FilterChip
import androidx.compose.material3.FilterChipDefaults
import androidx.compose.material3.Icon
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Switch
import androidx.compose.material3.Text
import androidx.compose.material3.TextButton
import androidx.compose.material3.TimeInput
import androidx.compose.material3.rememberTimePickerState
import androidx.compose.runtime.Composable
import androidx.compose.runtime.CompositionLocalProvider
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.saveable.rememberSaveable
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.platform.LocalLayoutDirection
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.text.style.TextDirection
import androidx.compose.ui.unit.LayoutDirection
import androidx.compose.ui.unit.dp
import com.motranisoft.samt.R
import com.motranisoft.samt.i18n.prayerNameRes
import java.util.Locale

val DAILY_PRAYERS = listOf("Fajr", "Dhuhr", "Asr", "Maghrib", "Isha")

/** A setting that is on or off; the whole row is the target. */
@Composable
fun SwitchRow(title: String, checked: Boolean, onChange: (Boolean) -> Unit, subtitle: String? = null) {
    Row(
        Modifier
            .fillMaxWidth()
            .toggleable(value = checked, role = Role.Switch, onValueChange = onChange)
            .heightIn(min = 56.dp)
            .padding(horizontal = 16.dp, vertical = 6.dp),
        verticalAlignment = Alignment.CenterVertically,
        horizontalArrangement = Arrangement.spacedBy(12.dp),
    ) {
        Column(Modifier.weight(1f)) {
            Text(title, style = MaterialTheme.typography.bodyLarge)
            if (subtitle != null) {
                Text(
                    subtitle,
                    style = MaterialTheme.typography.bodySmall,
                    color = MaterialTheme.colorScheme.onSurfaceVariant,
                )
            }
        }
        Switch(checked = checked, onCheckedChange = null)
    }
}

@OptIn(ExperimentalLayoutApi::class)
@Composable
fun PrayerChips(chosen: Set<String>, onToggle: (String, Boolean) -> Unit) {
    FlowRow(
        Modifier.fillMaxWidth().padding(horizontal = 16.dp),
        horizontalArrangement = Arrangement.spacedBy(8.dp),
    ) {
        DAILY_PRAYERS.forEach { prayer ->
            val on = prayer in chosen
            FilterChip(
                selected = on,
                onClick = { onToggle(prayer, !on) },
                label = { Text(stringResource(prayerNameRes(prayer))) },
                // The tick, so that the choice does not rest on colour alone.
                leadingIcon = if (on) {
                    { Icon(Icons.Filled.Check, null, Modifier.size(FilterChipDefaults.IconSize)) }
                } else {
                    null
                },
            )
        }
    }
}

@Composable
fun Note(text: String) {
    Text(
        text,
        style = MaterialTheme.typography.bodySmall,
        color = MaterialTheme.colorScheme.onSurfaceVariant,
        modifier = Modifier.padding(horizontal = 16.dp, vertical = 4.dp),
    )
}

private fun problemText(problem: AlertProblem): Pair<Int, Int> = when (problem) {
    AlertProblem.Notifications ->
        R.string.alerts_problem_notifications to R.string.alerts_allow_notifications
    AlertProblem.BlockedChannel ->
        R.string.alerts_problem_channel to R.string.alerts_open_notifications
    AlertProblem.ExactAlarms -> R.string.alerts_problem_exact to R.string.alerts_allow_exact
    AlertProblem.Muted -> R.string.alerts_problem_muted to R.string.alerts_unmute
    AlertProblem.AppVolume -> R.string.alerts_problem_app_volume to R.string.alerts_raise_volume
    AlertProblem.AlarmVolume -> R.string.alerts_problem_alarm_volume to R.string.alerts_open_sound
    AlertProblem.DoNotDisturb -> R.string.alerts_problem_dnd to R.string.alerts_open_sound
}

/** What is wrong, and the button that puts it right. */
@Composable
fun Problem(problem: AlertProblem, onFix: () -> Unit) {
    val (message, action) = problemText(problem)
    Row(
        Modifier.padding(horizontal = 16.dp, vertical = 4.dp),
        horizontalArrangement = Arrangement.spacedBy(12.dp),
    ) {
        Icon(Icons.Filled.Warning, null, tint = MaterialTheme.colorScheme.error)
        Column(verticalArrangement = Arrangement.spacedBy(4.dp)) {
            Text(stringResource(message), style = MaterialTheme.typography.bodyLarge)
            FilledTonalButton(onClick = onFix, modifier = Modifier.heightIn(min = 48.dp)) {
                Text(stringResource(action))
            }
        }
    }
}

/** A clock time that opens a field to type another. */
@OptIn(ExperimentalMaterial3Api::class)
@Composable
fun TimeRow(title: String, time: String, onPick: (String) -> Unit) {
    var open by rememberSaveable { mutableStateOf(false) }
    Row(
        Modifier
            .fillMaxWidth()
            .clickable(role = Role.Button) { open = true }
            .heightIn(min = 56.dp)
            .padding(horizontal = 16.dp, vertical = 6.dp),
        verticalAlignment = Alignment.CenterVertically,
        horizontalArrangement = Arrangement.SpaceBetween,
    ) {
        Text(title, style = MaterialTheme.typography.bodyLarge)
        Text(
            time,
            style = MaterialTheme.typography.titleMedium.copy(textDirection = TextDirection.Ltr),
            color = MaterialTheme.colorScheme.primary,
        )
    }
    if (open) {
        val state = rememberTimePickerState(
            initialHour = time.substringBefore(':').toIntOrNull() ?: 0,
            initialMinute = time.substringAfter(':').toIntOrNull() ?: 0,
            is24Hour = true,
        )
        AlertDialog(
            onDismissRequest = { open = false },
            title = { Text(title) },
            text = {
                // Hours then minutes, also in Arabic.
                CompositionLocalProvider(LocalLayoutDirection provides LayoutDirection.Ltr) {
                    TimeInput(state)
                }
            },
            dismissButton = {
                TextButton(onClick = { open = false }) { Text(stringResource(R.string.action_cancel)) }
            },
            confirmButton = {
                TextButton(
                    onClick = {
                        open = false
                        onPick(String.format(Locale.ROOT, "%02d:%02d", state.hour, state.minute))
                    },
                ) { Text(stringResource(R.string.action_save)) }
            },
        )
    }
}
