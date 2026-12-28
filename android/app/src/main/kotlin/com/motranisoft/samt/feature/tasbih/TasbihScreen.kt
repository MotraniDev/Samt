package com.motranisoft.samt.feature.tasbih

import android.view.HapticFeedbackConstants
import androidx.compose.foundation.Canvas
import androidx.compose.foundation.background
import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.BoxWithConstraints
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.material3.ExperimentalMaterial3Api
import androidx.compose.material3.Icon
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.SegmentedButton
import androidx.compose.material3.SegmentedButtonDefaults
import androidx.compose.material3.SingleChoiceSegmentedButtonRow
import androidx.compose.material3.Text
import androidx.compose.material3.TextButton
import androidx.compose.runtime.Composable
import androidx.compose.runtime.DisposableEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.rememberCoroutineScope
import androidx.compose.runtime.saveable.rememberSaveable
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.geometry.Size
import androidx.compose.ui.graphics.StrokeCap
import androidx.compose.ui.graphics.drawscope.Stroke
import androidx.compose.ui.platform.LocalDensity
import androidx.compose.ui.platform.LocalView
import androidx.compose.ui.res.painterResource
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.semantics.stateDescription
import androidx.compose.ui.text.TextStyle
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.style.TextAlign
import androidx.compose.ui.text.style.TextDirection
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.min
import androidx.lifecycle.compose.collectAsStateWithLifecycle
import com.motranisoft.samt.LocalAppGraph
import com.motranisoft.samt.R
import com.motranisoft.samt.feature.challenge.ChallengeLoad
import com.motranisoft.samt.feature.challenge.Confirm
import com.motranisoft.samt.feature.challenge.CounterMode
import com.motranisoft.samt.feature.challenge.FollowDay
import com.motranisoft.samt.feature.challenge.RewardHost
import com.motranisoft.samt.feature.challenge.TaskState
import com.motranisoft.samt.feature.challenge.challenge
import com.motranisoft.samt.i18n.latin
import com.motranisoft.samt.theme.Amiri
import com.motranisoft.samt.theme.Samt
import com.motranisoft.samt.ui.ErrorView
import com.motranisoft.samt.ui.InlineError
import com.motranisoft.samt.ui.LoadingView
import com.motranisoft.samt.ui.PageHeader
import kotlinx.coroutines.launch

private val CounterMode.label
    get() = when (this) {
        CounterMode.Tasbih -> R.string.tasbih_mode_tasbih
        CounterMode.Istighfar -> R.string.tasbih_mode_istighfar
        CounterMode.Free -> R.string.tasbih_mode_free
    }

/**
 * The counter: nearly the whole screen is the button, so it works without looking. Every tap
 * is felt, and reaching the day's target is felt differently.
 */
@OptIn(ExperimentalMaterial3Api::class)
@Composable
fun TasbihScreen(onBack: () -> Unit, initial: CounterMode = CounterMode.Tasbih) {
    val repository = LocalAppGraph.current.challenge
    val state by repository.state.collectAsStateWithLifecycle()
    val counter by repository.counter.collectAsStateWithLifecycle()
    var chosen by rememberSaveable { mutableStateOf(initial) }
    var failed by rememberSaveable { mutableStateOf(false) }
    var asking by rememberSaveable { mutableStateOf(false) }
    val scope = rememberCoroutineScope()
    FollowDay(repository)

    val view = (state as? ChallengeLoad.Ready)?.view
    if (counter.local == null) {
        // Neither the history nor the counter's own file could be read.
        return if (state == ChallengeLoad.Failed) {
            ErrorView({ scope.launch { repository.refresh() } })
        } else {
            LoadingView()
        }
    }

    // A counter for a task that is off, or for a history that cannot be read, is not offered.
    val modes = CounterMode.entries.filter { mode -> mode.task == null || view?.day?.state(mode.task) != null }
    val mode = chosen.takeIf { it in modes } ?: modes.first()
    val count = counter.shown(mode)
    val task: TaskState? = mode.task?.let { view?.day?.state(it) }
    // The day's total, with the taps not written yet.
    val total = task?.let { it.count + (counter.pending[mode] ?: 0) }

    val screen = LocalView.current
    DisposableEffect(screen) {
        screen.keepScreenOn = true
        onDispose { screen.keepScreenOn = false }
    }

    fun tap(by: Int) {
        val reached = by > 0 && task != null && total == task.target - 1
        screen.performHapticFeedback(
            if (reached) HapticFeedbackConstants.LONG_PRESS else HapticFeedbackConstants.VIRTUAL_KEY,
        )
        val written = repository.count(mode, by)
        scope.launch { failed = !written.await() }
    }

    Box(Modifier.fillMaxSize()) {
        Column(
            Modifier.fillMaxSize().padding(horizontal = 16.dp, vertical = 12.dp),
            verticalArrangement = Arrangement.spacedBy(8.dp),
        ) {
            PageHeader(stringResource(R.string.tasbih_title), onBack)
            SingleChoiceSegmentedButtonRow(Modifier.fillMaxWidth()) {
                modes.forEachIndexed { index, entry ->
                    SegmentedButton(
                        selected = entry == mode,
                        onClick = { chosen = entry },
                        shape = SegmentedButtonDefaults.itemShape(index, modes.size),
                        modifier = Modifier.heightIn(min = 48.dp),
                    ) { Text(stringResource(entry.label)) }
                }
            }
            if (state is ChallengeLoad.Unreadable) InlineError(stringResource(R.string.tasbih_unreadable))
            if (failed) InlineError(stringResource(R.string.error_save))
            // Away from the thumb, so that a tap meant to count never lands on them.
            Row(Modifier.fillMaxWidth(), horizontalArrangement = Arrangement.SpaceBetween) {
                TextButton(onClick = { tap(-1) }, enabled = count > 0, modifier = Modifier.heightIn(min = 48.dp)) {
                    Icon(painterResource(R.drawable.ic_undo), contentDescription = null)
                    Text(stringResource(R.string.tasbih_undo), Modifier.padding(start = 8.dp))
                }
                TextButton(onClick = { asking = true }, enabled = count > 0, modifier = Modifier.heightIn(min = 48.dp)) {
                    Text(stringResource(R.string.tasbih_reset))
                }
            }
            TapArea(mode, count, task, total, Modifier.weight(1f).fillMaxWidth()) { tap(1) }
        }
        // A line, never a window: counting goes on under it.
        RewardHost(Modifier.align(Alignment.TopCenter).padding(16.dp), quiet = true)
    }

    if (asking) {
        Confirm(
            title = stringResource(R.string.tasbih_reset_title),
            body = stringResource(
                if (mode.task == null) R.string.tasbih_reset_body_free else R.string.tasbih_reset_body,
            ),
            confirm = stringResource(R.string.tasbih_reset_confirm),
            onDismiss = { asking = false },
        ) { scope.launch { failed = runCatching { repository.resetCounter(mode) }.isFailure } }
    }
}

@Composable
private fun TapArea(
    mode: CounterMode,
    count: Int,
    task: TaskState?,
    total: Int?,
    modifier: Modifier,
    onTap: () -> Unit,
) {
    val gold = Samt.colors.gold
    val strong = Samt.colors.goldStrong
    val track = MaterialTheme.colorScheme.onSurface.copy(alpha = 0.12f)
    val spoken = count.latin()
    BoxWithConstraints(
        modifier
            .clip(RoundedCornerShape(28.dp))
            .background(MaterialTheme.colorScheme.surfaceContainer)
            .clickable(onClickLabel = stringResource(R.string.tasbih_count_action), role = Role.Button, onClick = onTap)
            .semantics(mergeDescendants = true) { stateDescription = spoken },
        contentAlignment = Alignment.Center,
    ) {
        val side = min(maxWidth, maxHeight)
        Canvas(Modifier.fillMaxSize()) {
            val width = 8.dp.toPx()
            val radius = side.toPx() / 2 - width * 2
            if (radius <= 0) return@Canvas
            drawCircle(track, radius, style = Stroke(width))
            if (task != null && total != null) {
                drawArc(
                    color = if (total >= task.target) strong else gold,
                    startAngle = -90f,
                    sweepAngle = 360f * (total.toFloat() / task.target).coerceIn(0f, 1f),
                    useCenter = false,
                    topLeft = center - Offset(radius, radius),
                    size = Size(radius * 2, radius * 2),
                    style = Stroke(width, cap = StrokeCap.Round),
                )
            }
        }
        Column(
            Modifier.padding(horizontal = 32.dp),
            horizontalAlignment = Alignment.CenterHorizontally,
        ) {
            val phrase = when (mode) {
                CounterMode.Tasbih -> R.string.tasbih_phrase
                CounterMode.Istighfar -> R.string.tasbih_istighfar_phrase
                CounterMode.Free -> R.string.tasbih_free_note
            }
            Text(
                stringResource(phrase),
                style = if (mode == CounterMode.Free) {
                    MaterialTheme.typography.bodyMedium
                } else {
                    MaterialTheme.typography.headlineSmall.copy(fontFamily = Amiri)
                },
                textAlign = TextAlign.Center,
            )
            // As large as the circle allows, whatever the font scale of the phone.
            val size = with(LocalDensity.current) { (side / 4).coerceAtMost(96.dp).toSp() }
            Text(
                spoken,
                style = TextStyle(
                    fontFamily = MaterialTheme.typography.displayLarge.fontFamily,
                    fontWeight = FontWeight.Bold,
                    fontSize = size,
                    lineHeight = size * 1.3f,
                    textDirection = TextDirection.Ltr,
                ),
                color = strong,
                maxLines = 1,
            )
            if (task != null && total != null) {
                Text(
                    stringResource(R.string.tasbih_today, total.latin(), task.target.latin()),
                    style = MaterialTheme.typography.titleMedium,
                    textAlign = TextAlign.Center,
                )
            }
            Text(
                stringResource(R.string.tasbih_hint),
                style = MaterialTheme.typography.bodySmall,
                color = MaterialTheme.colorScheme.onSurfaceVariant,
                textAlign = TextAlign.Center,
            )
        }
    }
}
