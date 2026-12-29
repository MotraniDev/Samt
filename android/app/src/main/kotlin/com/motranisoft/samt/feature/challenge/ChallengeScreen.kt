package com.motranisoft.samt.feature.challenge

import androidx.activity.compose.BackHandler
import androidx.compose.foundation.BorderStroke
import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.filled.Settings
import androidx.compose.material3.AlertDialog
import androidx.compose.material3.Button
import androidx.compose.material3.Icon
import androidx.compose.material3.IconButton
import androidx.compose.material3.LinearProgressIndicator
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.OutlinedButton
import androidx.compose.material3.Surface
import androidx.compose.material3.Text
import androidx.compose.material3.TextButton
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.Stable
import androidx.compose.runtime.collectAsState
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberCoroutineScope
import androidx.compose.runtime.saveable.rememberSaveable
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.graphics.Brush
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.res.painterResource
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.semantics.clearAndSetSemantics
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.unit.dp
import androidx.lifecycle.Lifecycle
import androidx.lifecycle.compose.LocalLifecycleOwner
import androidx.lifecycle.compose.collectAsStateWithLifecycle
import androidx.lifecycle.repeatOnLifecycle
import com.motranisoft.samt.LocalAppGraph
import com.motranisoft.samt.R
import com.motranisoft.samt.core.CoreException
import com.motranisoft.samt.feature.tasbih.TasbihScreen
import com.motranisoft.samt.i18n.latin
import com.motranisoft.samt.nav.OpenRequests
import com.motranisoft.samt.theme.Samt
import com.motranisoft.samt.ui.ErrorView
import com.motranisoft.samt.ui.InlineError
import com.motranisoft.samt.ui.LoadingView
import com.motranisoft.samt.ui.Page
import com.motranisoft.samt.ui.PageHeader
import com.motranisoft.samt.ui.SectionCard
import kotlinx.coroutines.CancellationException
import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.delay
import kotlinx.coroutines.launch

/** The word the shell opens this tab with. */
private const val ROUTE = "challenge"

/** The rules keep at most two rest days. */
private const val MAX_REST_DAYS = 2

private enum class ChallengePage { Main, Settings, Counter }

/** The changes of one screen, and why the last one was refused. */
@Stable
internal class Actions(private val scope: CoroutineScope) {
    /** The code of the last refusal, such as `no_task_enabled`, or "failed". */
    var problem by mutableStateOf<String?>(null)
        private set

    fun run(change: suspend () -> Unit) {
        scope.launch {
            problem = null
            try {
                change()
            } catch (e: CancellationException) {
                throw e
            } catch (e: CoreException) {
                problem = e.code
            } catch (e: Exception) {
                problem = "failed"
            }
        }
    }
}

@Composable
internal fun rememberActions(): Actions {
    val scope = rememberCoroutineScope()
    return remember(scope) { Actions(scope) }
}

@Composable
internal fun Problem(actions: Actions) {
    val problem = actions.problem ?: return
    InlineError(
        stringResource(
            when (problem) {
                "no_task_enabled" -> R.string.challenge_error_no_task
                "prayer_not_started" -> R.string.challenge_error_locked
                else -> R.string.error_save
            },
        ),
    )
}

/**
 * Keeps the challenge up to date while a screen that shows it is in front: on return, after
 * a change of place or method, when a prayer's time starts and at midnight.
 */
@Composable
internal fun FollowDay(repository: ChallengeRepository) {
    val lifecycle = LocalLifecycleOwner.current.lifecycle
    val settings by LocalAppGraph.current.settings.state.collectAsStateWithLifecycle()
    val state by repository.state.collectAsStateWithLifecycle()
    val next = (state as? ChallengeLoad.Ready)?.view?.nextChangeMs
    LaunchedEffect(lifecycle, settings, next) {
        lifecycle.repeatOnLifecycle(Lifecycle.State.RESUMED) {
            repository.refresh()
            if (next != null && next > System.currentTimeMillis()) {
                while (System.currentTimeMillis() < next) {
                    delay((next - System.currentTimeMillis()).coerceIn(1, 60_000))
                }
                repository.refresh()
            }
        }
    }
}

@Composable
fun ChallengeScreen() {
    val repository = LocalAppGraph.current.challenge
    val state by repository.state.collectAsStateWithLifecycle()
    var page by rememberSaveable { mutableStateOf(ChallengePage.Main) }
    var mode by rememberSaveable { mutableStateOf(CounterMode.Tasbih) }
    FollowDay(repository)

    val request by OpenRequests.target.collectAsState()
    LaunchedEffect(request) {
        if (request?.substringBefore('/') == ROUTE) {
            page = ChallengePage.Main
            OpenRequests.done()
        }
    }
    BackHandler(enabled = page != ChallengePage.Main) { page = ChallengePage.Main }

    fun openCounter(wanted: CounterMode) {
        mode = wanted
        page = ChallengePage.Counter
    }
    if (page == ChallengePage.Counter) {
        TasbihScreen(onBack = { page = ChallengePage.Main }, initial = mode)
        return
    }
    when (val current = state) {
        ChallengeLoad.Loading -> LoadingView()
        ChallengeLoad.Failed -> Retry(repository)
        is ChallengeLoad.Unreadable -> Unreadable(repository, current.newer) { openCounter(CounterMode.Free) }
        is ChallengeLoad.Ready -> if (page == ChallengePage.Settings) {
            ChallengeSettingsPage(current.view) { page = ChallengePage.Main }
        } else {
            ChallengeContent(current.view, onSettings = { page = ChallengePage.Settings }, onCounter = ::openCounter)
        }
    }
}

@Composable
private fun ChallengeContent(view: ChallengeView, onSettings: () -> Unit, onCounter: (CounterMode) -> Unit) {
    val actions = rememberActions()
    Box(Modifier.fillMaxSize()) {
        Page {
            Row(verticalAlignment = Alignment.CenterVertically) {
                Box(Modifier.weight(1f)) { PageHeader(stringResource(R.string.tab_challenge)) }
                IconButton(onClick = onSettings) {
                    Icon(Icons.Filled.Settings, stringResource(R.string.challenge_settings))
                }
            }
            Problem(actions)
            if (!view.local.introSeen) Intro(actions)
            if (view.sample) SampleNotice(actions)
            Hero(view)
            TaskList(view, actions, onCounter)
            OutlinedButton(
                onClick = { onCounter(CounterMode.Tasbih) },
                modifier = Modifier.fillMaxWidth().heightIn(min = 56.dp),
            ) {
                Icon(painterResource(R.drawable.ic_tasbih), contentDescription = null)
                Text(stringResource(R.string.tasbih_title), Modifier.padding(start = 8.dp))
            }
            PathSection(view)
            WeekSection(view.weeks)
            ChallengesSection(view, actions)
            BadgesSection(view.badges)
            ExcusedSection(view, actions)
        }
        RewardHost(Modifier.align(Alignment.TopCenter).padding(16.dp))
    }
}

/** A first visit: what the Path is, in three lines. */
@Composable
private fun Intro(actions: Actions) {
    val repository = LocalAppGraph.current.challenge
    SectionCard(stringResource(R.string.challenge_intro_title)) {
        Column(
            Modifier.padding(horizontal = 16.dp),
            verticalArrangement = Arrangement.spacedBy(4.dp),
        ) {
            listOf(R.string.challenge_intro_1, R.string.challenge_intro_2, R.string.challenge_intro_3).forEach {
                Text(stringResource(it), style = MaterialTheme.typography.bodyLarge)
            }
            Button(
                onClick = { actions.run { repository.introSeen() } },
                modifier = Modifier.align(Alignment.End).padding(top = 8.dp).heightIn(min = 48.dp),
            ) { Text(stringResource(R.string.challenge_intro_start)) }
        }
    }
}

/** Debug builds only: the history on screen is made up. */
@Composable
private fun SampleNotice(actions: Actions) {
    val repository = LocalAppGraph.current.challenge
    var asking by rememberSaveable { mutableStateOf(false) }
    Surface(
        Modifier.fillMaxWidth(),
        shape = RoundedCornerShape(16.dp),
        color = MaterialTheme.colorScheme.surfaceContainerHigh,
        border = BorderStroke(1.dp, Samt.colors.urgent),
    ) {
        Column(Modifier.padding(horizontal = 16.dp, vertical = 8.dp)) {
            Text(stringResource(R.string.challenge_sample), style = MaterialTheme.typography.bodyMedium)
            TextButton(onClick = { asking = true }, modifier = Modifier.align(Alignment.End)) {
                Text(stringResource(R.string.challenge_sample_clear))
            }
        }
    }
    if (asking) {
        Confirm(
            title = stringResource(R.string.challenge_sample_clear),
            body = stringResource(R.string.challenge_sample_clear_body),
            confirm = stringResource(R.string.challenge_sample_clear),
            onDismiss = { asking = false },
        ) { actions.run { repository.clearSample() } }
    }
}

@Composable
internal fun Confirm(title: String, body: String, confirm: String, onDismiss: () -> Unit, onConfirm: () -> Unit) {
    AlertDialog(
        onDismissRequest = onDismiss,
        title = { Text(title) },
        text = { Text(body) },
        confirmButton = {
            TextButton(
                onClick = {
                    onDismiss()
                    onConfirm()
                },
            ) { Text(confirm) }
        },
        dismissButton = { TextButton(onClick = onDismiss) { Text(stringResource(R.string.action_cancel)) } },
    )
}

/** The streak and how far today's goal is, on the same night sky as the countdown. */
@Composable
private fun Hero(view: ChallengeView) {
    val colors = Samt.colors
    val shape = RoundedCornerShape(24.dp)
    val streak = view.streak
    Column(
        Modifier
            .fillMaxWidth()
            .clip(shape)
            .background(Brush.linearGradient(listOf(colors.heroTop, colors.heroMiddle, colors.heroBottom)))
            .border(1.dp, colors.gold.copy(alpha = 0.45f), shape)
            .padding(horizontal = 20.dp, vertical = 16.dp),
        verticalArrangement = Arrangement.spacedBy(10.dp),
    ) {
        Column(Modifier.semantics(mergeDescendants = true) {}) {
            Text(stringResource(R.string.challenge_streak), style = MaterialTheme.typography.titleMedium)
            Text(
                if (streak.current > 0) daysText(streak.current) else stringResource(R.string.challenge_streak_start),
                style = if (streak.current > 0) {
                    MaterialTheme.typography.displaySmall
                } else {
                    MaterialTheme.typography.titleMedium
                },
                color = colors.goldStrong,
            )
            if (streak.longest > streak.current) {
                Text(
                    stringResource(R.string.challenge_longest, daysText(streak.longest)),
                    style = MaterialTheme.typography.bodySmall,
                )
            }
        }

        GoalProgress(view.day)

        Row(
            Modifier.semantics(mergeDescendants = true) {},
            verticalAlignment = Alignment.CenterVertically,
            horizontalArrangement = Arrangement.spacedBy(8.dp),
        ) {
            Row(Modifier.clearAndSetSemantics {}, horizontalArrangement = Arrangement.spacedBy(6.dp)) {
                repeat(MAX_REST_DAYS) { i ->
                    Box(
                        Modifier
                            .size(14.dp)
                            .clip(CircleShape)
                            .background(if (i < streak.restDays) colors.gold else Color.Transparent)
                            .border(1.5.dp, colors.gold, CircleShape),
                    )
                }
            }
            Text(
                stringResource(R.string.challenge_rest, streak.restDays.latin(), MAX_REST_DAYS.latin()),
                style = MaterialTheme.typography.bodyMedium,
            )
        }
        Text(stringResource(R.string.challenge_rest_hint), style = MaterialTheme.typography.bodySmall)
    }
}

@Composable
private fun GoalProgress(day: Day) {
    Column(Modifier.semantics(mergeDescendants = true) {}, verticalArrangement = Arrangement.spacedBy(6.dp)) {
        if (day.goal == 0) {
            Text(stringResource(R.string.challenge_no_goal), style = MaterialTheme.typography.titleMedium)
        } else {
            Text(
                stringResource(R.string.challenge_points_of_goal, day.points.latin(), day.goal.latin()),
                style = MaterialTheme.typography.titleMedium,
            )
            LinearProgressIndicator(
                progress = { (day.points.toFloat() / day.goal).coerceIn(0f, 1f) },
                modifier = Modifier.fillMaxWidth().heightIn(min = 8.dp).clearAndSetSemantics {},
                color = Samt.colors.goldStrong,
                trackColor = MaterialTheme.colorScheme.onSurface.copy(alpha = 0.16f),
                drawStopIndicator = {},
                gapSize = 0.dp,
            )
            Text(
                if (day.goalMet) {
                    stringResource(R.string.challenge_goal_met)
                } else {
                    stringResource(R.string.challenge_points_left, (day.goal - day.points).latin())
                },
                style = MaterialTheme.typography.bodyMedium,
                color = if (day.goalMet) Samt.colors.goldStrong else MaterialTheme.colorScheme.onSurface,
            )
        }
    }
}

@Composable
private fun Retry(repository: ChallengeRepository) {
    val actions = rememberActions()
    ErrorView({ actions.run { repository.refresh() } })
}

/** The history cannot be read: it stays as it is until the user asks to put it aside. */
@Composable
private fun Unreadable(repository: ChallengeRepository, newer: Boolean, onFreeCounter: () -> Unit) {
    val actions = rememberActions()
    var asking by rememberSaveable { mutableStateOf(false) }
    val button = Modifier.fillMaxWidth().heightIn(min = 48.dp)
    Page {
        PageHeader(stringResource(R.string.tab_challenge))
        Text(
            stringResource(if (newer) R.string.challenge_newer else R.string.challenge_unreadable),
            style = MaterialTheme.typography.bodyLarge,
        )
        Problem(actions)
        Button(onClick = { actions.run { repository.refresh() } }, modifier = button) {
            Text(stringResource(R.string.action_retry))
        }
        OutlinedButton(onClick = { asking = true }, modifier = button) {
            Text(stringResource(R.string.challenge_start_over))
        }
        TextButton(onClick = onFreeCounter, modifier = button) { Text(stringResource(R.string.tasbih_title)) }
    }
    if (asking) {
        Confirm(
            title = stringResource(R.string.challenge_start_over),
            body = stringResource(R.string.challenge_start_over_body),
            confirm = stringResource(R.string.challenge_start_over),
            onDismiss = { asking = false },
        ) { actions.run { repository.startOver() } }
    }
}

/** Today's progress, shown on the Today screen under the times. */
@Composable
fun ChallengeTodayCard() {
    val repository = LocalAppGraph.current.challenge
    val state by repository.state.collectAsStateWithLifecycle()
    FollowDay(repository)
    val current = state
    if (current == ChallengeLoad.Loading || current == ChallengeLoad.Failed) return

    val view = (current as? ChallengeLoad.Ready)?.view
    // A reward earned in the Adhkar reader meets the user here.
    RewardHost()
    Surface(
        Modifier
            .fillMaxWidth()
            .clip(RoundedCornerShape(16.dp))
            .clickable(onClickLabel = stringResource(R.string.tab_challenge), role = Role.Button) {
                OpenRequests.target.value = ROUTE
            },
        color = MaterialTheme.colorScheme.surfaceContainer,
    ) {
        Column(Modifier.padding(16.dp), verticalArrangement = Arrangement.spacedBy(8.dp)) {
            Row(horizontalArrangement = Arrangement.spacedBy(8.dp), verticalAlignment = Alignment.CenterVertically) {
                Text(
                    stringResource(R.string.tab_challenge),
                    style = MaterialTheme.typography.titleMedium,
                    color = MaterialTheme.colorScheme.primary,
                )
                if (view?.sample == true) {
                    Text(
                        stringResource(R.string.challenge_card_sample),
                        style = MaterialTheme.typography.labelSmall,
                        color = Samt.colors.urgent,
                    )
                }
                Box(Modifier.weight(1f), contentAlignment = Alignment.CenterEnd) {
                    if (view != null && view.streak.current > 0) {
                        Text(
                            daysText(view.streak.current),
                            style = MaterialTheme.typography.titleMedium,
                            color = Samt.colors.goldStrong,
                        )
                    }
                }
            }
            if (view == null) {
                Text(stringResource(R.string.challenge_card_unreadable), style = MaterialTheme.typography.bodyMedium)
            } else {
                GoalProgress(view.day)
                if (view.day.tasks.isNotEmpty()) {
                    Text(
                        stringResource(
                            R.string.challenge_card_tasks,
                            view.day.tasks.count { it.done }.latin(),
                            view.day.tasks.size.latin(),
                        ),
                        style = MaterialTheme.typography.bodySmall,
                        color = MaterialTheme.colorScheme.onSurfaceVariant,
                    )
                }
            }
        }
    }
}
