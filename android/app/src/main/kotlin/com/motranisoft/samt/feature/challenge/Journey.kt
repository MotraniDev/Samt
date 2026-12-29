package com.motranisoft.samt.feature.challenge

import androidx.compose.foundation.Canvas
import androidx.compose.foundation.background
import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.BoxWithConstraints
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.ExperimentalLayoutApi
import androidx.compose.foundation.layout.FlowRow
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxHeight
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.selection.selectable
import androidx.compose.foundation.selection.toggleable
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.material3.AlertDialog
import androidx.compose.material3.LinearProgressIndicator
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.OutlinedButton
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
import androidx.compose.ui.draw.clip
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.geometry.Size
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.Path
import androidx.compose.ui.graphics.PathEffect
import androidx.compose.ui.graphics.StrokeCap
import androidx.compose.ui.graphics.drawscope.DrawScope
import androidx.compose.ui.graphics.drawscope.Stroke
import androidx.compose.ui.platform.LocalLayoutDirection
import androidx.compose.ui.res.pluralStringResource
import androidx.compose.ui.res.stringArrayResource
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.semantics.clearAndSetSemantics
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.text.TextStyle
import androidx.compose.ui.text.style.TextAlign
import androidx.compose.ui.unit.LayoutDirection
import androidx.compose.ui.unit.dp
import com.motranisoft.samt.LocalAppGraph
import com.motranisoft.samt.R
import com.motranisoft.samt.core.CivilDate
import com.motranisoft.samt.i18n.civilText
import com.motranisoft.samt.i18n.latin
import com.motranisoft.samt.theme.Amiri
import com.motranisoft.samt.theme.Samt
import com.motranisoft.samt.ui.SectionCard
import java.time.LocalDate

/* The way walked so far: the path of days, the weeks, the challenges and the badges. */

private const val STEPS = 30
private const val PER_ROW = 6
private val ROW_HEIGHT = 56.dp

@Composable
private fun longDate(date: LocalDate): String =
    civilText(CivilDate(date.year, date.monthValue, date.dayOfMonth, date.dayOfWeek.value))

/** "20 ديسمبر". */
@Composable
private fun shortDate(date: LocalDate): String =
    "${date.dayOfMonth.latin()} ${stringArrayResource(R.array.civil_months)[date.monthValue - 1]}"

private val DayStatus.label
    get() = when (this) {
        DayStatus.Met -> R.string.challenge_day_met
        DayStatus.Partial -> R.string.challenge_day_partial
        DayStatus.Missed -> R.string.challenge_day_missed
        DayStatus.Rested -> R.string.challenge_day_rested
        DayStatus.Excused -> R.string.challenge_day_excused
        DayStatus.Today -> R.string.challenge_day_today
    }

/**
 * The path: thirty steps that wind from row to row, the oldest first, ending today. A new
 * history has the road still ahead of it.
 */
@Composable
internal fun PathSection(view: ChallengeView) {
    val days = view.path.takeLast(STEPS)
    var picked by rememberSaveable { mutableStateOf<String?>(null) }
    val selected = days.firstOrNull { it.date.toString() == picked } ?: days.lastOrNull()

    SectionCard(stringResource(R.string.challenge_path)) {
        Text(
            stringResource(R.string.challenge_path_hint),
            style = MaterialTheme.typography.bodySmall,
            color = MaterialTheme.colorScheme.onSurfaceVariant,
            modifier = Modifier.padding(horizontal = 16.dp),
        )
        Serpentine(days, selected?.date) { picked = it.toString() }
        if (selected != null) {
            Column(Modifier.padding(horizontal = 16.dp).semantics(mergeDescendants = true) {}) {
                Text(longDate(selected.date), style = MaterialTheme.typography.titleSmall)
                Text(stepDetail(selected), style = MaterialTheme.typography.bodyMedium)
            }
        }
        Legend()
    }
}

@Composable
private fun stepDetail(day: PathDay): String {
    val status = stringResource(day.status.label)
    val goal = day.goal ?: return status
    val points = stringResource(R.string.challenge_points_of_goal, day.points.latin(), goal.latin())
    return "$status — $points"
}

@Composable
private fun Serpentine(days: List<PathDay>, selected: LocalDate?, onSelect: (LocalDate) -> Unit) {
    val rows = STEPS / PER_ROW
    val rtl = LocalLayoutDirection.current == LayoutDirection.Rtl
    val gold = Samt.colors.gold
    val ahead = MaterialTheme.colorScheme.outlineVariant
    // The column of a step, counted from the start side: even rows run forward, odd rows back.
    fun column(step: Int) = (step % PER_ROW).let { if ((step / PER_ROW) % 2 == 0) it else PER_ROW - 1 - it }
    val walked = (days.size - 1).coerceAtLeast(0)

    BoxWithConstraints(Modifier.fillMaxWidth().padding(horizontal = 8.dp, vertical = 8.dp)) {
        val cell = maxWidth / PER_ROW
        Canvas(Modifier.fillMaxWidth().height(ROW_HEIGHT * rows)) {
            val width = cell.toPx()
            val row = ROW_HEIGHT.toPx()
            // Canvas x is physical: mirror it in Arabic.
            fun x(start: Float) = if (rtl) size.width - start else start
            fun center(step: Int) = Offset(x((column(step) + 0.5f) * width), (step / PER_ROW + 0.5f) * row)

            fun segment(from: Int, to: Int): Path = Path().apply {
                val a = center(from)
                moveTo(a.x, a.y)
                for (step in from + 1..to) {
                    val before = center(step - 1)
                    val next = center(step)
                    if (step % PER_ROW != 0) {
                        lineTo(next.x, next.y)
                    } else {
                        // The bend at the end of a row bulges towards the edge.
                        val outward = if (column(step) == 0) -1f else 1f
                        val bend = before.x + (if (rtl) -outward else outward) * width * 0.6f
                        cubicTo(bend, before.y, bend, next.y, next.x, next.y)
                    }
                }
            }

            val stroke = 3.dp.toPx()
            if (walked < STEPS - 1) {
                val dashes = PathEffect.dashPathEffect(floatArrayOf(4.dp.toPx(), 8.dp.toPx()))
                drawPath(segment(walked, STEPS - 1), ahead, style = Stroke(stroke, pathEffect = dashes))
            }
            if (walked > 0) {
                drawPath(segment(0, walked), gold.copy(alpha = 0.55f), style = Stroke(stroke, cap = StrokeCap.Round))
            }
        }
        Column {
            repeat(rows) { row ->
                Row {
                    val steps = (row * PER_ROW until (row + 1) * PER_ROW).toList()
                    (if (row % 2 == 0) steps else steps.reversed()).forEach { step ->
                        val day = days.getOrNull(step)
                        Box(Modifier.weight(1f).height(ROW_HEIGHT), contentAlignment = Alignment.Center) {
                            if (day == null) {
                                Canvas(Modifier.size(10.dp)) { drawCircle(ahead) }
                            } else {
                                Step(day, day.date == selected) { onSelect(day.date) }
                            }
                        }
                    }
                }
            }
        }
    }
}

/** One day. Each state differs in shape as well as colour. */
@Composable
private fun Step(day: PathDay, selected: Boolean, onSelect: () -> Unit) {
    val description = "${longDate(day.date)}: ${stringResource(day.status.label)}"
    Box(
        Modifier
            .fillMaxSize()
            .selectable(selected = selected, role = Role.Button, onClick = onSelect)
            .clearAndSetSemantics { contentDescription = description },
        contentAlignment = Alignment.Center,
    ) {
        val ring = if (selected) MaterialTheme.colorScheme.onSurface else null
        val met = day.goalMet
        Mark(day.status, met, day.goal, day.points, ring, Modifier.size(40.dp))
        Text(
            day.date.dayOfMonth.latin(),
            style = MaterialTheme.typography.labelMedium,
            color = if (met) MaterialTheme.colorScheme.onPrimary else MaterialTheme.colorScheme.onSurface,
        )
    }
}

@Composable
private fun Mark(
    status: DayStatus,
    met: Boolean,
    goal: Int?,
    points: Int,
    ring: Color?,
    modifier: Modifier,
) {
    val gold = Samt.colors.gold
    val strong = Samt.colors.goldStrong
    val muted = MaterialTheme.colorScheme.outline
    val card = MaterialTheme.colorScheme.surfaceContainer
    Canvas(modifier) {
        val scale = size.minDimension / 40.dp.toPx()
        val radius = 15.dp.toPx() * scale
        fun line(width: Float) = Stroke(width.dp.toPx() * scale, cap = StrokeCap.Round)
        // The path does not show through a step.
        drawCircle(card, radius)
        if (met) {
            drawCircle(gold, radius)
        } else {
            when (status) {
                DayStatus.Excused -> {
                    val dashes = PathEffect.dashPathEffect(floatArrayOf(4.dp.toPx(), 4.dp.toPx()))
                    drawCircle(muted, radius, style = Stroke(2.dp.toPx() * scale, pathEffect = dashes))
                }
                DayStatus.Rested -> {
                    drawCircle(gold, radius, style = line(2f))
                    drawBar(gold, radius, scale)
                }
                DayStatus.Today -> drawCircle(muted, radius, style = line(2f))
                else -> drawCircle(muted, radius, style = line(1.5f))
            }
            // How far the day went towards its goal.
            if (goal != null && goal > 0 && points > 0) {
                arc(strong, radius, 360f * (points.toFloat() / goal).coerceAtMost(1f), line(3f))
            }
        }
        if (status == DayStatus.Today) drawCircle(strong, radius + 4.dp.toPx() * scale, style = line(2f))
        if (ring != null) drawCircle(ring, radius + 4.dp.toPx() * scale, style = line(1.5f))
    }
}

private fun DrawScope.arc(color: Color, radius: Float, sweep: Float, style: Stroke) {
    drawArc(
        color,
        startAngle = -90f,
        sweepAngle = sweep,
        useCenter = false,
        topLeft = center - Offset(radius, radius),
        size = Size(radius * 2, radius * 2),
        style = style,
    )
}

/** The mark of a rest day: a bar under the number. */
private fun DrawScope.drawBar(color: Color, radius: Float, scale: Float) {
    val half = 5.dp.toPx() * scale
    drawLine(
        color,
        center + Offset(-half, radius * 0.62f),
        center + Offset(half, radius * 0.62f),
        strokeWidth = 2.5.dp.toPx() * scale,
        cap = StrokeCap.Round,
    )
}

@OptIn(ExperimentalLayoutApi::class)
@Composable
private fun Legend() {
    FlowRow(
        Modifier.padding(horizontal = 16.dp, vertical = 8.dp),
        horizontalArrangement = Arrangement.spacedBy(16.dp),
        verticalArrangement = Arrangement.spacedBy(4.dp),
    ) {
        listOf(DayStatus.Met, DayStatus.Partial, DayStatus.Rested, DayStatus.Excused, DayStatus.Missed)
            .forEach { status ->
                Row(
                    verticalAlignment = Alignment.CenterVertically,
                    horizontalArrangement = Arrangement.spacedBy(6.dp),
                ) {
                    val part = if (status == DayStatus.Partial) 1 else 0
                    Mark(status, status == DayStatus.Met, goal = 2, points = part, ring = null, Modifier.size(22.dp))
                    Text(stringResource(status.label), style = MaterialTheme.typography.labelSmall)
                }
            }
    }
}

/** This week beside the user's own earlier weeks. There is nobody else to compare with. */
@Composable
internal fun WeekSection(weeks: Weeks) {
    SectionCard(stringResource(R.string.challenge_week)) {
        if (weeks.bestWeek == 0) {
            Text(
                stringResource(R.string.challenge_week_none),
                style = MaterialTheme.typography.bodyMedium,
                color = MaterialTheme.colorScheme.onSurfaceVariant,
                modifier = Modifier.padding(horizontal = 16.dp),
            )
        }
        val most = maxOf(weeks.thisWeek, weeks.previousWeek, weeks.bestWeek, 1)
        WeekBar(stringResource(R.string.challenge_week_this), weeks.thisWeek, most, now = true)
        if (weeks.bestWeek > 0) {
            WeekBar(stringResource(R.string.challenge_week_previous), weeks.previousWeek, most)
            WeekBar(stringResource(R.string.challenge_week_best), weeks.bestWeek, most)
            if (weeks.thisWeek > weeks.bestWeek) {
                Text(
                    stringResource(R.string.challenge_week_record),
                    style = MaterialTheme.typography.bodyMedium,
                    color = Samt.colors.goldStrong,
                    modifier = Modifier.padding(horizontal = 16.dp),
                )
            }
        }
    }
}

@Composable
private fun WeekBar(label: String, points: Int, most: Int, now: Boolean = false) {
    Column(
        Modifier.padding(horizontal = 16.dp, vertical = 4.dp).semantics(mergeDescendants = true) {},
    ) {
        Row {
            Text(label, style = MaterialTheme.typography.bodyMedium, modifier = Modifier.weight(1f))
            Text(points.latin(), style = MaterialTheme.typography.titleSmall)
        }
        Box(
            Modifier
                .fillMaxWidth()
                .height(8.dp)
                .clip(RoundedCornerShape(50))
                .background(MaterialTheme.colorScheme.onSurface.copy(alpha = 0.12f)),
        ) {
            Box(
                Modifier
                    .fillMaxWidth(points.toFloat() / most)
                    .fillMaxHeight()
                    .clip(RoundedCornerShape(50))
                    .background(if (now) Samt.colors.goldStrong else MaterialTheme.colorScheme.outline),
            )
        }
    }
}

@Composable
internal fun ChallengesSection(view: ChallengeView, actions: Actions) {
    SectionCard(stringResource(R.string.challenge_challenges)) {
        view.challenges.forEach { ChallengeRow(it, view.settings, actions) }
    }
}

@Composable
private fun ChallengeRow(progress: ChallengeProgress, settings: RuleSettings, actions: Actions) {
    val repository = LocalAppGraph.current.challenge
    val kind = progress.kind
    val muted = MaterialTheme.colorScheme.onSurfaceVariant
    Column(
        Modifier.fillMaxWidth().padding(horizontal = 16.dp, vertical = 8.dp),
        verticalArrangement = Arrangement.spacedBy(4.dp),
    ) {
        Text(stringResource(kind.title), style = MaterialTheme.typography.titleLarge.copy(fontFamily = Amiri))
        Text(stringResource(kind.body), style = MaterialTheme.typography.bodyMedium, color = muted)
        if (progress.status != ChallengeStatus.NotStarted) {
            LinearProgressIndicator(
                progress = { (progress.daysDone.toFloat() / progress.daysNeeded).coerceIn(0f, 1f) },
                modifier = Modifier.fillMaxWidth().heightIn(min = 6.dp).clearAndSetSemantics {},
                color = Samt.colors.goldStrong,
                trackColor = MaterialTheme.colorScheme.onSurface.copy(alpha = 0.16f),
                drawStopIndicator = {},
                gapSize = 0.dp,
            )
            Row(horizontalArrangement = Arrangement.spacedBy(12.dp)) {
                Text(
                    stringResource(
                        R.string.challenge_progress,
                        progress.daysDone.latin(),
                        progress.daysNeeded.latin(),
                    ),
                    style = MaterialTheme.typography.titleSmall,
                )
                if (progress.status == ChallengeStatus.Active) {
                    Text(
                        pluralStringResource(
                            R.plurals.challenge_window_left,
                            progress.windowLeft,
                            progress.windowLeft.latin(),
                        ),
                        style = MaterialTheme.typography.bodyMedium,
                        color = muted,
                    )
                }
            }
        }
        when (progress.status) {
            ChallengeStatus.Completed -> Text(
                stringResource(R.string.challenge_completed),
                style = MaterialTheme.typography.titleSmall,
                color = Samt.colors.goldStrong,
            )
            ChallengeStatus.Ended ->
                Text(stringResource(R.string.challenge_ended), style = MaterialTheme.typography.bodyMedium)
            else -> Unit
        }
        if (progress.status != ChallengeStatus.Active) {
            if (kind.task in settings.disabled) {
                Text(
                    stringResource(R.string.challenge_needs_task, stringResource(kind.task.title)),
                    style = MaterialTheme.typography.bodySmall,
                    color = muted,
                )
            } else {
                OutlinedButton(
                    onClick = { actions.run { repository.startChallenge(kind) } },
                    modifier = Modifier.heightIn(min = 48.dp),
                ) {
                    val again = progress.status != ChallengeStatus.NotStarted
                    Text(stringResource(if (again) R.string.challenge_restart else R.string.challenge_start))
                }
            }
        }
    }
}

/** The streak lengths of the rules. */
private val BADGE_STREAKS = listOf(3, 7, 30, 100)

@Composable
internal fun BadgesSection(earned: List<Badge>) {
    SectionCard(stringResource(R.string.challenge_badges)) {
        Text(
            stringResource(R.string.challenge_badges_hint),
            style = MaterialTheme.typography.bodySmall,
            color = MaterialTheme.colorScheme.onSurfaceVariant,
            modifier = Modifier.padding(horizontal = 16.dp),
        )
        Row(Modifier.fillMaxWidth().padding(horizontal = 8.dp, vertical = 8.dp)) {
            BADGE_STREAKS.forEach { streak ->
                val badge = earned.firstOrNull { it.streak == streak }
                Medal(streak, badge?.date, Modifier.weight(1f))
            }
        }
    }
}

/** A star with its number: filled once earned, an outline before. */
@Composable
private fun Medal(streak: Int, date: LocalDate?, modifier: Modifier) {
    val days = daysText(streak)
    val description = if (date != null) {
        stringResource(R.string.challenge_badge_earned, days, longDate(date))
    } else {
        stringResource(R.string.challenge_badge_ahead, days)
    }
    val gold = Samt.colors.gold
    val muted = MaterialTheme.colorScheme.outline
    Column(
        modifier.padding(horizontal = 3.dp).clearAndSetSemantics { contentDescription = description },
        horizontalAlignment = Alignment.CenterHorizontally,
    ) {
        Box(contentAlignment = Alignment.Center) {
            Canvas(Modifier.size(56.dp)) {
                val star = starPath(center, size.minDimension / 2 - 2.dp.toPx())
                if (date != null) {
                    drawPath(star, gold)
                } else {
                    drawPath(star, muted, style = Stroke(1.5.dp.toPx()))
                }
            }
            Text(
                streak.latin(),
                style = TextStyle(
                    fontFamily = MaterialTheme.typography.titleMedium.fontFamily,
                    fontSize = MaterialTheme.typography.labelLarge.fontSize,
                ),
                color = if (date != null) MaterialTheme.colorScheme.onPrimary else MaterialTheme.colorScheme.onSurface,
            )
        }
        Text(days, style = MaterialTheme.typography.labelSmall, textAlign = TextAlign.Center)
        if (date != null) {
            Text(
                shortDate(date),
                style = MaterialTheme.typography.labelSmall,
                color = MaterialTheme.colorScheme.onSurfaceVariant,
                textAlign = TextAlign.Center,
            )
        }
    }
}

/** Excused days: a switch. No reason is asked, and none is stored. */
@Composable
internal fun ExcusedSection(view: ChallengeView, actions: Actions) {
    val repository = LocalAppGraph.current.challenge
    val since = view.pausedSince
    var asking by rememberSaveable { mutableStateOf(false) }

    SectionCard {
        Row(
            Modifier
                .fillMaxWidth()
                .toggleable(value = since != null, role = Role.Switch) { on ->
                    if (on) asking = true else actions.run { repository.endPause() }
                }
                .padding(horizontal = 16.dp, vertical = 4.dp),
            verticalAlignment = Alignment.CenterVertically,
            horizontalArrangement = Arrangement.spacedBy(12.dp),
        ) {
            Column(Modifier.weight(1f)) {
                Text(stringResource(R.string.challenge_excused), style = MaterialTheme.typography.titleMedium)
                Text(
                    stringResource(R.string.challenge_excused_body),
                    style = MaterialTheme.typography.bodySmall,
                    color = MaterialTheme.colorScheme.onSurfaceVariant,
                )
                if (since != null) {
                    Text(
                        stringResource(R.string.challenge_excused_since, shortDate(since)),
                        style = MaterialTheme.typography.bodyMedium,
                        color = Samt.colors.goldStrong,
                    )
                }
            }
            Switch(checked = since != null, onCheckedChange = null)
        }
    }

    if (asking) {
        fun start(from: LocalDate) {
            asking = false
            actions.run { repository.startPause(from) }
        }
        AlertDialog(
            onDismissRequest = { asking = false },
            title = { Text(stringResource(R.string.challenge_excused_when)) },
            // Three choices do not fit a row on a narrow screen: stacked, in reading order.
            confirmButton = {
                Column(horizontalAlignment = Alignment.End) {
                    TextButton(onClick = { start(view.today) }) {
                        Text(stringResource(R.string.challenge_excused_today))
                    }
                    TextButton(onClick = { start(view.today.minusDays(1)) }) {
                        Text(stringResource(R.string.challenge_excused_yesterday))
                    }
                    TextButton(onClick = { asking = false }) { Text(stringResource(R.string.action_cancel)) }
                }
            },
        )
    }
}
