package com.motranisoft.samt.feature.challenge

import android.provider.Settings
import androidx.compose.animation.core.Animatable
import androidx.compose.animation.core.CubicBezierEasing
import androidx.compose.animation.core.tween
import androidx.compose.foundation.BorderStroke
import androidx.compose.foundation.Canvas
import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.foundation.verticalScroll
import androidx.compose.material3.Button
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Surface
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.remember
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.Path
import androidx.compose.ui.graphics.PathMeasure
import androidx.compose.ui.graphics.StrokeCap
import androidx.compose.ui.graphics.StrokeJoin
import androidx.compose.ui.graphics.drawscope.DrawScope
import androidx.compose.ui.graphics.drawscope.Stroke
import androidx.compose.ui.graphics.graphicsLayer
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.res.pluralStringResource
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.semantics.LiveRegionMode
import androidx.compose.ui.semantics.liveRegion
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.text.style.TextAlign
import androidx.compose.ui.unit.dp
import androidx.compose.ui.window.Dialog
import androidx.lifecycle.compose.collectAsStateWithLifecycle
import com.motranisoft.samt.LocalAppGraph
import com.motranisoft.samt.R
import com.motranisoft.samt.i18n.latin
import com.motranisoft.samt.theme.Samt
import kotlin.math.PI
import kotlin.math.cos
import kotlin.math.sin
import kotlinx.coroutines.delay

/** Starts fast and settles: the curve of everything that arrives. */
internal val Settle = CubicBezierEasing(0.23f, 1f, 0.32f, 1f)

private const val SMALL_SHOWN_MS = 2200L

/** The phone's "remove animations" setting. */
@Composable
fun rememberReduceMotion(): Boolean {
    val resolver = LocalContext.current.contentResolver
    return remember(resolver) {
        Settings.Global.getFloat(resolver, Settings.Global.ANIMATOR_DURATION_SCALE, 1f) == 0f
    }
}

/** A day with its number: "يومان", "7 أيام". */
@Composable
fun daysText(count: Int): String = pluralStringResource(R.plurals.challenge_days, count, count.latin())

/**
 * Shows the waiting reward and plays its tone. A finished task is a line where this is
 * placed; a goal, a badge or a challenge is a dialog. With [quiet] it is always the line, so
 * that someone counting without looking is not stopped by a window.
 */
@Composable
fun RewardHost(modifier: Modifier = Modifier, quiet: Boolean = false) {
    val repository = LocalAppGraph.current.challenge
    val reward by repository.reward.collectAsStateWithLifecycle()
    val counter by repository.counter.collectAsStateWithLifecycle()
    val context = LocalContext.current
    val shown = reward ?: return
    val sounds = counter.local?.sounds ?: return

    LaunchedEffect(shown.id) {
        if (repository.claimSound(shown) && sounds) Tones.play(context, shown.big)
    }
    if (shown.big && !quiet) {
        Celebration(shown) { repository.dismiss(shown) }
    } else {
        LaunchedEffect(shown.id) {
            delay(if (shown.big) SMALL_SHOWN_MS * 2 else SMALL_SHOWN_MS)
            repository.dismiss(shown)
        }
        DoneLine(shown, modifier.clickable { repository.dismiss(shown) })
    }
}

@Composable
private fun rewardLines(reward: Reward): List<String> = reward.earned
    // The large ones first, and a task only when there is nothing larger.
    .filter { it.big || !reward.big }
    .map { earned ->
        when (earned) {
            is Earned.TaskDone -> stringResource(R.string.challenge_reward_task, stringResource(earned.task.title))
            Earned.Goal -> stringResource(R.string.challenge_reward_goal)
            is Earned.BadgeWon -> stringResource(R.string.challenge_reward_badge, daysText(earned.streak))
            is Earned.ChallengeDone ->
                stringResource(R.string.challenge_reward_challenge, stringResource(earned.kind.title))
        }
    }
    .distinct()

/** A finished task: a check that fills once, with a ring that leaves it. */
@Composable
private fun DoneLine(reward: Reward, modifier: Modifier) {
    val still = rememberReduceMotion()
    val progress = remember(reward.id) { Animatable(if (still) 1f else 0f) }
    LaunchedEffect(reward.id) { progress.animateTo(1f, tween(420, easing = Settle)) }
    val gold = Samt.colors.gold
    val ink = MaterialTheme.colorScheme.onPrimary

    Surface(
        modifier
            .fillMaxWidth()
            .semantics { liveRegion = LiveRegionMode.Polite },
        shape = RoundedCornerShape(16.dp),
        color = MaterialTheme.colorScheme.primaryContainer,
        border = BorderStroke(1.dp, gold.copy(alpha = 0.6f)),
        shadowElevation = 4.dp,
    ) {
        Row(
            Modifier.heightIn(min = 56.dp).padding(horizontal = 16.dp, vertical = 8.dp),
            verticalAlignment = Alignment.CenterVertically,
            horizontalArrangement = Arrangement.spacedBy(14.dp),
        ) {
            Canvas(Modifier.size(32.dp)) {
                val t = progress.value
                val radius = size.minDimension / 2
                drawCircle(gold.copy(alpha = 1f - t), radius * (1f + 0.6f * t), style = Stroke(2.dp.toPx()))
                drawCircle(gold, radius * (0.8f + 0.2f * t))
                drawCheck(ink, t)
            }
            Column {
                rewardLines(reward).forEach {
                    Text(
                        it,
                        style = MaterialTheme.typography.titleMedium,
                        color = MaterialTheme.colorScheme.onPrimaryContainer,
                    )
                }
            }
        }
    }
}

private fun DrawScope.drawCheck(color: Color, progress: Float) {
    val path = Path().apply {
        moveTo(size.width * 0.28f, size.height * 0.52f)
        lineTo(size.width * 0.44f, size.height * 0.68f)
        lineTo(size.width * 0.73f, size.height * 0.36f)
    }
    val measure = PathMeasure().apply { setPath(path, false) }
    val part = Path()
    measure.getSegment(0f, measure.length * progress, part, true)
    drawPath(part, color, style = Stroke(3.dp.toPx(), cap = StrokeCap.Round, join = StrokeJoin.Round))
}

/** The goal, a badge or a challenge: an eight-pointed star is drawn, then fills. */
@Composable
private fun Celebration(reward: Reward, onClose: () -> Unit) {
    val still = rememberReduceMotion()
    val enter = remember(reward.id) { Animatable(if (still) 1f else 0f) }
    val draw = remember(reward.id) { Animatable(if (still) 1f else 0f) }
    LaunchedEffect(reward.id) {
        enter.animateTo(1f, tween(220, easing = Settle))
    }
    LaunchedEffect(reward.id) {
        draw.animateTo(1f, tween(1100, easing = Settle))
    }

    Dialog(onDismissRequest = onClose) {
        Surface(
            Modifier.fillMaxWidth().graphicsLayer {
                alpha = enter.value
                val scale = 0.95f + 0.05f * enter.value
                scaleX = scale
                scaleY = scale
            },
            shape = RoundedCornerShape(28.dp),
            color = MaterialTheme.colorScheme.surfaceContainerHigh,
            border = BorderStroke(1.dp, Samt.colors.gold.copy(alpha = 0.6f)),
        ) {
            Column(
                // Scrolls when a large font does not fit the screen.
                Modifier
                    .verticalScroll(rememberScrollState())
                    .padding(24.dp)
                    .semantics { liveRegion = LiveRegionMode.Polite },
                horizontalAlignment = Alignment.CenterHorizontally,
                verticalArrangement = Arrangement.spacedBy(12.dp),
            ) {
                val gold = Samt.colors.gold
                Canvas(Modifier.size(132.dp)) { drawStar(gold, draw.value) }
                rewardLines(reward).forEach {
                    Text(
                        it,
                        style = MaterialTheme.typography.titleLarge,
                        color = Samt.colors.goldStrong,
                        textAlign = TextAlign.Center,
                    )
                }
                Text(
                    stringResource(R.string.challenge_reward_wish),
                    style = MaterialTheme.typography.bodyLarge,
                    textAlign = TextAlign.Center,
                )
                Button(onClick = onClose, modifier = Modifier.heightIn(min = 48.dp)) {
                    Text(stringResource(R.string.challenge_reward_close))
                }
            }
        }
    }
}

/** The eight-pointed star of two squares, centred on [center]. */
internal fun starPath(center: Offset, radius: Float): Path {
    // Where the two squares cross, between two points.
    val inner = radius * 0.7654f
    return Path().apply {
        repeat(16) { i ->
            val angle = PI / 8 * i - PI / 2
            val reach = if (i % 2 == 0) radius else inner
            val x = center.x + reach * cos(angle).toFloat()
            val y = center.y + reach * sin(angle).toFloat()
            if (i == 0) moveTo(x, y) else lineTo(x, y)
        }
        close()
    }
}

private fun DrawScope.drawStar(gold: Color, progress: Float) {
    val radius = size.minDimension * 0.34f
    val star = starPath(center, radius)
    // The outline is drawn over the first two thirds, then the star fills.
    val outline = (progress * 1.5f).coerceAtMost(1f)
    val fill = ((progress - 0.55f) / 0.45f).coerceIn(0f, 1f)
    drawPath(star, gold.copy(alpha = 0.9f * fill))
    val measure = PathMeasure().apply { setPath(star, false) }
    val part = Path()
    measure.getSegment(0f, measure.length * outline, part, true)
    drawPath(part, gold, style = Stroke(2.5.dp.toPx(), cap = StrokeCap.Round, join = StrokeJoin.Round))
    // Eight sparks leave the points and rest there.
    repeat(8) { i ->
        val angle = PI / 4 * i - PI / 2
        val reach = radius * (1.15f + 0.3f * fill)
        val spark = center + Offset(reach * cos(angle).toFloat(), reach * sin(angle).toFloat())
        drawCircle(gold.copy(alpha = 0.7f * fill), 3.dp.toPx(), spark)
    }
}
