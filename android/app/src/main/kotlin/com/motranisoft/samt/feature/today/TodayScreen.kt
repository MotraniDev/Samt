package com.motranisoft.samt.feature.today

import androidx.compose.foundation.BorderStroke
import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.BoxWithConstraints
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.ExperimentalLayoutApi
import androidx.compose.foundation.layout.FlowRow
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.filled.LocationOn
import androidx.compose.material3.Icon
import androidx.compose.material3.LinearProgressIndicator
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Surface
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableLongStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.alpha
import androidx.compose.ui.draw.clip
import androidx.compose.ui.graphics.Brush
import androidx.compose.ui.platform.LocalDensity
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.semantics.clearAndSetSemantics
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.text.TextStyle
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.style.TextAlign
import androidx.compose.ui.text.style.TextDirection
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import androidx.lifecycle.Lifecycle
import androidx.lifecycle.compose.LocalLifecycleOwner
import androidx.lifecycle.compose.collectAsStateWithLifecycle
import androidx.lifecycle.repeatOnLifecycle
import androidx.lifecycle.viewmodel.compose.viewModel
import com.motranisoft.samt.LocalAppGraph
import com.motranisoft.samt.R
import com.motranisoft.samt.core.PrayerDay
import com.motranisoft.samt.core.PrayerRow
import com.motranisoft.samt.feature.challenge.ChallengeTodayChip
import com.motranisoft.samt.feature.challenge.RewardHost
import com.motranisoft.samt.i18n.civilText
import com.motranisoft.samt.i18n.hijriText
import com.motranisoft.samt.i18n.ltr
import com.motranisoft.samt.i18n.prayerName
import com.motranisoft.samt.i18n.signed
import com.motranisoft.samt.theme.Amiri
import com.motranisoft.samt.theme.Samt
import com.motranisoft.samt.ui.ErrorView
import com.motranisoft.samt.ui.LoadingView
import com.motranisoft.samt.ui.Page
import kotlinx.coroutines.delay

@Composable
fun TodayScreen(onChangeLocation: () -> Unit) {
    val graph = LocalAppGraph.current
    val model: TodayViewModel = viewModel { TodayViewModel(graph.core, graph.settings) }
    val state by model.state.collectAsStateWithLifecycle()
    var now by remember { mutableLongStateOf(System.currentTimeMillis()) }

    // Ticks on the second, only while the screen is in front.
    val lifecycle = LocalLifecycleOwner.current.lifecycle
    LaunchedEffect(lifecycle) {
        lifecycle.repeatOnLifecycle(Lifecycle.State.RESUMED) {
            // The clock or the time zone may have changed while away.
            model.refresh()
            while (true) {
                now = System.currentTimeMillis()
                delay(1000 - now % 1000)
            }
        }
    }

    when (val current = state) {
        TodayState.Loading -> LoadingView()
        TodayState.Failed -> ErrorView(model::refresh)
        is TodayState.Ready -> {
            val day = current.day
            LaunchedEffect(day, now) {
                if (Countdown.isStale(day, now)) model.refresh()
            }
            TodayContent(day, now, onChangeLocation)
        }
    }
}

/** The screen for a given moment, without clock or storage. */
@Composable
fun TodayContent(day: PrayerDay, nowMs: Long, onChangeLocation: () -> Unit) {
    BoxWithConstraints(Modifier.fillMaxSize()) {
        // Short screens get tighter spacing, so the whole day still shows without scrolling.
        // The page can still scroll for very small screens or very large text.
        val compact = maxHeight < 700.dp
        Page(gap = if (compact) 6.dp else 12.dp) {
            DayHeader(day, onChangeLocation, compact)
            RewardHost()
            CountdownHero(day, nowMs, compact)
            Column(verticalArrangement = Arrangement.spacedBy(if (compact) 3.dp else 6.dp)) {
                day.rows.forEach { PrayerTimeRow(it, compact) }
            }
            Row(Modifier.fillMaxWidth().padding(horizontal = 8.dp), horizontalArrangement = Arrangement.SpaceBetween) {
                day.imsak?.let { Footnote(stringResource(R.string.prayer_imsak), it) }
                day.midnight?.let { Footnote(stringResource(R.string.prayer_midnight), it) }
            }
        }
    }
}

@Composable
private fun Footnote(label: String, time: String) {
    Row(horizontalArrangement = Arrangement.spacedBy(6.dp)) {
        val color = MaterialTheme.colorScheme.onSurfaceVariant
        Text(label, style = MaterialTheme.typography.bodySmall, color = color)
        Text(time, style = MaterialTheme.typography.bodySmall, color = color)
    }
}

@OptIn(ExperimentalLayoutApi::class)
@Composable
private fun DayHeader(day: PrayerDay, onChangeLocation: () -> Unit, compact: Boolean) {
    Column {
        val change = stringResource(R.string.today_change_location, day.locationName)
        Row(Modifier.fillMaxWidth(), verticalAlignment = Alignment.CenterVertically) {
            Box(Modifier.weight(1f)) {
                Row(
                    Modifier
                        .clickable(role = Role.Button, onClick = onChangeLocation)
                        .semantics { contentDescription = change }
                        .heightIn(min = 48.dp),
                    verticalAlignment = Alignment.CenterVertically,
                    horizontalArrangement = Arrangement.spacedBy(6.dp),
                ) {
                    Icon(Icons.Filled.LocationOn, null, tint = Samt.colors.gold)
                    Text(
                        day.locationName,
                        style = MaterialTheme.typography.titleMedium.copy(textDirection = TextDirection.Content),
                    )
                }
            }
            ChallengeTodayChip()
        }
        // On a short screen the two dates share a line, and wrap if they do not fit.
        if (compact) {
            FlowRow(horizontalArrangement = Arrangement.spacedBy(10.dp)) {
                HijriLine(day, Modifier.align(Alignment.CenterVertically))
                CivilLine(day, Modifier.align(Alignment.CenterVertically))
            }
        } else {
            HijriLine(day)
            CivilLine(day)
        }
    }
}

@Composable
private fun HijriLine(day: PrayerDay, modifier: Modifier = Modifier) {
    Row(modifier, verticalAlignment = Alignment.CenterVertically, horizontalArrangement = Arrangement.spacedBy(10.dp)) {
        Text(
            hijriText(day.hijri),
            style = MaterialTheme.typography.titleLarge.copy(fontFamily = Amiri),
            color = Samt.colors.goldStrong,
        )
        if (day.isRamadan) Badge(stringResource(R.string.today_ramadan))
    }
}

@Composable
private fun CivilLine(day: PrayerDay, modifier: Modifier = Modifier) {
    Text(
        civilText(day.date),
        modifier = modifier,
        style = MaterialTheme.typography.bodyMedium,
        color = MaterialTheme.colorScheme.onSurfaceVariant,
    )
}

@Composable
private fun Badge(label: String) {
    Surface(
        shape = RoundedCornerShape(50),
        color = MaterialTheme.colorScheme.primaryContainer,
        border = BorderStroke(1.dp, Samt.colors.gold),
    ) {
        Text(label, style = MaterialTheme.typography.labelSmall, modifier = Modifier.padding(horizontal = 10.dp, vertical = 2.dp))
    }
}

/** The signature element: how long until the next Adhan. */
@Composable
private fun CountdownHero(day: PrayerDay, nowMs: Long, compact: Boolean) {
    val next = day.next ?: return
    val colors = Samt.colors
    val remaining = next.epochMs - nowMs
    val accent = if (Countdown.isFinalStretch(remaining)) colors.urgent else colors.goldStrong
    val shape = RoundedCornerShape(24.dp)
    Column(
        Modifier
            .fillMaxWidth()
            .clip(shape)
            .background(Brush.linearGradient(listOf(colors.heroTop, colors.heroMiddle, colors.heroBottom)))
            .border(1.dp, colors.gold.copy(alpha = 0.45f), shape)
            .padding(horizontal = 16.dp, vertical = if (compact) 8.dp else 12.dp),
        horizontalAlignment = Alignment.CenterHorizontally,
        verticalArrangement = Arrangement.spacedBy(if (compact) 2.dp else 4.dp),
    ) {
        Text(
            stringResource(R.string.today_time_until, prayerName(next)),
            style = MaterialTheme.typography.titleMedium,
            textAlign = TextAlign.Center,
        )
        BoxWithConstraints(Modifier.fillMaxWidth(), contentAlignment = Alignment.Center) {
            // As large as the card allows, whatever the font scale of the phone.
            val size = with(LocalDensity.current) { minOf(maxWidth / 5f, if (compact) 40.dp else 64.dp).toSp() }
            Text(
                Countdown.format(remaining),
                style = TextStyle(
                    fontFamily = MaterialTheme.typography.displayLarge.fontFamily,
                    fontWeight = FontWeight.Bold,
                    fontSize = size,
                    lineHeight = size * 1.2f,
                    textDirection = TextDirection.Ltr,
                ),
                color = accent,
                maxLines = 1,
            )
        }
        day.previous?.takeUnless { compact }?.let { previous ->
            LinearProgressIndicator(
                progress = { Countdown.progress(previous.epochMs, next.epochMs, nowMs) },
                modifier = Modifier.fillMaxWidth().clearAndSetSemantics {},
                color = accent,
                trackColor = MaterialTheme.colorScheme.onSurface.copy(alpha = 0.16f),
                drawStopIndicator = {},
                gapSize = 0.dp,
            )
        }
    }
}

@Composable
private fun PrayerTimeRow(row: PrayerRow, compact: Boolean) {
    val colors = Samt.colors
    val shape = RoundedCornerShape(16.dp)
    val background = if (row.isNext) {
        MaterialTheme.colorScheme.secondaryContainer
    } else {
        MaterialTheme.colorScheme.surfaceContainer
    }
    // A passed prayer is quieter, and still readable.
    val quiet = if (row.passed && !row.isNext) 0.68f else 1f
    Box(
        Modifier
            .fillMaxWidth()
            .clip(shape)
            .background(background)
            .border(if (row.isNext) 1.5.dp else 0.dp, if (row.isNext) colors.gold else background, shape)
            .semantics(mergeDescendants = true) {}
            .heightIn(min = if (compact) 36.dp else 54.dp)
            .padding(horizontal = 16.dp, vertical = if (compact) 0.dp else 2.dp),
        contentAlignment = Alignment.Center,
    ) {
        Row(Modifier.fillMaxWidth().alpha(quiet), verticalAlignment = Alignment.CenterVertically) {
            Row(
                Modifier.weight(1f),
                verticalAlignment = Alignment.CenterVertically,
                horizontalArrangement = Arrangement.spacedBy(10.dp),
            ) {
                Text(
                    prayerName(row.moment),
                    style = MaterialTheme.typography.titleLarge.copy(
                        fontFamily = Amiri,
                        fontSize = if (compact) 19.sp else 22.sp,
                        fontWeight = if (row.isNext) FontWeight.Bold else FontWeight.Normal,
                    ),
                )
                if (row.isNext) Badge(stringResource(R.string.today_next_badge))
                if (row.adjustment != 0) {
                    Text(
                        stringResource(R.string.today_adjusted, ltr(row.adjustment.signed())),
                        style = MaterialTheme.typography.labelSmall,
                        color = MaterialTheme.colorScheme.onSurfaceVariant,
                    )
                }
            }
            Text(
                row.moment.time,
                style = MaterialTheme.typography.titleLarge,
                color = if (row.isNext) colors.goldStrong else colors.gold,
            )
        }
    }
}
