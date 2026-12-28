package com.motranisoft.samt.feature.challenge

import androidx.compose.animation.animateColorAsState
import androidx.compose.animation.core.snap
import androidx.compose.animation.core.tween
import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.foundation.selection.toggleable
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.filled.Check
import androidx.compose.material.icons.filled.Lock
import androidx.compose.material3.Icon
import androidx.compose.material3.IconButton
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Text
import androidx.compose.material3.TextButton
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.saveable.rememberSaveable
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.res.painterResource
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.unit.dp
import com.motranisoft.samt.LocalAppGraph
import com.motranisoft.samt.R
import com.motranisoft.samt.i18n.latin
import com.motranisoft.samt.i18n.ltr
import com.motranisoft.samt.theme.Amiri
import com.motranisoft.samt.theme.Samt
import com.motranisoft.samt.ui.SectionCard

/** Today's tasks, or yesterday's for what was done and not noted. */
@Composable
internal fun TaskList(view: ChallengeView, actions: Actions, onCounter: (CounterMode) -> Unit) {
    var showYesterday by rememberSaveable { mutableStateOf(false) }
    val day = view.yesterday?.takeIf { showYesterday } ?: view.day
    val yesterday = day.date != view.today

    SectionCard(
        stringResource(if (yesterday) R.string.challenge_yesterday_tasks else R.string.challenge_today_tasks),
    ) {
        if (yesterday) Note(stringResource(R.string.challenge_yesterday_note))
        if (day.excused) Note(stringResource(R.string.challenge_excused_note))
        day.tasks.forEach { state ->
            TaskRow(
                state = state,
                time = view.times[state.task].takeIf { !yesterday },
                day = day,
                actions = actions,
                onCounter = onCounter.takeIf { !yesterday },
            )
        }
        TextButton(
            onClick = { showYesterday = !yesterday },
            modifier = Modifier.padding(horizontal = 8.dp).heightIn(min = 48.dp),
        ) {
            Text(stringResource(if (yesterday) R.string.challenge_back_today else R.string.challenge_log_yesterday))
        }
    }
}

@Composable
private fun Note(text: String) {
    Text(
        text,
        style = MaterialTheme.typography.bodyMedium,
        color = MaterialTheme.colorScheme.onSurfaceVariant,
        modifier = Modifier.padding(horizontal = 16.dp, vertical = 4.dp),
    )
}

/**
 * The whole row ticks and unticks. A counted task is ticked by adding what is missing, so a
 * tasbih said on beads can be noted without the counter.
 */
@Composable
private fun TaskRow(
    state: TaskState,
    time: String?,
    day: Day,
    actions: Actions,
    onCounter: ((CounterMode) -> Unit)?,
) {
    val repository = LocalAppGraph.current.challenge
    val task = state.task
    val name = stringResource(task.title)
    val mode = CounterMode.entries.firstOrNull { it.task == task }

    fun toggle() = actions.run {
        if (state.done) {
            repository.remove(day.date, task, state.count)
        } else {
            repository.add(day.date, task, (state.target - state.count).coerceAtLeast(1))
        }
    }

    Row(
        Modifier
            .fillMaxWidth()
            .toggleable(value = state.done, enabled = !state.locked, role = Role.Checkbox) { toggle() }
            .heightIn(min = 56.dp)
            .padding(horizontal = 16.dp, vertical = 6.dp),
        verticalAlignment = Alignment.CenterVertically,
        horizontalArrangement = Arrangement.spacedBy(12.dp),
    ) {
        CheckMark(state.done, state.locked)
        Column(Modifier.weight(1f)) {
            Text(
                name,
                style = if (task.isPrayer) {
                    MaterialTheme.typography.titleLarge.copy(fontFamily = Amiri)
                } else {
                    MaterialTheme.typography.bodyLarge
                },
            )
            val detail = when {
                state.locked -> time?.let { stringResource(R.string.challenge_locked, it) }
                task == Task.Wird ->
                    stringResource(R.string.challenge_pages_of, state.count.latin(), state.target.latin())
                mode != null -> stringResource(R.string.challenge_count_of, state.count.latin(), state.target.latin())
                else -> null
            }
            if (detail != null) {
                Text(
                    detail,
                    style = MaterialTheme.typography.bodySmall,
                    color = MaterialTheme.colorScheme.onSurfaceVariant,
                )
            }
        }
        if (task == Task.Wird) {
            PageButtons(state, actions, day)
        }
        if (mode != null && onCounter != null) {
            val open = stringResource(R.string.challenge_open_counter)
            IconButton(
                onClick = { onCounter(mode) },
                modifier = Modifier.semantics { contentDescription = "$open: $name" },
            ) {
                Icon(painterResource(R.drawable.ic_tasbih), contentDescription = null, tint = Samt.colors.gold)
            }
        }
        Text(
            ltr("+${state.points.latin()}"),
            style = MaterialTheme.typography.labelMedium,
            color = if (state.done) Samt.colors.goldStrong else MaterialTheme.colorScheme.onSurfaceVariant,
        )
    }
}

@Composable
private fun PageButtons(state: TaskState, actions: Actions, day: Day) {
    val repository = LocalAppGraph.current.challenge
    val less = stringResource(R.string.challenge_remove_page)
    val more = stringResource(R.string.challenge_add_page)
    Row {
        IconButton(
            onClick = { actions.run { repository.remove(day.date, state.task, 1) } },
            enabled = state.count > 0,
            modifier = Modifier.semantics { contentDescription = less },
        ) { Text("−", style = MaterialTheme.typography.titleLarge) }
        IconButton(
            onClick = { actions.run { repository.add(day.date, state.task, 1) } },
            modifier = Modifier.semantics { contentDescription = more },
        ) { Text("+", style = MaterialTheme.typography.titleLarge) }
    }
}

/** An empty ring, a gold disc with a check, or a lock. The fill shows the change. */
@Composable
private fun CheckMark(done: Boolean, locked: Boolean) {
    val gold = Samt.colors.gold
    val fill by animateColorAsState(
        if (done) gold else Color.Transparent,
        if (rememberReduceMotion()) snap() else tween(180, easing = Settle),
        label = "tick",
    )
    Box(
        Modifier
            .size(28.dp)
            .clip(CircleShape)
            .background(fill)
            .border(2.dp, if (locked) MaterialTheme.colorScheme.outlineVariant else gold, CircleShape),
        contentAlignment = Alignment.Center,
    ) {
        if (done) {
            Icon(Icons.Filled.Check, null, Modifier.size(18.dp), tint = MaterialTheme.colorScheme.onPrimary)
        } else if (locked) {
            Icon(Icons.Filled.Lock, null, Modifier.size(14.dp), tint = MaterialTheme.colorScheme.onSurfaceVariant)
        }
    }
}
