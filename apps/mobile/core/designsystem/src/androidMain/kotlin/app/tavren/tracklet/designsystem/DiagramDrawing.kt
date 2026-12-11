package app.tavren.tracklet.designsystem

import androidx.compose.foundation.Canvas
import androidx.compose.foundation.layout.BoxWithConstraints
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.size
import androidx.compose.runtime.Composable
import androidx.compose.ui.Modifier
import androidx.compose.ui.geometry.CornerRadius
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.geometry.Size
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.Path
import androidx.compose.ui.graphics.drawscope.DrawScope
import androidx.compose.ui.graphics.drawscope.Stroke
import androidx.compose.ui.graphics.drawscope.scale
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.text.TextMeasurer
import androidx.compose.ui.text.TextStyle
import androidx.compose.ui.text.drawText
import androidx.compose.ui.text.rememberTextMeasurer
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import app.tavren.tracklet.designsystem.generated.TrackletColors
import app.tavren.tracklet.model.BoxShape
import app.tavren.tracklet.model.Diagram
import app.tavren.tracklet.model.DiagramBox
import app.tavren.tracklet.model.DiagramLine
import app.tavren.tracklet.model.DiagramPoint
import app.tavren.tracklet.presentation.SharedWords
import kotlin.math.atan2
import kotlin.math.cos
import kotlin.math.sin

/** Room around the drawing for the strokes at its edge, in its own units. */
private const val EDGE = 2f
private const val ARROW = 7f
private const val ARROW_SPREAD = 0.45f

/** A flowchart as the server placed it, one of its units to a point, shrunk to fit if it must. */
@Composable
internal fun DiagramDrawing(diagram: Diagram) {
    val colors = Tracklet.colors
    val measurer = rememberTextMeasurer()
    // The server sized the boxes for letters of this height, whatever the system's text size.
    val style = TextStyle(color = colors.text)
    val said = SharedWords.controlDiagram(diagram.boxes.joinToString { it.label })
    BoxWithConstraints(Modifier.fillMaxWidth()) {
        val wide = (diagram.width + EDGE * 2).dp
        val shrink = if (wide > maxWidth) maxWidth / wide else 1f
        Canvas(
            Modifier
                .size(wide * shrink, (diagram.height + EDGE * 2).dp * shrink)
                .semantics { contentDescription = said }
        ) {
            val unit = 1.dp.toPx() * shrink
            scale(unit, Offset.Zero) {
                val label = style.copy(fontSize = (12.5f / (density * fontScale)).sp)
                diagram.lines.forEach { path(it, colors, measurer, label) }
                diagram.boxes.forEach { box(it, colors, measurer, label) }
            }
        }
    }
}

private fun DiagramPoint.offset() = Offset(x + EDGE, y + EDGE)

private fun DrawScope.path(line: DiagramLine, colors: TrackletColors, measurer: TextMeasurer, style: TextStyle) {
    if (line.points.size < 2) return
    val points = line.points.map { it.offset() }
    points.zipWithNext().forEach { (from, to) -> drawLine(colors.textTertiary, from, to, strokeWidth = 1f) }
    if (line.arrow) {
        val tip = points.last()
        val before = points[points.size - 2]
        val angle = atan2(tip.y - before.y, tip.x - before.x)
        val head = Path().apply {
            moveTo(tip.x, tip.y)
            listOf(-ARROW_SPREAD, ARROW_SPREAD).forEach { side ->
                lineTo(tip.x - ARROW * cos(angle + side), tip.y - ARROW * sin(angle + side))
            }
            close()
        }
        drawPath(head, colors.textTertiary)
    }
    if (line.label.isNotEmpty()) {
        val middle = points.size / 2
        val at = (points[middle - 1] + points[middle]) / 2f
        // On a patch of the page's own colour, so that the stroke does not cross the letters.
        centred(line.label, at, measurer, style.copy(color = colors.textSecondary), ground = colors.canvas)
    }
}

private fun DrawScope.box(box: DiagramBox, colors: TrackletColors, measurer: TextMeasurer, style: TextStyle) {
    val at = Offset(box.x + EDGE, box.y + EDGE)
    val size = Size(box.w, box.h)
    if (box.shape == BoxShape.Choice) {
        val diamond = Path().apply {
            moveTo(at.x + box.w / 2, at.y)
            lineTo(at.x + box.w, at.y + box.h / 2)
            lineTo(at.x + box.w / 2, at.y + box.h)
            lineTo(at.x, at.y + box.h / 2)
            close()
        }
        drawPath(diamond, colors.popover)
        drawPath(diamond, colors.borderStrong, style = Stroke(1f))
    } else {
        val round = CornerRadius(if (box.shape == BoxShape.Round) box.h / 2 else 6f)
        drawRoundRect(colors.popover, at, size, round)
        drawRoundRect(colors.borderStrong, at, size, round, style = Stroke(1f))
    }
    centred(box.label, at + Offset(box.w / 2, box.h / 2), measurer, style)
}

private fun DrawScope.centred(
    words: String,
    at: Offset,
    measurer: TextMeasurer,
    style: TextStyle,
    ground: Color? = null
) {
    val laid = measurer.measure(words, style, density = this, softWrap = false)
    val size = Size(laid.size.width.toFloat(), laid.size.height.toFloat())
    val corner = at - Offset(size.width / 2, size.height / 2)
    if (ground != null) drawRect(ground, corner, size)
    drawText(laid, topLeft = corner)
}
