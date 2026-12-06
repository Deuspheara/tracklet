/**
 * The choices of a wide window: a card that opens where the person acted, as a menu does on the
 * web and on the desktop, in place of the phone's sheet from the bottom.
 */
package app.tavren.tracklet.designsystem

import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.focusGroup
import androidx.compose.foundation.gestures.detectTapGestures
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.lazy.LazyListScope
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.foundation.text.KeyboardOptions
import androidx.compose.material3.Icon
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.Stable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberUpdatedState
import androidx.compose.runtime.setValue
import androidx.compose.runtime.staticCompositionLocalOf
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.draw.shadow
import androidx.compose.ui.focus.FocusRequester
import androidx.compose.ui.focus.focusRequester
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.input.key.Key
import androidx.compose.ui.input.key.KeyEventType
import androidx.compose.ui.input.key.key
import androidx.compose.ui.input.key.onPreviewKeyEvent
import androidx.compose.ui.input.key.type
import androidx.compose.ui.input.pointer.PointerEventPass
import androidx.compose.ui.input.pointer.PointerEventType
import androidx.compose.ui.input.pointer.pointerInput
import androidx.compose.ui.layout.layout
import androidx.compose.ui.layout.onGloballyPositioned
import androidx.compose.ui.layout.positionInWindow
import androidx.compose.ui.semantics.heading
import androidx.compose.ui.semantics.isTraversalGroup
import androidx.compose.ui.semantics.paneTitle
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.unit.Dp
import androidx.compose.ui.unit.IntOffset
import androidx.compose.ui.unit.dp
import app.tavren.tracklet.designsystem.generated.TrackletIcons
import kotlin.math.roundToInt

/** Where the person last pressed, in the window, so that a choice opens there. Null after a key. */
@Stable
class MenuAnchor {
    var point by mutableStateOf<Offset?>(null)
}

val LocalMenuAnchor = staticCompositionLocalOf { MenuAnchor() }

/**
 * Notes where a press fell, before the control that takes it, and forgets it at the next key: a
 * choice opened by a key then has no point and opens near the top, as the palette does.
 */
@Composable
fun Modifier.menuAnchoring(anchor: MenuAnchor): Modifier {
    var origin by remember { mutableStateOf(Offset.Zero) }
    return this
        .onGloballyPositioned { origin = it.positionInWindow() }
        .onPreviewKeyEvent {
            if (it.type == KeyEventType.KeyDown) anchor.point = null
            false
        }
        .pointerInput(anchor) {
            awaitPointerEventScope {
                while (true) {
                    val event = awaitPointerEvent(PointerEventPass.Initial)
                    if (event.type == PointerEventType.Press) {
                        event.changes.firstOrNull()?.let { anchor.point = origin + it.position }
                    }
                }
            }
        }
}

/** A popover's measures and tones in one look. */
internal data class PopoverStyle(
    val width: Dp,
    val radius: Dp,
    val surface: Color,
    val border: Color?,
    val rowHeight: Dp,
    val rowRadius: Dp,
    val selected: Color
)

/**
 * A tablet's is a Material 3 menu: 12 corners on the high surface, rows lit in the secondary
 * container. A laptop's is the desktop's: 8 corners on the popover with a strong border and the
 * hover fill. Rows are 44 high in both: the repo's touch size, which a laptop's screen may need.
 */
@Composable
internal fun popoverStyle(look: Look): PopoverStyle {
    val colors = Tracklet.colors
    return if (look == Look.Material) {
        val tones = materialTones()
        PopoverStyle(
            width = 320.dp,
            radius = 12.dp,
            surface = tones.surfaceHigh,
            border = null,
            rowHeight = 44.dp,
            rowRadius = 8.dp,
            selected = tones.secondary
        )
    } else {
        PopoverStyle(
            width = 288.dp,
            radius = 8.dp,
            surface = colors.popover,
            border = colors.borderStrong,
            rowHeight = 44.dp,
            rowRadius = 6.dp,
            selected = colors.popoverHover
        )
    }
}

private val EdgeGap = 8.dp
private val FromTop = 64.dp
private val ListMax = 360.dp

/**
 * A card of options at the point the person acted: below it, or above it when there is no room,
 * and always inside the screen. Closed by Escape, by the back gesture and by a press outside it.
 */
@Composable
internal fun PopoverCard(title: String, onClose: () -> Unit, search: PickerSearch?, options: LazyListScope.() -> Unit) {
    val style = popoverStyle(LocalLook.current)
    // Where it was asked for, when it was: a later press does not move it.
    val anchor = LocalMenuAnchor.current
    val opened = remember { anchor.point }
    val close by rememberUpdatedState(onClose)
    val back = backShrinks(onBack = onClose)
    var origin by remember { mutableStateOf(Offset.Zero) }
    val focus = remember { FocusRequester() }
    CoversScreen(modal = true)
    LaunchedEffect(Unit) { runCatching { focus.requestFocus() } }
    Box(
        Modifier
            .fillMaxSize()
            .onGloballyPositioned { origin = it.positionInWindow() }
            // Plain touch handling: a clickable here would read the whole card as one button.
            .pointerInput(Unit) { detectTapGestures { close() } }
    ) {
        val shape = RoundedCornerShape(style.radius)
        Column(
            back
                .placedAt(opened?.let { it - origin }, EdgeGap, FromTop)
                .width(style.width)
                .shadow(12.dp, shape)
                .background(style.surface, shape)
                .let { if (style.border != null) it.border(1.dp, style.border, shape) else it }
                .clip(shape)
                .pointerInput(Unit) { detectTapGestures {} }
                .onPreviewKeyEvent {
                    val escape = it.key == Key.Escape && it.type == KeyEventType.KeyDown
                    if (escape) close()
                    escape
                }
                .semantics {
                    paneTitle = title
                    isTraversalGroup = true
                }
                .focusRequester(focus)
                .focusGroup()
                .padding(Space.xs)
        ) {
            Text(
                title,
                style = Tracklet.type.caption,
                color = Tracklet.colors.textTertiary,
                modifier = Modifier
                    .padding(horizontal = Space.md, vertical = Space.sm)
                    .semantics { heading() }
            )
            if (search != null) {
                Row(
                    Modifier
                        .fillMaxWidth()
                        .padding(horizontal = Space.xs, vertical = Space.xs)
                        .background(Tracklet.colors.controlActive, RoundedCornerShape(style.rowRadius))
                        .heightIn(min = style.rowHeight)
                        .padding(horizontal = Space.md),
                    horizontalArrangement = Arrangement.spacedBy(Space.sm),
                    verticalAlignment = Alignment.CenterVertically
                ) {
                    Icon(
                        TrackletIcons.Search,
                        contentDescription = null,
                        tint = Tracklet.colors.textTertiary,
                        modifier = Modifier.size(18.dp)
                    )
                    PlainField(
                        search.words,
                        search.onChange,
                        search.hint,
                        style = Tracklet.type.body,
                        keyboard = KeyboardOptions(autoCorrectEnabled = false),
                        singleLine = true,
                        modifier = Modifier.weight(1f)
                    )
                }
            }
            LazyColumn(Modifier.heightIn(max = ListMax), content = options)
        }
    }
}

/**
 * Places a card at `point` (in its parent): under it, or over it when it would run past the foot,
 * and kept `gap` inside every edge. Without a point it sits centred, `top` from the top.
 */
private fun Modifier.placedAt(point: Offset?, gap: Dp, top: Dp): Modifier = layout { measurable, constraints ->
    val placeable = measurable.measure(constraints.copy(minWidth = 0, minHeight = 0))
    val g = gap.roundToPx()
    val width = constraints.maxWidth
    val height = constraints.maxHeight
    val x = if (point == null) (width - placeable.width) / 2 else point.x.roundToInt()
    val below = if (point == null) top.roundToPx() else point.y.roundToInt()
    val y = if (point != null && below + placeable.height > height - g) below - placeable.height else below
    val at = IntOffset(
        x.coerceIn(g, maxOf(g, width - placeable.width - g)),
        y.coerceIn(g, maxOf(g, height - placeable.height - g))
    )
    layout(constraints.maxWidth, constraints.maxHeight) { placeable.place(at) }
}
