package com.motranisoft.samt.feature.calendar

import androidx.compose.foundation.BorderStroke
import androidx.compose.foundation.background
import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.navigationBarsPadding
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.widthIn
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.foundation.verticalScroll
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.automirrored.filled.KeyboardArrowLeft
import androidx.compose.material.icons.automirrored.filled.KeyboardArrowRight
import androidx.compose.material3.ExperimentalMaterial3Api
import androidx.compose.material3.Icon
import androidx.compose.material3.IconButton
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.ModalBottomSheet
import androidx.compose.material3.Surface
import androidx.compose.material3.Text
import androidx.compose.material3.TextButton
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableIntStateOf
import androidx.compose.runtime.produceState
import androidx.compose.runtime.remember
import androidx.compose.runtime.saveable.rememberSaveable
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.RectangleShape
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
import com.motranisoft.samt.core.HijriDate
import com.motranisoft.samt.core.Settings
import com.motranisoft.samt.core.SettingsState
import com.motranisoft.samt.i18n.civilText
import com.motranisoft.samt.i18n.hijriText
import com.motranisoft.samt.i18n.latin
import com.motranisoft.samt.i18n.ltr
import com.motranisoft.samt.i18n.signed
import com.motranisoft.samt.theme.Amiri
import com.motranisoft.samt.theme.Samt
import com.motranisoft.samt.ui.ErrorView
import com.motranisoft.samt.ui.InlineError
import com.motranisoft.samt.ui.LoadingView
import com.motranisoft.samt.ui.PageHeader
import com.motranisoft.samt.ui.SectionCard
import com.motranisoft.samt.ui.Stepper
import com.motranisoft.samt.ui.rememberSaver
import kotlinx.coroutines.CancellationException

private sealed interface MonthState {
    data object Loading : MonthState
    data class Ready(val month: HijriMonth) : MonthState
    data object Failed : MonthState
}

@Composable
fun CalendarScreen(onBack: () -> Unit) {
    val state by LocalAppGraph.current.settings.state.collectAsStateWithLifecycle()
    val settings = (state as? SettingsState.Ready)?.settings ?: return LoadingView()
    Calendar(settings, onBack)
}

@Composable
private fun Calendar(settings: Settings, onBack: () -> Unit) {
    val core = LocalAppGraph.current.core
    // 0 means the month of today.
    var year by rememberSaveable { mutableIntStateOf(0) }
    var month by rememberSaveable { mutableIntStateOf(0) }
    var selected by rememberSaveable { mutableIntStateOf(0) }
    var attempt by remember { mutableIntStateOf(0) }

    // Today may have changed while away.
    val lifecycle = LocalLifecycleOwner.current.lifecycle
    LaunchedEffect(lifecycle) {
        lifecycle.repeatOnLifecycle(Lifecycle.State.RESUMED) { attempt++ }
    }

    val state by produceState<MonthState>(
        MonthState.Loading,
        year, month, attempt, settings.hijriDayOffset, settings.activeLocationId,
    ) {
        value = try {
            val shown = if (year == 0) null else MonthRef(year, month)
            MonthState.Ready(core.hijriMonth(shown, System.currentTimeMillis()))
        } catch (e: CancellationException) {
            throw e
        } catch (e: Exception) {
            MonthState.Failed
        }
    }

    fun show(ref: MonthRef?) {
        year = ref?.year ?: 0
        month = ref?.month ?: 0
        selected = 0
    }

    when (val current = state) {
        MonthState.Loading -> LoadingView()
        MonthState.Failed -> ErrorView({ attempt++ })
        is MonthState.Ready -> {
            val shown = current.month
            Box(
                Modifier.fillMaxSize().verticalScroll(rememberScrollState()),
                contentAlignment = Alignment.TopCenter,
            ) {
                Column(
                    Modifier.widthIn(max = 600.dp).fillMaxWidth().padding(vertical = 12.dp),
                    verticalArrangement = Arrangement.spacedBy(12.dp),
                ) {
                    val margin = Modifier.padding(horizontal = 12.dp)
                    Column(margin) {
                        PageHeader(stringResource(R.string.calendar_title), onBack)
                        MonthHeader(shown, onShow = ::show)
                    }
                    // Narrower margins than the rest: seven columns need the room.
                    Box(Modifier.padding(horizontal = 4.dp)) { MonthGrid(shown) { selected = it.day } }
                    Column(margin, verticalArrangement = Arrangement.spacedBy(12.dp)) {
                        SpecialDaysOfMonth(shown) { selected = it.day }
                        OffsetCard(settings.hijriDayOffset)
                        Notice()
                    }
                }
            }
            shown.days.firstOrNull { it.day == selected }?.let { day ->
                DaySheet(shown.ref, day) { selected = 0 }
            }
        }
    }
}

/** The month, the civil months it spans, and the way to its neighbours. */
@Composable
private fun MonthHeader(month: HijriMonth, onShow: (MonthRef?) -> Unit) {
    val hijriMonths = stringArrayResource(R.array.hijri_months)
    val civilMonths = stringArrayResource(R.array.civil_months)
    val first = month.days.first().date
    val last = month.days.last().date
    val span = listOf(first, last)
        .map { "${civilMonths[it.month - 1]} ${it.year.latin()}" }
        .distinct()
        .joinToString(" – ")

    Column(horizontalAlignment = Alignment.CenterHorizontally, modifier = Modifier.fillMaxWidth()) {
        Row(Modifier.fillMaxWidth(), verticalAlignment = Alignment.CenterVertically) {
            IconButton(onClick = { onShow(month.previous) }) {
                Icon(Icons.AutoMirrored.Filled.KeyboardArrowLeft, stringResource(R.string.calendar_previous_month))
            }
            Column(Modifier.weight(1f), horizontalAlignment = Alignment.CenterHorizontally) {
                Text(
                    stringResource(
                        R.string.calendar_month_of_year,
                        hijriMonths[month.ref.month - 1],
                        month.ref.year.latin(),
                    ),
                    style = MaterialTheme.typography.headlineSmall.copy(fontFamily = Amiri),
                    color = Samt.colors.goldStrong,
                    textAlign = TextAlign.Center,
                    modifier = Modifier.semantics { heading() },
                )
                Text(
                    span,
                    style = MaterialTheme.typography.bodySmall,
                    color = MaterialTheme.colorScheme.onSurfaceVariant,
                    textAlign = TextAlign.Center,
                )
            }
            IconButton(onClick = { onShow(month.next) }) {
                Icon(Icons.AutoMirrored.Filled.KeyboardArrowRight, stringResource(R.string.calendar_next_month))
            }
        }
        if (month.days.none { it.today }) {
            TextButton(onClick = { onShow(null) }) { Text(stringResource(R.string.calendar_back_to_today)) }
        }
    }
}

@Composable
private fun MonthGrid(month: HijriMonth, onDay: (MonthDay) -> Unit) {
    val short = stringArrayResource(R.array.calendar_weekdays_short)
    // Monday first in `weekdays`, Sunday first here.
    val long = stringArrayResource(R.array.weekdays)
    Column(verticalArrangement = Arrangement.spacedBy(2.dp)) {
        Row(horizontalArrangement = Arrangement.spacedBy(2.dp)) {
            short.forEachIndexed { index, name ->
                val full = long[(index + 6) % 7]
                Text(
                    name,
                    style = MaterialTheme.typography.labelMedium,
                    color = MaterialTheme.colorScheme.onSurfaceVariant,
                    textAlign = TextAlign.Center,
                    maxLines = 1,
                    modifier = Modifier.weight(1f).semantics { contentDescription = full },
                )
            }
        }
        monthWeeks(month.days).forEach { week ->
            Row(horizontalArrangement = Arrangement.spacedBy(2.dp)) {
                week.forEach { day ->
                    if (day == null) {
                        Spacer(Modifier.weight(1f))
                    } else {
                        DayCell(month.ref, day, Modifier.weight(1f)) { onDay(day) }
                    }
                }
            }
        }
        Row(
            Modifier.fillMaxWidth().padding(top = 4.dp, start = 8.dp),
            horizontalArrangement = Arrangement.spacedBy(16.dp),
        ) {
            Legend(national = false, stringResource(R.string.calendar_source_islamic))
            Legend(national = true, stringResource(R.string.calendar_source_national))
        }
    }
}

/** A circle for Islamic observances, a square for national holidays. */
@Composable
private fun Marker(national: Boolean) {
    Box(
        Modifier
            .size(7.dp)
            .background(
                if (national) MaterialTheme.colorScheme.secondary else Samt.colors.goldStrong,
                if (national) RectangleShape else CircleShape,
            ),
    )
}

@Composable
private fun Legend(national: Boolean, label: String) {
    Row(verticalAlignment = Alignment.CenterVertically, horizontalArrangement = Arrangement.spacedBy(6.dp)) {
        Marker(national)
        Text(label, style = MaterialTheme.typography.labelMedium)
    }
}

/** The Hijri day, large, over the civil day; marked when special. */
@Composable
private fun DayCell(ref: MonthRef, day: MonthDay, modifier: Modifier, onClick: () -> Unit) {
    val shape = RoundedCornerShape(10.dp)
    val description = buildList {
        add(hijriText(HijriDate(ref.year, ref.month, day.day)))
        add(civilText(day.date))
        if (day.today) add(stringResource(R.string.calendar_today))
        day.special.forEach { special -> specialDayName(special.id)?.let { add(stringResource(it)) } }
    }.joinToString("، ")

    Surface(
        modifier = modifier,
        shape = shape,
        color = if (day.special.isEmpty()) {
            MaterialTheme.colorScheme.surfaceContainer
        } else {
            MaterialTheme.colorScheme.primaryContainer
        },
        border = if (day.today) BorderStroke(2.dp, Samt.colors.goldStrong) else null,
    ) {
        Box(
            Modifier
                .clip(shape)
                .clickable(onClick = onClick)
                .semantics { contentDescription = description }
                .heightIn(min = 56.dp)
                .padding(vertical = 4.dp),
            contentAlignment = Alignment.Center,
        ) {
            Column(Modifier.clearAndSetSemantics {}, horizontalAlignment = Alignment.CenterHorizontally) {
                Text(
                    day.day.latin(),
                    style = MaterialTheme.typography.titleMedium,
                    fontWeight = if (day.today) FontWeight.Bold else FontWeight.Normal,
                    maxLines = 1,
                )
                // The first of a civil month names it, as day/month.
                val civil = if (day.date.day == 1) {
                    ltr("${day.date.day.latin()}/${day.date.month.latin()}")
                } else {
                    day.date.day.latin()
                }
                Text(
                    civil,
                    style = MaterialTheme.typography.labelSmall,
                    color = MaterialTheme.colorScheme.onSurfaceVariant,
                    maxLines = 1,
                )
                Row(Modifier.heightIn(min = 8.dp), horizontalArrangement = Arrangement.spacedBy(3.dp)) {
                    if (day.special.any { !it.national }) Marker(national = false)
                    if (day.special.any { it.national }) Marker(national = true)
                }
            }
        }
    }
}

@Composable
private fun SpecialDaysOfMonth(month: HijriMonth, onDay: (MonthDay) -> Unit) {
    val special = month.days.filter { it.special.isNotEmpty() }
    SectionCard(stringResource(R.string.calendar_special_days)) {
        if (special.isEmpty()) {
            Text(
                stringResource(R.string.calendar_no_special_month),
                style = MaterialTheme.typography.bodyMedium,
                color = MaterialTheme.colorScheme.onSurfaceVariant,
                modifier = Modifier.padding(horizontal = 16.dp),
            )
        }
        special.forEach { day ->
            Column(
                Modifier.fillMaxWidth().clickable { onDay(day) }.padding(horizontal = 16.dp, vertical = 8.dp),
            ) {
                day.special.forEach { SpecialDayLine(it) }
                Text(
                    stringResource(
                        R.string.calendar_both_dates,
                        hijriText(HijriDate(month.ref.year, month.ref.month, day.day)),
                        civilText(day.date),
                    ),
                    style = MaterialTheme.typography.bodySmall,
                    color = MaterialTheme.colorScheme.onSurfaceVariant,
                )
            }
        }
    }
}

/** Its marker, its name and where it comes from, in words. */
@Composable
private fun SpecialDayLine(special: SpecialDay) {
    val name = specialDayName(special.id) ?: return
    Row(verticalAlignment = Alignment.CenterVertically, horizontalArrangement = Arrangement.spacedBy(8.dp)) {
        Marker(special.national)
        Column {
            Text(stringResource(name), style = MaterialTheme.typography.titleMedium)
            val source = stringResource(
                if (special.national) R.string.calendar_source_national else R.string.calendar_source_islamic,
            )
            Text(
                if (special.commonlyObserved) {
                    stringResource(R.string.calendar_source_common, source)
                } else {
                    source
                },
                style = MaterialTheme.typography.labelMedium,
                color = Samt.colors.gold,
            )
        }
    }
}

@Composable
private fun OffsetCard(offset: Int) {
    val repository = LocalAppGraph.current.settings
    val saver = rememberSaver()
    SectionCard {
        Stepper(
            label = stringResource(R.string.calendar_offset),
            value = ltr(offset.signed()),
            canDecrease = offset > -3,
            canIncrease = offset < 3,
        ) { step -> saver.run { repository.update { put("hijriDayOffset", offset + step) } } }
        Text(
            stringResource(R.string.calendar_offset_hint),
            style = MaterialTheme.typography.bodySmall,
            color = MaterialTheme.colorScheme.onSurfaceVariant,
            modifier = Modifier.padding(horizontal = 16.dp),
        )
        if (saver.failed || saver.invalidField != null) {
            Box(Modifier.padding(horizontal = 16.dp)) { InlineError(stringResource(R.string.error_save)) }
        }
    }
}

@Composable
private fun Notice(modifier: Modifier = Modifier) {
    Text(
        stringResource(R.string.calendar_notice),
        style = MaterialTheme.typography.bodySmall,
        color = MaterialTheme.colorScheme.onSurfaceVariant,
        modifier = modifier,
    )
}

@OptIn(ExperimentalMaterial3Api::class)
@Composable
private fun DaySheet(ref: MonthRef, day: MonthDay, onDismiss: () -> Unit) {
    ModalBottomSheet(onDismissRequest = onDismiss, contentColor = MaterialTheme.colorScheme.onSurface) {
        Column(
            Modifier
                .fillMaxWidth()
                .verticalScroll(rememberScrollState())
                .navigationBarsPadding()
                .padding(start = 24.dp, end = 24.dp, bottom = 24.dp),
            verticalArrangement = Arrangement.spacedBy(12.dp),
        ) {
            Text(
                hijriText(HijriDate(ref.year, ref.month, day.day)),
                style = MaterialTheme.typography.headlineSmall.copy(fontFamily = Amiri),
                color = Samt.colors.goldStrong,
                modifier = Modifier.semantics { heading() },
            )
            Text(civilText(day.date), style = MaterialTheme.typography.bodyLarge)
            if (day.special.isEmpty()) {
                Text(
                    stringResource(R.string.calendar_no_special_day),
                    style = MaterialTheme.typography.bodyMedium,
                    color = MaterialTheme.colorScheme.onSurfaceVariant,
                )
            }
            day.special.forEach { SpecialDayLine(it) }
            Notice()
        }
    }
}
