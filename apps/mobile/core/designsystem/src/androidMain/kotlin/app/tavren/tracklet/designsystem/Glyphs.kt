package app.tavren.tracklet.designsystem

import androidx.compose.foundation.background
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.material3.Icon
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.PathFillType
import androidx.compose.ui.graphics.SolidColor
import androidx.compose.ui.graphics.StrokeCap
import androidx.compose.ui.graphics.StrokeJoin
import androidx.compose.ui.graphics.vector.ImageVector
import androidx.compose.ui.graphics.vector.addPathNodes
import androidx.compose.ui.semantics.clearAndSetSemantics
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.unit.Dp
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import app.tavren.tracklet.designsystem.generated.TrackletIcons
import app.tavren.tracklet.model.Person
import app.tavren.tracklet.model.Priority
import app.tavren.tracklet.model.StateKind

/** A glyph drawn in a square view box of `size`; the generated icons are built with it. */
internal fun icon(
    name: String,
    size: Float,
    left: Float = 0f,
    top: Float = 0f,
    shapes: ImageVector.Builder.() -> Unit
): ImageVector = ImageVector.Builder(
    name = name,
    defaultWidth = 24.dp,
    defaultHeight = 24.dp,
    viewportWidth = size,
    viewportHeight = size
).apply {
    addGroup(translationX = -left, translationY = -top)
    shapes()
    clearGroup()
}.build()

/** One path of a glyph, in the tint of wherever it is drawn. */
internal fun ImageVector.Builder.shape(
    data: String,
    fill: Float? = null,
    stroke: Float? = null,
    evenOdd: Boolean = false
) {
    addPath(
        pathData = addPathNodes(data),
        pathFillType = if (evenOdd) PathFillType.EvenOdd else PathFillType.NonZero,
        fill = fill?.let { SolidColor(Color.Black) },
        fillAlpha = fill ?: 1f,
        stroke = stroke?.let { SolidColor(Color.Black) },
        strokeLineWidth = stroke ?: 0f,
        strokeLineCap = StrokeCap.Round,
        strokeLineJoin = StrokeJoin.Round
    )
}

/** The glyph of a workflow status. `name` is what a screen reader says. */
@Composable
fun StatusGlyph(kind: StateKind, name: String, modifier: Modifier = Modifier, size: Dp = 18.dp) {
    val colors = Tracklet.colors
    val (image, tint) = when (kind) {
        StateKind.Backlog -> TrackletIcons.StatusBacklog to colors.statusBacklog
        StateKind.Todo -> TrackletIcons.StatusTodo to colors.statusTodo
        StateKind.Started -> TrackletIcons.StatusProgress to colors.statusProgress
        StateKind.Done -> TrackletIcons.StatusDone to colors.statusDone
        StateKind.Canceled -> TrackletIcons.StatusCanceled to colors.statusCanceled
    }
    Icon(image, contentDescription = name, tint = tint, modifier = modifier.size(size))
}

@Composable
fun PriorityGlyph(priority: Priority, modifier: Modifier = Modifier, size: Dp = 16.dp) {
    val colors = Tracklet.colors
    val image = when (priority) {
        Priority.None -> TrackletIcons.PriorityNone
        Priority.Urgent -> TrackletIcons.PriorityUrgent
        Priority.High -> TrackletIcons.PriorityHigh
        Priority.Medium -> TrackletIcons.PriorityMedium
        Priority.Low -> TrackletIcons.PriorityLow
    }
    Icon(
        image,
        contentDescription = if (priority == Priority.None) "No priority" else "${priority.name} priority",
        tint = if (priority == Priority.Urgent) colors.urgent else colors.textTertiary,
        modifier = modifier.size(size)
    )
}

/** A person's initial on their colour: round for people, a rounded square for agents. */
@Composable
fun Avatar(person: Person, modifier: Modifier = Modifier, size: Dp = 24.dp) {
    Box(
        modifier
            .size(size)
            .background(colorOf(person.color), if (person.isAgent) RoundedCornerShape(6.dp) else CircleShape)
            .clearAndSetSemantics { contentDescription = person.name },
        contentAlignment = Alignment.Center
    ) {
        Text(
            person.name.take(1).uppercase(),
            color = Color.White,
            // Sized with the circle rather than with the text setting.
            fontSize = (size.value * 0.46f).sp
        )
    }
}

/** `#rrggbb` as the server writes it; grey for anything else. */
fun colorOf(hex: String): Color {
    val value = hex.removePrefix("#").takeIf { it.length == 6 }?.toLongOrNull(16)
    return if (value == null) Color.Gray else Color(0xFF000000 or value)
}
