package com.motranisoft.samt.feature.qibla

import androidx.compose.foundation.Canvas
import androidx.compose.foundation.layout.aspectRatio
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.widthIn
import androidx.compose.material3.MaterialTheme
import androidx.compose.runtime.Composable
import androidx.compose.ui.Modifier
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.geometry.Size
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.Path
import androidx.compose.ui.graphics.StrokeCap
import androidx.compose.ui.graphics.drawscope.Stroke
import androidx.compose.ui.graphics.drawscope.rotate
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.text.drawText
import androidx.compose.ui.text.rememberTextMeasurer
import androidx.compose.ui.unit.dp
import com.motranisoft.samt.R
import com.motranisoft.samt.theme.Samt
import kotlin.math.cos
import kotlin.math.sin

/**
 * The compass rose turned so that [heading] is at the top, with an arrow to [bearing].
 * A canvas is not mirrored by the language: east stays clockwise of north.
 */
@Composable
fun QiblaDial(heading: Float, bearing: Float, description: String, modifier: Modifier = Modifier) {
    val letters = listOf(R.string.qibla_n, R.string.qibla_e, R.string.qibla_s, R.string.qibla_w)
        .map { stringResource(it) }
    val measurer = rememberTextMeasurer()
    val letterStyle = MaterialTheme.typography.titleLarge.copy(color = MaterialTheme.colorScheme.onSurface)
    val face = MaterialTheme.colorScheme.surfaceContainer
    val line = MaterialTheme.colorScheme.outline
    val top = MaterialTheme.colorScheme.onSurface
    val gold = Samt.colors.goldStrong
    val band = Samt.colors.gold

    Canvas(
        modifier.widthIn(max = 320.dp).fillMaxWidth().aspectRatio(1f)
            .semantics { contentDescription = description },
    ) {
        val outer = size.minDimension / 2
        val radius = outer * 0.84f
        fun at(angle: Float, distance: Float): Offset {
            val radians = Math.toRadians(angle.toDouble())
            return center + Offset((sin(radians) * distance).toFloat(), (-cos(radians) * distance).toFloat())
        }

        drawCircle(face, radius)
        drawCircle(line, radius, style = Stroke(1.5.dp.toPx()))
        for (mark in 0 until 360 step 15) {
            val inner = if (mark % 90 == 0) 0.90f else 0.95f
            drawLine(line, at(mark - heading, radius * inner), at(mark - heading, radius), 1.5.dp.toPx())
        }
        letters.forEachIndexed { index, letter ->
            val text = measurer.measure(letter, letterStyle)
            val middle = at(index * 90 - heading, radius * 0.72f)
            drawText(text, topLeft = middle - Offset(text.size.width / 2f, text.size.height / 2f))
        }

        // The top of the phone: bring the arrow under this mark.
        val marker = Path().apply {
            moveTo(center.x, center.y - radius + outer * 0.10f)
            lineTo(center.x - outer * 0.05f, center.y - radius)
            lineTo(center.x + outer * 0.05f, center.y - radius)
            close()
        }
        drawPath(marker, top)

        val qibla = bearing - heading
        drawLine(gold, center, at(qibla, radius * 0.94f), 6.dp.toPx(), StrokeCap.Round)
        drawCircle(gold, outer * 0.05f)
        kaaba(at(qibla, outer * 0.91f), outer * 0.16f, qibla, band)
    }
}

/** A small Kaaba: a dark cube with its golden band. */
private fun androidx.compose.ui.graphics.drawscope.DrawScope.kaaba(
    middle: Offset,
    side: Float,
    angle: Float,
    band: Color,
) {
    rotate(angle, middle) {
        val corner = middle - Offset(side / 2, side / 2)
        drawRect(Color(0xFF101010), corner, Size(side, side))
        drawRect(band, corner + Offset(0f, side * 0.22f), Size(side, side * 0.16f))
        drawRect(band, corner, Size(side, side), style = Stroke(1.5.dp.toPx()))
    }
}
