package com.motranisoft.samt.feature.timetable

import android.content.Context
import androidx.compose.foundation.background
import androidx.compose.foundation.horizontalScroll
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.BoxWithConstraints
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.layout.widthIn
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.verticalScroll
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.automirrored.filled.KeyboardArrowLeft
import androidx.compose.material.icons.automirrored.filled.KeyboardArrowRight
import androidx.compose.material3.Button
import androidx.compose.material3.Icon
import androidx.compose.material3.IconButton
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Text
import androidx.compose.material3.TextButton
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableIntStateOf
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberCoroutineScope
import androidx.compose.runtime.saveable.rememberSaveable
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.platform.LocalDensity
import androidx.compose.ui.res.stringArrayResource
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.semantics.clearAndSetSemantics
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.heading
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.style.TextAlign
import androidx.compose.ui.unit.dp
import androidx.lifecycle.Lifecycle
import androidx.lifecycle.compose.LocalLifecycleOwner
import androidx.lifecycle.compose.collectAsStateWithLifecycle
import androidx.lifecycle.repeatOnLifecycle
import com.motranisoft.samt.LocalAppGraph
import com.motranisoft.samt.R
import com.motranisoft.samt.core.CivilDate
import com.motranisoft.samt.core.Settings
import com.motranisoft.samt.core.SettingsState
import com.motranisoft.samt.core.prayerDay
import com.motranisoft.samt.i18n.AppLanguage
import com.motranisoft.samt.i18n.latin
import com.motranisoft.samt.i18n.ltr
import com.motranisoft.samt.i18n.methodNameRes
import com.motranisoft.samt.i18n.prayerNameRes
import com.motranisoft.samt.theme.Samt
import com.motranisoft.samt.ui.ErrorView
import com.motranisoft.samt.ui.InlineError
import com.motranisoft.samt.ui.LoadingView
import com.motranisoft.samt.ui.PageHeader
import java.time.YearMonth
import kotlinx.coroutines.CancellationException
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.launch
import kotlinx.coroutines.withContext

private sealed interface TimetableState {
    data object Loading : TimetableState
    data class Ready(val month: YearMonth, val days: List<TimetableDay>, val today: CivilDate) : TimetableState
    data object Failed : TimetableState
}

@Composable
fun TimetableScreen(onBack: () -> Unit) {
    val state by LocalAppGraph.current.settings.state.collectAsStateWithLifecycle()
    val settings = (state as? SettingsState.Ready)?.settings ?: return LoadingView()
    Timetable(settings, onBack)
}

@Composable
private fun Timetable(settings: Settings, onBack: () -> Unit) {
    val core = LocalAppGraph.current.core
    // Months from the current one, so that "this month" follows the date.
    var offset by rememberSaveable { mutableIntStateOf(0) }
    var attempt by remember { mutableIntStateOf(0) }
    val lifecycle = LocalLifecycleOwner.current.lifecycle
    LaunchedEffect(lifecycle) {
        lifecycle.repeatOnLifecycle(Lifecycle.State.RESUMED) { attempt++ }
    }

    // The month on screen stays until the next one is read.
    var state by remember { mutableStateOf<TimetableState>(TimetableState.Loading) }
    LaunchedEffect(settings, offset, attempt) {
        state = try {
            val today = core.prayerDay(System.currentTimeMillis()).date
            val month = YearMonth.of(today.year, today.month).plusMonths(offset.toLong())
            TimetableState.Ready(month, core.timetable(month), today)
        } catch (e: CancellationException) {
            throw e
        } catch (e: Exception) {
            TimetableState.Failed
        }
    }

    when (val current = state) {
        TimetableState.Loading -> LoadingView()
        TimetableState.Failed -> ErrorView({ attempt++ })
        is TimetableState.Ready -> Column(
            Modifier.fillMaxWidth().verticalScroll(rememberScrollState()).padding(vertical = 12.dp),
            horizontalAlignment = Alignment.CenterHorizontally,
            verticalArrangement = Arrangement.spacedBy(12.dp),
        ) {
            val margin = Modifier.widthIn(max = 600.dp).fillMaxWidth().padding(horizontal = 12.dp)
            Column(margin) { PageHeader(stringResource(R.string.timetable_title), onBack) }
            Column(margin) {
                MonthHeader(current, onStep = { offset += it }, onToday = { offset = 0 }.takeIf { offset != 0 })
                Fact(settings.activeLocation.name)
                Fact(stringResource(methodNameRes(settings.method)))
            }
            Column(margin) { PrintButton(settings, current) }
            Table(current)
            Column(margin, verticalArrangement = Arrangement.spacedBy(4.dp)) {
                notes(settings, current.days).forEach { Note(it) }
            }
        }
    }
}

@Composable
private fun monthTitle(month: YearMonth) = stringResource(
    R.string.timetable_month,
    stringArrayResource(R.array.civil_months)[month.monthValue - 1],
    month.year.latin(),
)

@Composable
private fun MonthHeader(shown: TimetableState.Ready, onStep: (Int) -> Unit, onToday: (() -> Unit)?) {
    Column(Modifier.fillMaxWidth(), horizontalAlignment = Alignment.CenterHorizontally) {
        Row(Modifier.fillMaxWidth(), verticalAlignment = Alignment.CenterVertically) {
            IconButton(onClick = { onStep(-1) }) {
                Icon(Icons.AutoMirrored.Filled.KeyboardArrowLeft, stringResource(R.string.timetable_previous))
            }
            Column(Modifier.weight(1f), horizontalAlignment = Alignment.CenterHorizontally) {
                Text(
                    monthTitle(shown.month),
                    style = MaterialTheme.typography.headlineSmall,
                    color = Samt.colors.goldStrong,
                    textAlign = TextAlign.Center,
                    modifier = Modifier.semantics { heading() },
                )
                Fact(hijriSpan(shown.days, stringArrayResource(R.array.hijri_months)))
            }
            IconButton(onClick = { onStep(1) }) {
                Icon(Icons.AutoMirrored.Filled.KeyboardArrowRight, stringResource(R.string.timetable_next))
            }
        }
        if (onToday != null) {
            TextButton(onClick = onToday) { Text(stringResource(R.string.timetable_this_month)) }
        }
    }
}

@Composable
private fun Fact(text: String) {
    Text(
        text,
        style = MaterialTheme.typography.bodyMedium,
        color = MaterialTheme.colorScheme.onSurfaceVariant,
        textAlign = TextAlign.Center,
        modifier = Modifier.fillMaxWidth(),
    )
}

@Composable
private fun Note(text: String) {
    Text(text, style = MaterialTheme.typography.bodySmall, color = MaterialTheme.colorScheme.onSurfaceVariant)
}

/** What the reader of the table must know, on screen and on paper. */
@Composable
private fun notes(settings: Settings, days: List<TimetableDay>): List<String> = listOfNotNull(
    stringResource(R.string.timetable_note_friday).takeIf { days.any { it.fixedFriday } },
    stringResource(R.string.timetable_note_adjusted).takeIf { settings.adjustments.values.any { it != 0 } },
    stringResource(R.string.settings_not_official),
)

@Composable
private fun PrintButton(settings: Settings, shown: TimetableState.Ready) {
    val context = LocalContext.current
    val scope = rememberCoroutineScope()
    val printer = remember { TimetablePrinter() }
    var failed by remember { mutableStateOf(false) }
    val sheet = sheet(settings, shown)
    val jobName = "SAMT ${shown.month}"

    Button(
        onClick = {
            scope.launch {
                val html = withContext(Dispatchers.Default) { timetableHtml(sheet, fontOrNull(context)) }
                failed = !printer.print(context, html, jobName)
            }
        },
        modifier = Modifier.fillMaxWidth().heightIn(min = 52.dp),
    ) { Text(stringResource(R.string.timetable_print)) }
    if (failed) InlineError(stringResource(R.string.timetable_print_failed))
}

/** Without it the page is drawn in the phone's own font. */
private fun fontOrNull(context: Context) = runCatching { context.sheetFont() }.getOrNull()

/** The printed page of the month on screen. */
@Composable
private fun sheet(settings: Settings, shown: TimetableState.Ready): Sheet {
    val weekdays = stringArrayResource(R.array.weekdays)
    val hijriMonths = stringArrayResource(R.array.hijri_months)
    val asr = stringResource(
        if (settings.asrMadhab == "Hanafi") R.string.settings_asr_hanafi else R.string.settings_asr_standard,
    )
    return Sheet(
        language = AppLanguage.fromSetting(settings.language).code,
        title = stringResource(R.string.timetable_sheet_title, monthTitle(shown.month)),
        facts = listOf(
            settings.activeLocation.name,
            stringResource(R.string.timetable_method, stringResource(methodNameRes(settings.method))),
            stringResource(R.string.timetable_asr, asr),
            hijriSpan(shown.days, hijriMonths),
        ),
        headers = listOf(
            stringResource(R.string.timetable_weekday),
            stringResource(R.string.timetable_civil_day),
            stringResource(R.string.timetable_hijri_day),
        ) + TIMETABLE_EVENTS.map { stringResource(prayerNameRes(it)) },
        rows = shown.days.map { day ->
            SheetRow(
                cells = listOf(
                    weekdays[day.date.weekday - 1],
                    day.date.day.latin(),
                    "${day.hijri.day.latin()} ${hijriMonths[day.hijri.month - 1]}",
                ) + day.times.withIndex().map { (index, time) ->
                    if (day.fixedFriday && TIMETABLE_EVENTS[index] == "Dhuhr") "$time *" else time
                },
                friday = day.isFriday,
            )
        },
        notes = notes(settings, shown.days) + stringResource(R.string.timetable_made_by),
    )
}

/** The narrowest the table can be at the normal font size; wider text scrolls sideways. */
private const val TABLE_WIDTH_DP = 352
private const val DAY_WEIGHT = 1.15f
private const val HIJRI_WEIGHT = 0.75f

@Composable
private fun Table(shown: TimetableState.Ready) {
    val short = stringArrayResource(R.array.calendar_weekdays_short)
    val long = stringArrayResource(R.array.weekdays)
    val names = TIMETABLE_EVENTS.map { stringResource(prayerNameRes(it)) }
    val hijriHeader = stringResource(R.string.timetable_hijri_short)
    val sunriseHeader = stringResource(R.string.timetable_sunrise_short)
    val dayHeader = stringResource(R.string.timetable_civil_day)
    val scale = LocalDensity.current.fontScale

    BoxWithConstraints(Modifier.widthIn(max = 600.dp).fillMaxWidth().padding(horizontal = 4.dp)) {
        val width = maxOf(maxWidth, (TABLE_WIDTH_DP * scale).dp)
        Column(Modifier.horizontalScroll(rememberScrollState()).width(width)) {
            val headers = names.mapIndexed { index, name ->
                if (TIMETABLE_EVENTS[index] == "Sunrise") sunriseHeader else name
            }
            TableRow(listOf(dayHeader, hijriHeader) + headers, header = true)
            shown.days.forEach { day ->
                // Sunday first in the short names, Monday first in the long ones.
                val weekday = day.date.weekday
                val description = buildString {
                    append(long[weekday - 1]).append(' ').append(day.date.day.latin())
                    day.times.forEachIndexed { index, time -> append(", ${names[index]} $time") }
                }
                // The first of a Hijri month names it, as day/month.
                val hijri = if (day.hijri.day == 1) {
                    ltr("1/${day.hijri.month.latin()}")
                } else {
                    day.hijri.day.latin()
                }
                TableRow(
                    listOf("${short[weekday % 7]} ${day.date.day.latin()}", hijri) +
                        day.times.mapIndexed { index, time ->
                            if (day.fixedFriday && TIMETABLE_EVENTS[index] == "Dhuhr") "$time*" else time
                        },
                    today = day.date == shown.today,
                    friday = day.isFriday,
                    modifier = Modifier.semantics(mergeDescendants = true) { contentDescription = description },
                )
            }
        }
    }
}

@Composable
private fun TableRow(
    cells: List<String>,
    modifier: Modifier = Modifier,
    header: Boolean = false,
    today: Boolean = false,
    friday: Boolean = false,
) {
    val background = when {
        today -> MaterialTheme.colorScheme.primaryContainer
        friday || header -> MaterialTheme.colorScheme.surfaceVariant
        else -> MaterialTheme.colorScheme.background
    }
    Row(
        modifier.fillMaxWidth().background(background).heightIn(min = 32.dp),
        verticalAlignment = Alignment.CenterVertically,
    ) {
        cells.forEachIndexed { index, cell ->
            val weight = when (index) {
                0 -> DAY_WEIGHT
                1 -> HIJRI_WEIGHT
                else -> 1f
            }
            Text(
                cell,
                style = if (header) MaterialTheme.typography.labelSmall else MaterialTheme.typography.bodySmall,
                fontWeight = if (header || today) FontWeight.Bold else null,
                textAlign = TextAlign.Center,
                maxLines = 1,
                modifier = Modifier.weight(weight).then(if (header) Modifier else Modifier.clearAndSetSemantics {}),
            )
        }
    }
}
