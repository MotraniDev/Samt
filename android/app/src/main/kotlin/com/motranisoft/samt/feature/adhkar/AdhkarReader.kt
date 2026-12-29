package com.motranisoft.samt.feature.adhkar

import android.os.Build
import android.view.HapticFeedbackConstants
import android.view.View
import androidx.compose.foundation.BorderStroke
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.BoxWithConstraints
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxHeight
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.layout.widthIn
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.foundation.verticalScroll
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.automirrored.filled.ArrowBack
import androidx.compose.material.icons.automirrored.filled.KeyboardArrowLeft
import androidx.compose.material.icons.automirrored.filled.KeyboardArrowRight
import androidx.compose.material.icons.filled.Check
import androidx.compose.material.icons.filled.MoreVert
import androidx.compose.material3.AlertDialog
import androidx.compose.material3.Button
import androidx.compose.material3.DropdownMenu
import androidx.compose.material3.DropdownMenuItem
import androidx.compose.material3.HorizontalDivider
import androidx.compose.material3.Icon
import androidx.compose.material3.IconButton
import androidx.compose.material3.LinearProgressIndicator
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Surface
import androidx.compose.material3.Text
import androidx.compose.material3.TextButton
import androidx.compose.runtime.Composable
import androidx.compose.runtime.DisposableEffect
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.key
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.saveable.rememberSaveable
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.platform.LocalDensity
import androidx.compose.ui.platform.LocalView
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.semantics.LiveRegionMode
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.heading
import androidx.compose.ui.semantics.liveRegion
import androidx.compose.ui.semantics.role
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.semantics.toggleableState
import androidx.compose.ui.state.ToggleableState
import androidx.compose.ui.text.TextStyle
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.style.TextAlign
import androidx.compose.ui.text.style.TextDirection
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import androidx.lifecycle.Lifecycle
import androidx.lifecycle.compose.LocalLifecycleOwner
import androidx.lifecycle.compose.collectAsStateWithLifecycle
import androidx.lifecycle.repeatOnLifecycle
import com.motranisoft.samt.R
import com.motranisoft.samt.i18n.latin
import com.motranisoft.samt.i18n.ltr
import com.motranisoft.samt.theme.Amiri
import com.motranisoft.samt.theme.Naskh
import com.motranisoft.samt.theme.Samt
import com.motranisoft.samt.ui.ErrorView
import com.motranisoft.samt.ui.InlineError
import com.motranisoft.samt.ui.LoadingView

/** The sizes of the text, in sp, by the step that is stored. */
private val TEXT_SIZES = listOf(20, 23, 26, 30, 35, 42)

@Composable
fun AdhkarReader(model: AdhkarViewModel, slug: String, onBack: () -> Unit) {
    val lifecycle = LocalLifecycleOwner.current.lifecycle
    LaunchedEffect(lifecycle, slug) {
        lifecycle.repeatOnLifecycle(Lifecycle.State.RESUMED) { model.open(slug) }
    }
    val state by model.reader.collectAsStateWithLifecycle()
    val saveFailed by model.saveFailed.collectAsStateWithLifecycle()

    // The screen stays on while reading.
    val view = LocalView.current
    DisposableEffect(view) {
        view.keepScreenOn = true
        onDispose { view.keepScreenOn = false }
    }

    when (val current = state) {
        ReaderState.Loading -> LoadingView()
        ReaderState.Failed -> ErrorView({ model.open(slug) })
        is ReaderState.Ready ->
            // Until the new collection is read, the one before it may still be here.
            if (current.reader.slug == slug) {
                ReaderContent(model, current.reader, saveFailed, onBack)
            } else {
                LoadingView()
            }
    }
}

@Composable
private fun ReaderContent(model: AdhkarViewModel, reader: Reader, saveFailed: Boolean, onBack: () -> Unit) {
    Column(
        Modifier.fillMaxSize().padding(horizontal = 16.dp, vertical = 8.dp),
        horizontalAlignment = Alignment.CenterHorizontally,
        verticalArrangement = Arrangement.spacedBy(8.dp),
    ) {
        ReaderHeader(model, reader, onBack)
        if (saveFailed) InlineError(stringResource(R.string.error_save))
        ReaderProgress(reader)
        BoxWithConstraints(Modifier.weight(1f).widthIn(max = 720.dp).fillMaxWidth()) {
            // Turned sideways, the counter moves beside the text.
            if (maxWidth > maxHeight) {
                Row(horizontalArrangement = Arrangement.spacedBy(12.dp)) {
                    DhikrCard(model, reader, Modifier.weight(1f).fillMaxHeight())
                    Column(
                        Modifier.width(260.dp).fillMaxHeight().verticalScroll(rememberScrollState()),
                        verticalArrangement = Arrangement.spacedBy(8.dp),
                    ) {
                        Counter(model, reader, onBack)
                        ItemButtons(model, reader)
                    }
                }
            } else {
                val compact = maxHeight < SHORT_READER
                Column(verticalArrangement = Arrangement.spacedBy(8.dp)) {
                    DhikrCard(model, reader, Modifier.weight(1f).fillMaxWidth())
                    Counter(model, reader, onBack, compact)
                    ItemButtons(model, reader)
                }
            }
        }
    }
}

@Composable
private fun ReaderHeader(model: AdhkarViewModel, reader: Reader, onBack: () -> Unit) {
    var menu by remember { mutableStateOf(false) }
    var confirmReset by rememberSaveable { mutableStateOf(false) }
    val title = stringResource(adhkarTitle(reader.slug) ?: R.string.tab_adhkar)

    Row(Modifier.fillMaxWidth(), verticalAlignment = Alignment.CenterVertically) {
        IconButton(onClick = onBack) {
            Icon(Icons.AutoMirrored.Filled.ArrowBack, stringResource(R.string.action_back))
        }
        Text(
            title,
            style = MaterialTheme.typography.titleMedium,
            maxLines = 2,
            overflow = TextOverflow.Ellipsis,
            modifier = Modifier.weight(1f).semantics { heading() },
        )
        TextSizeButton(
            R.string.adhkar_text_smaller_mark,
            R.string.adhkar_text_smaller,
            enabled = reader.textStep > 0,
        ) { model.setTextStep(reader.textStep - 1) }
        TextSizeButton(
            R.string.adhkar_text_larger_mark,
            R.string.adhkar_text_larger,
            enabled = reader.textStep < TEXT_SIZES.lastIndex,
        ) { model.setTextStep(reader.textStep + 1) }
        Box {
            IconButton(onClick = { menu = true }) {
                Icon(Icons.Filled.MoreVert, stringResource(R.string.adhkar_more_options))
            }
            DropdownMenu(expanded = menu, onDismissRequest = { menu = false }) {
                DropdownMenuItem(
                    text = { Text(stringResource(R.string.adhkar_auto_advance)) },
                    trailingIcon = {
                        if (reader.autoAdvance) Icon(Icons.Filled.Check, null)
                    },
                    onClick = {
                        model.setAutoAdvance(!reader.autoAdvance)
                        menu = false
                    },
                    modifier = Modifier.semantics {
                        toggleableState = ToggleableState(reader.autoAdvance)
                    },
                )
                DropdownMenuItem(
                    text = { Text(stringResource(R.string.adhkar_reset)) },
                    onClick = {
                        menu = false
                        confirmReset = true
                    },
                )
            }
        }
    }

    if (confirmReset) {
        AlertDialog(
            onDismissRequest = { confirmReset = false },
            title = { Text(stringResource(R.string.adhkar_reset_title)) },
            text = { Text(stringResource(R.string.adhkar_reset_body, title)) },
            confirmButton = {
                TextButton(onClick = {
                    confirmReset = false
                    model.reset()
                }) { Text(stringResource(R.string.adhkar_reset_confirm)) }
            },
            dismissButton = {
                TextButton(onClick = { confirmReset = false }) { Text(stringResource(R.string.action_cancel)) }
            },
        )
    }
}

@Composable
private fun TextSizeButton(mark: Int, label: Int, enabled: Boolean, onClick: () -> Unit) {
    val description = stringResource(label)
    IconButton(
        onClick = onClick,
        enabled = enabled,
        modifier = Modifier.semantics { contentDescription = description },
    ) {
        // It stands for an icon, so it keeps its size in the button at any font scale.
        val size = with(LocalDensity.current) { 18.dp.toSp() }
        Text(stringResource(mark), style = MaterialTheme.typography.titleMedium.copy(fontSize = size))
    }
}

@Composable
private fun ReaderProgress(reader: Reader) {
    val total = reader.items.size.latin()
    Column(Modifier.widthIn(max = 720.dp).fillMaxWidth()) {
        LinearProgressIndicator(
            progress = { reader.doneItems.toFloat() / reader.items.size },
            modifier = Modifier.fillMaxWidth(),
            color = Samt.colors.gold,
            drawStopIndicator = {},
            gapSize = 0.dp,
        )
        Row(Modifier.fillMaxWidth().padding(top = 4.dp), horizontalArrangement = Arrangement.SpaceBetween) {
            val color = MaterialTheme.colorScheme.onSurfaceVariant
            Text(
                stringResource(R.string.adhkar_item_of, (reader.index + 1).latin(), total),
                style = MaterialTheme.typography.labelMedium,
                color = color,
            )
            Text(
                stringResource(R.string.adhkar_read_of, reader.doneItems.latin(), total),
                style = MaterialTheme.typography.labelMedium,
                color = color,
            )
        }
    }
}

/** The text of the item. A tap anywhere on it counts, like the counter. */
@Composable
private fun DhikrCard(model: AdhkarViewModel, reader: Reader, modifier: Modifier) {
    val item = reader.current
    val view = LocalView.current
    val size = TEXT_SIZES[reader.textStep.coerceIn(TEXT_SIZES.indices)]
    // The Arabic reads right to left whatever the language of the interface.
    fun arabic(style: TextStyle) =
        style.copy(textDirection = TextDirection.Rtl, textAlign = TextAlign.Center)

    Surface(
        onClick = { view.count(model, item) },
        modifier = modifier,
        shape = RoundedCornerShape(20.dp),
        color = MaterialTheme.colorScheme.surfaceContainer,
        border = BorderStroke(1.dp, if (item.done) Samt.colors.gold else MaterialTheme.colorScheme.outlineVariant),
    ) {
        BoxWithConstraints {
            // A new item starts at its top.
            val scroll = key(reader.slug, item.id) { rememberScrollState() }
            Column(
                Modifier
                    .fillMaxWidth()
                    .verticalScroll(scroll)
                    .heightIn(min = maxHeight)
                    .padding(horizontal = 16.dp, vertical = 16.dp),
                horizontalAlignment = Alignment.CenterHorizontally,
                verticalArrangement = Arrangement.spacedBy(12.dp, Alignment.CenterVertically),
            ) {
                val chrome = arabic(TextStyle(fontFamily = Amiri, fontSize = (size - 3).sp, lineHeight = (size * 1.7f).sp))
                item.istiadhah?.let {
                    Text(it, style = chrome, color = Samt.colors.goldStrong, modifier = Modifier.fillMaxWidth())
                }
                item.basmala?.let {
                    Text(
                        it,
                        style = chrome.copy(fontWeight = FontWeight.Bold),
                        color = Samt.colors.goldStrong,
                        modifier = Modifier.fillMaxWidth(),
                    )
                }
                Text(
                    item.body,
                    style = arabic(
                        TextStyle(
                            fontFamily = if (item.quranic) Amiri else Naskh,
                            fontSize = size.sp,
                            lineHeight = (size * 1.9f).sp,
                        ),
                    ),
                    modifier = Modifier.fillMaxWidth(),
                )
                if (item.benefit != null || item.reference != null) {
                    HorizontalDivider(color = MaterialTheme.colorScheme.outlineVariant)
                }
                item.benefit?.let {
                    Text(
                        it,
                        style = arabic(MaterialTheme.typography.bodyMedium),
                        color = MaterialTheme.colorScheme.onSurfaceVariant,
                        modifier = Modifier.fillMaxWidth(),
                    )
                }
                item.reference?.let {
                    Text(
                        it,
                        style = arabic(MaterialTheme.typography.labelMedium),
                        color = Samt.colors.gold,
                        modifier = Modifier.fillMaxWidth(),
                    )
                }
            }
        }
    }
}

/** A short tick for a repetition, a firmer one when the item is finished. */
private fun View.count(model: AdhkarViewModel, item: Dhikr) {
    if (item.done) return
    val finishes = item.count + 1 >= item.target
    performHapticFeedback(
        when {
            !finishes -> HapticFeedbackConstants.VIRTUAL_KEY
            Build.VERSION.SDK_INT >= Build.VERSION_CODES.R -> HapticFeedbackConstants.CONFIRM
            else -> HapticFeedbackConstants.LONG_PRESS
        },
    )
    model.count()
}

/** Below this height, upright, the counter gives room to the text. */
private val SHORT_READER = 440.dp

/** The big tap area, or the end of the collection once everything is read. */
@Composable
private fun Counter(model: AdhkarViewModel, reader: Reader, onBack: () -> Unit, compact: Boolean = false) {
    val view = LocalView.current
    val item = reader.current
    val shape = RoundedCornerShape(20.dp)
    if (reader.complete) {
        Surface(
            modifier = Modifier.fillMaxWidth(),
            shape = shape,
            color = MaterialTheme.colorScheme.primaryContainer,
            border = BorderStroke(1.dp, Samt.colors.gold),
        ) {
            Column(
                Modifier.padding(12.dp).semantics { liveRegion = LiveRegionMode.Polite },
                horizontalAlignment = Alignment.CenterHorizontally,
                verticalArrangement = Arrangement.spacedBy(8.dp),
            ) {
                Text(
                    stringResource(R.string.adhkar_collection_done),
                    style = MaterialTheme.typography.titleMedium,
                    textAlign = TextAlign.Center,
                )
                Button(onClick = onBack) { Text(stringResource(R.string.adhkar_back_to_library)) }
            }
        }
        return
    }
    Surface(
        onClick = { view.count(model, item) },
        modifier = Modifier.fillMaxWidth().heightIn(min = if (compact) 72.dp else 112.dp)
            .semantics { role = Role.Button },
        shape = shape,
        color = if (item.done) {
            MaterialTheme.colorScheme.primaryContainer
        } else {
            MaterialTheme.colorScheme.secondaryContainer
        },
        border = BorderStroke(2.dp, Samt.colors.gold),
    ) {
        Column(
            Modifier.padding(if (compact) 4.dp else 8.dp),
            horizontalAlignment = Alignment.CenterHorizontally,
            verticalArrangement = Arrangement.Center,
        ) {
            Text(
                ltr("${item.count.latin()} / ${item.target.latin()}"),
                style = with(MaterialTheme.typography) { if (compact) headlineSmall else displaySmall },
                modifier = Modifier.semantics { liveRegion = LiveRegionMode.Polite },
            )
            Text(
                stringResource(if (item.done) R.string.adhkar_item_done else R.string.adhkar_tap_to_count),
                style = MaterialTheme.typography.titleMedium,
            )
        }
    }
}

/** Previous, finish without tapping each repetition, next. Arrows follow the language. */
@Composable
private fun ItemButtons(model: AdhkarViewModel, reader: Reader) {
    Row(Modifier.fillMaxWidth(), verticalAlignment = Alignment.CenterVertically) {
        TextButton(
            onClick = { model.go(reader.index - 1) },
            enabled = reader.index > 0,
            modifier = Modifier.weight(1f).heightIn(min = 48.dp),
        ) {
            Icon(Icons.AutoMirrored.Filled.KeyboardArrowLeft, null, Modifier.size(20.dp))
            Text(stringResource(R.string.adhkar_previous))
        }
        TextButton(
            onClick = { model.count(finish = true) },
            enabled = !reader.current.done,
            modifier = Modifier.weight(1f).heightIn(min = 48.dp),
        ) {
            Text(stringResource(R.string.adhkar_finish_item))
        }
        TextButton(
            onClick = { model.go(reader.index + 1) },
            enabled = reader.index < reader.items.lastIndex,
            modifier = Modifier.weight(1f).heightIn(min = 48.dp),
        ) {
            Text(stringResource(R.string.action_next))
            Icon(Icons.AutoMirrored.Filled.KeyboardArrowRight, null, Modifier.size(20.dp))
        }
    }
}
