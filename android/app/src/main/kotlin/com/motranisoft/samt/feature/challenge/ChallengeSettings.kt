package com.motranisoft.samt.feature.challenge

import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.selection.toggleable
import androidx.compose.foundation.text.KeyboardActions
import androidx.compose.foundation.text.KeyboardOptions
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.OutlinedTextField
import androidx.compose.material3.Switch
import androidx.compose.material3.Text
import androidx.compose.material3.TextButton
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.saveable.rememberSaveable
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.text.input.ImeAction
import androidx.compose.ui.text.input.KeyboardType
import androidx.compose.ui.text.style.TextDirection
import androidx.compose.ui.unit.dp
import com.motranisoft.samt.LocalAppGraph
import com.motranisoft.samt.R
import com.motranisoft.samt.i18n.latin
import com.motranisoft.samt.ui.ChoiceRow
import com.motranisoft.samt.ui.InlineError
import com.motranisoft.samt.ui.Page
import com.motranisoft.samt.ui.PageHeader
import com.motranisoft.samt.ui.SectionCard
import com.motranisoft.samt.ui.Stepper

/** The limits of the rules. */
private const val MAX_PHRASES = 10_000
private const val MAX_PAGES = 604

private val GOALS = listOf(
    Triple("light", R.string.challenge_goal_light, 40),
    Triple("medium", R.string.challenge_goal_medium, 70),
    Triple("strong", R.string.challenge_goal_strong, 100),
)

@Composable
internal fun ChallengeSettingsPage(view: ChallengeView, onBack: () -> Unit) {
    val repository = LocalAppGraph.current.challenge
    val actions = rememberActions()
    val settings = view.settings
    fun save(next: RuleSettings) = actions.run { repository.setSettings(next) }

    Page {
        PageHeader(stringResource(R.string.challenge_settings), onBack)
        Problem(actions)

        SectionCard(stringResource(R.string.challenge_settings_goal)) {
            GOALS.forEach { (id, name, points) ->
                ChoiceRow(
                    title = stringResource(name),
                    selected = settings.goal == id,
                    onClick = { save(settings.copy(goal = id)) },
                    subtitle = stringResource(R.string.challenge_goal_points, points.latin()),
                )
            }
            Hint(stringResource(R.string.challenge_goal_note))
        }

        SectionCard(stringResource(R.string.challenge_settings_tasks)) {
            Task.entries.forEach { task ->
                val on = task !in settings.disabled
                SwitchRow(stringResource(task.title), on) { wanted ->
                    val disabled = if (wanted) settings.disabled - task else settings.disabled + task
                    save(settings.copy(disabled = disabled))
                }
                if (on) when (task) {
                    Task.Tasbih -> CountField(R.string.challenge_target_tasbih, settings.tasbihTarget) {
                        save(settings.copy(tasbihTarget = it))
                    }
                    Task.Istighfar -> CountField(R.string.challenge_target_istighfar, settings.istighfarTarget) {
                        save(settings.copy(istighfarTarget = it))
                    }
                    Task.Wird -> Stepper(
                        label = stringResource(R.string.challenge_wird_pages),
                        value = settings.wirdPages.latin(),
                        canDecrease = settings.wirdPages > 1,
                        canIncrease = settings.wirdPages < MAX_PAGES,
                    ) { step -> save(settings.copy(wirdPages = settings.wirdPages + step)) }
                    else -> Unit
                }
            }
        }

        SectionCard {
            SwitchRow(
                stringResource(R.string.challenge_sounds),
                view.local.sounds,
                stringResource(R.string.challenge_sounds_body),
            ) { on -> actions.run { repository.setSounds(on) } }
        }
    }
}

@Composable
private fun Hint(text: String) {
    Text(
        text,
        style = MaterialTheme.typography.bodySmall,
        color = MaterialTheme.colorScheme.onSurfaceVariant,
        modifier = Modifier.padding(horizontal = 16.dp, vertical = 4.dp),
    )
}

@Composable
private fun SwitchRow(title: String, checked: Boolean, subtitle: String? = null, onChange: (Boolean) -> Unit) {
    Row(
        Modifier
            .fillMaxWidth()
            .toggleable(value = checked, role = Role.Switch, onValueChange = onChange)
            .heightIn(min = 56.dp)
            .padding(horizontal = 16.dp, vertical = 4.dp),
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

/** A target typed in digits, saved with the keyboard's Done or the button beside it. */
@Composable
private fun CountField(label: Int, current: Int, onSave: (Int) -> Unit) {
    var text by rememberSaveable(current) { mutableStateOf(current.latin()) }
    val value = text.toIntOrNull()?.takeIf { it in 1..MAX_PHRASES }
    fun save() {
        if (value != null && value != current) onSave(value)
    }
    Column(Modifier.padding(horizontal = 16.dp, vertical = 4.dp)) {
        OutlinedTextField(
            value = text,
            onValueChange = { typed -> text = latinDigits(typed).take(5) },
            label = { Text(stringResource(label)) },
            supportingText = {
                Text(stringResource(R.string.challenge_target_range, "1", MAX_PHRASES.latin()))
            },
            isError = value == null,
            singleLine = true,
            textStyle = MaterialTheme.typography.bodyLarge.copy(textDirection = TextDirection.Ltr),
            keyboardOptions = KeyboardOptions(keyboardType = KeyboardType.Number, imeAction = ImeAction.Done),
            keyboardActions = KeyboardActions(onDone = { save() }),
            modifier = Modifier.fillMaxWidth(),
        )
        if (value != null && value != current) {
            TextButton(onClick = ::save, modifier = Modifier.align(Alignment.End).heightIn(min = 48.dp)) {
                Text(stringResource(R.string.challenge_target_save))
            }
        }
    }
}

/** The digits of what was typed, as 0-9 whatever the keyboard wrote. */
internal fun latinDigits(typed: String): String =
    typed.mapNotNull { it.digitToIntOrNull() }.joinToString("")
