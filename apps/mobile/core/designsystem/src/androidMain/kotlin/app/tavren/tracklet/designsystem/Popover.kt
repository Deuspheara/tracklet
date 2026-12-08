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
import androidx.compose.foundation.layout.ColumnScope
import androidx.compose.foundation.layout.PaddingValues
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.layout.widthIn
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
data class PopoverStyle(
    val width: Dp,
    val radius: Dp,
    val surface: Color,
    val border: Color?,
    val divider: Color,
    val rowHeight: Dp,
    val rowRadius: Dp,
    val selected: Color,
    val onSelected: Color,
    val hover: Color,
    val check: Color
)

/**
 * The validated prototype's popover (TRK-241). A tablet's is a Material 3 menu: 16 corners on the
 * high surface, 12 corner rows, the chosen one lit in the secondary container. A laptop's is the
 * same, narrower and with 36 high rows for its pointer. A tablet's rows are 44 high: the repo's
 * touch size.
 */
@Composable
fun popoverStyle(look: Look): PopoverStyle {
    val colors = Tracklet.colors
    // A laptop's menus are Material's too, closer set.
    val desktop = look == Look.Desktop
    return if (look == Look.Material || desktop) {
        val tones = materialTones()
        PopoverStyle(
            width = if (desktop) 288.dp else 320.dp,
            radius = 16.dp,
            surface = tones.surfaceHigh,
            border = null,
            divider = tones.outline,
            rowHeight = if (desktop) 36.dp else 44.dp,
            rowRadius = 12.dp,
            selected = tones.secondary,
            onSelected = tones.onSecondary,
            hover = colors.text.copy(alpha = 0.10f),
            check = tones.onSecondary
        )
    } else {
        PopoverStyle(
            width = 288.dp,
            radius = 8.dp,
            surface = colors.popover,
            border = colors.borderStrong,
            divider = colors.borderPanel,
            rowHeight = 44.dp,
            rowRadius = 6.dp,
            selected = colors.popoverHover,
            onSelected = colors.text,
            hover = colors.popoverHover,
            check = colors.accent
        )
    }
}

internal val EdgeGap = 8.dp
private val FromTop = 64.dp
private val ListMax = 360.dp

/** The card itself, in `look`: the surface, its corners, its border and its shadow. */
@Composable
fun Modifier.popoverSurface(style: PopoverStyle): Modifier {
    val shape = RoundedCornerShape(style.radius)
    return this
        .shadow(12.dp, shape)
        .background(style.surface, shape)
        .let { if (style.border != null) it.border(1.dp, style.border, shape) else it }
        .clip(shape)
}

/** The search row on top of a card: 48 high, a line under it. */
@Composable
fun PopoverSearch(search: PickerSearch, style: PopoverStyle, modifier: Modifier = Modifier) {
    Column(modifier) {
        Row(
            Modifier.fillMaxWidth().height(48.dp).padding(horizontal = Space.lg),
            horizontalArrangement = Arrangement.spacedBy(Space.md),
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
        Box(Modifier.fillMaxWidth().height(1.dp).background(style.divider))
    }
}

/** What a card holds, in its list: 4 in from the edge. */
@Composable
fun PopoverList(modifier: Modifier = Modifier, options: LazyListScope.() -> Unit) {
    LazyColumn(modifier.heightIn(max = ListMax), contentPadding = PaddingValues(Space.xs), content = options)
}

/** A key as a cap, to the right of a line. */
@Composable
internal fun Keycap(label: String) {
    Box(
        Modifier
            .heightIn(min = 18.dp)
            .widthIn(min = 18.dp)
            .clip(RoundedCornerShape(4.dp))
            .background(Tracklet.colors.controlActive)
            .padding(horizontal = 5.dp),
        contentAlignment = Alignment.Center
    ) {
        Text(label, style = Tracklet.type.caption, color = Tracklet.colors.textTertiary, maxLines = 1)
    }
}

/**
 * A card of options at the point the person acted: below it, or above it when there is no room,
 * and always inside the screen. Closed by Escape, by the back gesture and by a press outside it.
 */
@Composable
internal fun PopoverCard(title: String, onClose: () -> Unit, search: PickerSearch?, options: LazyListScope.() -> Unit) {
    val style = popoverStyle(LocalLook.current)
    PopoverFrame(title, onClose) {
        if (search != null) {
            PopoverSearch(search, style)
        } else {
            // Without a search to say what it is for, the card says it.
            Text(
                title,
                style = Tracklet.type.caption,
                color = Tracklet.colors.textTertiary,
                modifier = Modifier.padding(horizontal = Space.lg, vertical = Space.sm).semantics { heading() }
            )
        }
        PopoverList(options = options)
    }
}

/**
 * The card of a popover with whatever it holds: where the person acted, or at `at` (in the window)
 * when the thing that opened it is a place and not a press. Closed as [PopoverCard] is.
 */
@Composable
fun PopoverFrame(
    title: String,
    onClose: () -> Unit,
    at: Offset? = null,
    width: Dp? = null,
    content: @Composable ColumnScope.() -> Unit
) {
    val style = popoverStyle(LocalLook.current)
    // Where it was asked for, when it was: a later press does not move it.
    val anchor = LocalMenuAnchor.current
    val opened = remember { at ?: anchor.point }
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
        Column(
            back
                .placedAt(opened?.let { it - origin }, EdgeGap, FromTop)
                .width(width ?: style.width)
                .popoverSurface(style)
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
                .focusGroup(),
            content = content
        )
    }
}

/**
 * Places a card at `point` (in its parent): under it, or over it when it would run past the foot,
 * and kept `gap` inside every edge. Without a point it sits centred, `top` from the top.
 */
internal fun Modifier.placedAt(point: Offset?, gap: Dp, top: Dp): Modifier = layout { measurable, constraints ->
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
