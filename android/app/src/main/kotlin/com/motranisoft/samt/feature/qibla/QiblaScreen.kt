package com.motranisoft.samt.feature.qibla

import android.hardware.GeomagneticField
import androidx.compose.foundation.BorderStroke
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Surface
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableIntStateOf
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.platform.LocalView
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.semantics.LiveRegionMode
import androidx.compose.ui.semantics.liveRegion
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.text.style.TextAlign
import androidx.compose.ui.unit.dp
import androidx.lifecycle.Lifecycle
import androidx.lifecycle.compose.LocalLifecycleOwner
import androidx.lifecycle.compose.collectAsStateWithLifecycle
import androidx.lifecycle.repeatOnLifecycle
import com.motranisoft.samt.LocalAppGraph
import com.motranisoft.samt.R
import com.motranisoft.samt.core.SettingsState
import com.motranisoft.samt.i18n.latin
import com.motranisoft.samt.i18n.ltr
import com.motranisoft.samt.theme.Samt
import com.motranisoft.samt.ui.ErrorView
import com.motranisoft.samt.ui.LoadingView
import com.motranisoft.samt.ui.Page
import com.motranisoft.samt.ui.PageHeader
import com.motranisoft.samt.ui.SectionCard
import kotlinx.coroutines.CancellationException
import kotlin.math.abs
import kotlin.math.roundToInt

/** Closer than this to the bearing counts as facing the qibla. */
private const val FACING_DEGREES = 3f

/** Tilted more than this, the phone is not flat enough for a compass. */
private const val MAX_TILT = 35f

private const val SMOOTHING = 0.25f

private sealed interface QiblaState {
    data object Loading : QiblaState
    data class Ready(val qibla: Qibla) : QiblaState
    data object Failed : QiblaState
}

@Composable
fun QiblaScreen(onBack: () -> Unit) {
    val graph = LocalAppGraph.current
    val settings by graph.settings.state.collectAsStateWithLifecycle()
    var attempt by remember { mutableIntStateOf(0) }
    var state by remember { mutableStateOf<QiblaState>(QiblaState.Loading) }
    // A changed location is another bearing.
    LaunchedEffect(settings, attempt) {
        state = try {
            QiblaState.Ready(graph.core.qibla())
        } catch (e: CancellationException) {
            throw e
        } catch (e: Exception) {
            QiblaState.Failed
        }
    }
    val context = LocalContext.current
    val live = remember { hasCompass(context) }
    if (settings !is SettingsState.Ready) return LoadingView()

    when (val current = state) {
        QiblaState.Loading -> LoadingView()
        QiblaState.Failed -> ErrorView({ attempt++ })
        is QiblaState.Ready -> {
            val qibla = current.qibla
            Page {
                PageHeader(stringResource(R.string.qibla_title), onBack)
                BearingCard(qibla)
                when {
                    qibla.atKaaba -> Text(
                        stringResource(R.string.qibla_at_kaaba),
                        style = MaterialTheme.typography.titleLarge,
                        textAlign = TextAlign.Center,
                        modifier = Modifier.fillMaxWidth(),
                    )
                    live -> LiveCompass(qibla)
                    else -> PlainBearing(qibla)
                }
            }
        }
    }
}

@Composable
private fun degrees(value: Float): String = ltr("${value.toDouble().latin(1)}°")

@Composable
private fun octantName(octant: String): String = stringResource(
    when (octant) {
        "N" -> R.string.qibla_north
        "NE" -> R.string.qibla_north_east
        "E" -> R.string.qibla_east
        "SE" -> R.string.qibla_south_east
        "S" -> R.string.qibla_south
        "SW" -> R.string.qibla_south_west
        "W" -> R.string.qibla_west
        else -> R.string.qibla_north_west
    },
)

@Composable
private fun BearingCard(qibla: Qibla) {
    SectionCard {
        Column(
            Modifier.fillMaxWidth().padding(horizontal = 16.dp),
            horizontalAlignment = Alignment.CenterHorizontally,
        ) {
            Text(
                // The name runs in its own direction inside the sentence.
                stringResource(R.string.qibla_from, "\u2068${qibla.location}\u2069"),
                style = MaterialTheme.typography.titleMedium,
                textAlign = TextAlign.Center,
            )
            if (!qibla.atKaaba) {
                Text(
                    degrees(qibla.bearing),
                    style = MaterialTheme.typography.displaySmall,
                    color = Samt.colors.goldStrong,
                )
                Text(
                    stringResource(R.string.qibla_from_north, octantName(qibla.octant)),
                    style = MaterialTheme.typography.bodyMedium,
                    textAlign = TextAlign.Center,
                )
                Text(
                    stringResource(R.string.qibla_distance, qibla.distanceKm.roundToInt().latin()),
                    style = MaterialTheme.typography.bodySmall,
                    color = MaterialTheme.colorScheme.onSurfaceVariant,
                )
            }
        }
    }
}

/** Follows the phone, while the screen is in front and only then. */
@Composable
private fun LiveCompass(qibla: Qibla) {
    val context = LocalContext.current
    val view = LocalView.current
    val lifecycle = LocalLifecycleOwner.current.lifecycle
    var reading by remember { mutableStateOf<CompassReading?>(null) }
    LaunchedEffect(lifecycle) {
        lifecycle.repeatOnLifecycle(Lifecycle.State.RESUMED) {
            reading = null
            compassReadings(context) { (view.display?.rotation ?: 0) * 90 }.collect { next ->
                val previous = reading?.magneticHeading ?: next.magneticHeading
                reading = next.copy(magneticHeading = smoothed(previous, next.magneticHeading, SMOOTHING))
            }
        }
    }
    // The angle between magnetic and true north at this place.
    val declination = remember(qibla.latitude, qibla.longitude) {
        GeomagneticField(
            qibla.latitude.toFloat(),
            qibla.longitude.toFloat(),
            0f,
            System.currentTimeMillis(),
        ).declination
    }

    val current = reading
    if (current == null) {
        Hint(stringResource(R.string.qibla_waiting))
        return
    }
    val heading = trueHeading(current.magneticHeading, declination)
    val turn = turnTo(qibla.bearing, heading)
    val flat = current.tilt <= MAX_TILT
    val trusted = flat && !current.needsCalibration && !current.disturbed
    val facing = trusted && abs(turn) <= FACING_DEGREES
    val amount = degrees(abs(turn).roundToInt().toFloat())
    val status = when {
        facing -> stringResource(R.string.qibla_facing)
        abs(turn) <= FACING_DEGREES -> stringResource(R.string.qibla_about_facing)
        turn > 0 -> stringResource(R.string.qibla_turn_right, amount)
        else -> stringResource(R.string.qibla_turn_left, amount)
    }

    Surface(
        shape = RoundedCornerShape(16.dp),
        color = if (facing) MaterialTheme.colorScheme.primaryContainer else MaterialTheme.colorScheme.surfaceContainer,
        border = if (facing) BorderStroke(2.dp, Samt.colors.goldStrong) else null,
        modifier = Modifier.fillMaxWidth(),
    ) {
        Text(
            status,
            style = MaterialTheme.typography.titleLarge,
            textAlign = TextAlign.Center,
            // Read out when facing begins or ends, not at every degree.
            modifier = Modifier.padding(12.dp).then(
                if (facing) Modifier.semantics { liveRegion = LiveRegionMode.Polite } else Modifier,
            ),
        )
    }
    if (!flat) Warning(stringResource(R.string.qibla_hold_flat))
    if (current.disturbed) Warning(stringResource(R.string.qibla_disturbed))
    if (current.needsCalibration) Warning(stringResource(R.string.qibla_calibrate))
    Column(Modifier.fillMaxWidth(), horizontalAlignment = Alignment.CenterHorizontally) {
        QiblaDial(heading, qibla.bearing, status)
    }
    Hint(stringResource(R.string.qibla_how_to))
}

/** For a phone that has no compass: the angle, drawn with north up. */
@Composable
private fun PlainBearing(qibla: Qibla) {
    val turn = turnTo(qibla.bearing, 0f)
    val amount = degrees(abs(turn))
    Warning(stringResource(R.string.qibla_no_sensor))
    Text(
        stringResource(
            if (turn >= 0) R.string.qibla_north_then_right else R.string.qibla_north_then_left,
            amount,
        ),
        style = MaterialTheme.typography.bodyLarge,
    )
    Column(
        Modifier.fillMaxWidth(),
        horizontalAlignment = Alignment.CenterHorizontally,
        verticalArrangement = Arrangement.spacedBy(8.dp),
    ) {
        QiblaDial(0f, qibla.bearing, stringResource(R.string.qibla_dial_north_up, degrees(qibla.bearing)))
        Hint(stringResource(R.string.qibla_north_up_hint))
    }
}

@Composable
private fun Warning(text: String) {
    Surface(
        shape = RoundedCornerShape(12.dp),
        border = BorderStroke(1.dp, Samt.colors.urgent),
        color = MaterialTheme.colorScheme.surfaceContainer,
        modifier = Modifier.fillMaxWidth(),
    ) {
        Text(
            text,
            style = MaterialTheme.typography.bodyMedium,
            color = Samt.colors.urgent,
            modifier = Modifier.padding(12.dp).semantics { liveRegion = LiveRegionMode.Polite },
        )
    }
}

@Composable
private fun Hint(text: String) {
    Text(
        text,
        style = MaterialTheme.typography.bodySmall,
        color = MaterialTheme.colorScheme.onSurfaceVariant,
        textAlign = TextAlign.Center,
        modifier = Modifier.fillMaxWidth(),
    )
}
