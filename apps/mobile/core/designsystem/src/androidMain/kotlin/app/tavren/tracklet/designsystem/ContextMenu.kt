/**
 * A menu of a wide window, as the web app and the desktop open one: where the person pressed, its
 * lines in the look's own style, and a card to its side for the lines that lead to choices.
 */
package app.tavren.tracklet.designsystem

import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.focusGroup
import androidx.compose.foundation.gestures.detectTapGestures
import androidx.compose.foundation.hoverable
import androidx.compose.foundation.interaction.MutableInteractionSource
import androidx.compose.foundation.interaction.collectIsHoveredAsState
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
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.selection.selectable
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.foundation.verticalScroll
import androidx.compose.material3.Checkbox
import androidx.compose.material3.CheckboxDefaults
import androidx.compose.material3.DropdownMenuItem
import androidx.compose.material3.ExperimentalMaterial3ExpressiveApi
import androidx.compose.material3.Icon
import androidx.compose.material3.MenuDefaults
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableFloatStateOf
import androidx.compose.runtime.mutableStateMapOf
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberUpdatedState
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.focus.FocusRequester
import androidx.compose.ui.focus.focusRequester
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.geometry.Rect
import androidx.compose.ui.input.key.Key
import androidx.compose.ui.input.key.KeyEventType
import androidx.compose.ui.input.key.key
import androidx.compose.ui.input.key.onPreviewKeyEvent
import androidx.compose.ui.input.key.type
import androidx.compose.ui.input.pointer.PointerIcon
import androidx.compose.ui.input.pointer.pointerHoverIcon
import androidx.compose.ui.input.pointer.pointerInput
import androidx.compose.ui.layout.boundsInWindow
import androidx.compose.ui.layout.layout
import androidx.compose.ui.layout.onGloballyPositioned
import androidx.compose.ui.layout.positionInWindow
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.semantics.heading
import androidx.compose.ui.semantics.isTraversalGroup
import androidx.compose.ui.semantics.paneTitle
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.IntOffset
import androidx.compose.ui.unit.dp
import app.tavren.tracklet.designsystem.generated.TrackletIcons
import kotlin.math.roundToInt

/** What a menu is made of. */
sealed interface MenuPart {
    /** A small heading over the lines after it. */
    data class Heading(val text: String) : MenuPart

    /** A line between two groups of lines. */
    data object Separator : MenuPart

    /**
     * One line. With `sub` it leads to a card at its side, which `sub` fills; without, it acts, and
     * what it does closes the menu if the menu is to close.
     */
    data class Line(
        val title: String,
        val onClick: () -> Unit = {},
        val leading: (@Composable () -> Unit)? = null,
        /** The keys that do the same, as caps: `Ctrl`, `Shift`, `C`. */
        val keys: List<String> = emptyList(),
        val danger: Boolean = false,
        /** What the line is set to, said at its end: `Status` for Group by. */
        val detail: String? = null,
        /** A box before the line, ticked or not, for a line that switches something. */
        val checkbox: Boolean? = null,
        val sub: (@Composable ColumnScope.() -> Unit)? = null
    ) : MenuPart
}

/**
 * A menu over the screen at the point the person pressed. Closed by Escape, by the back gesture
 * and by a press outside. Hovering a line with a card (or Right) opens it; Left closes it. `showing`
 * is the line whose card is open at first.
 */
@Composable
fun ContextMenu(
    title: String,
    parts: List<MenuPart>,
    onClose: () -> Unit,
    showing: Int? = null,
    search: PickerSearch? = null
) {
    val style = popoverStyle(LocalLook.current)
    val anchor = LocalMenuAnchor.current
    val opened = remember { anchor.point }
    val close by rememberUpdatedState(onClose)
    val back = backShrinks(onBack = onClose)
    var origin by remember { mutableStateOf(Offset.Zero) }
    var root by remember { mutableStateOf(Rect.Zero) }
    var open by remember { mutableStateOf(showing) }
    val tops = remember { mutableStateMapOf<Int, Float>() }
    val menuFocus = remember { FocusRequester() }
    val subFocus = remember { FocusRequester() }
    var byKey by remember { mutableStateOf(false) }
    CoversScreen(modal = true)
    LaunchedEffect(Unit) { runCatching { menuFocus.requestFocus() } }
    LaunchedEffect(open, byKey) {
        if (open != null && byKey) runCatching { subFocus.requestFocus() }
    }
    Box(
        Modifier
            .fillMaxSize()
            .onGloballyPositioned { origin = it.positionInWindow() }
            .pointerInput(Unit) { detectTapGestures { close() } }
    ) {
        Column(
            back
                .placedAt(opened?.let { it - origin }, EdgeGap, EdgeGap)
                .width(style.width)
                .popoverSurface(style)
                .onGloballyPositioned { root = it.boundsInWindow() }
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
                .focusRequester(menuFocus)
                .focusGroup()
                .heightIn(max = 560.dp)
                .verticalScroll(rememberScrollState())
        ) {
            if (search != null) PopoverSearch(search, style)
            Column(Modifier.padding(Space.xs)) {
                parts.forEachIndexed { index, part ->
                    when (part) {
                        is MenuPart.Heading -> Text(
                            part.text,
                            style = Tracklet.type.caption,
                            color = Tracklet.colors.textTertiary,
                            modifier = Modifier
                                .height(32.dp)
                                .padding(horizontal = Space.md)
                                .wrapContentLine()
                                .semantics { heading() }
                        )

                        MenuPart.Separator -> Box(
                            Modifier.fillMaxWidth().height(9.dp),
                            contentAlignment = Alignment.Center
                        ) {
                            Box(Modifier.fillMaxWidth().height(1.dp).background(style.divider))
                        }

                        is MenuPart.Line -> MenuLineRow(
                            part,
                            style,
                            isOpen = open == index,
                            onTop = { tops[index] = it },
                            onHover = {
                                byKey = false
                                open = if (part.sub != null) index else null
                            },
                            onOpen = {
                                if (part.sub != null) {
                                    byKey = true
                                    open = index
                                }
                            },
                            onAct = part.onClick
                        )
                    }
                }
            }
        }
        val line = open?.let { parts.getOrNull(it) as? MenuPart.Line }
        val sub = line?.sub
        if (sub != null) {
            val top = (tops[open] ?: root.top) - origin.y
            Column(
                Modifier
                    .placedBeside(root.translate(-origin), top, EdgeGap)
                    .width(style.width)
                    .popoverSurface(style)
                    .pointerInput(Unit) { detectTapGestures {} }
                    .onPreviewKeyEvent {
                        val left = it.key == Key.DirectionLeft && it.type == KeyEventType.KeyDown
                        if (left) {
                            byKey = false
                            open = null
                            runCatching { menuFocus.requestFocus() }
                        }
                        left
                    }
                    .semantics {
                        paneTitle = line.title
                        isTraversalGroup = true
                    }
                    .focusRequester(subFocus)
                    .focusGroup(),
                content = sub
            )
        }
    }
}

@Composable
private fun Modifier.wrapContentLine(): Modifier = this.layout { measurable, constraints ->
    val placeable = measurable.measure(constraints)
    layout(placeable.width, constraints.maxHeight.coerceAtMost(32.dp.roundToPx())) {
        placeable.place(0, (constraints.maxHeight.coerceAtMost(32.dp.roundToPx()) - placeable.height) / 2)
    }
}

@OptIn(ExperimentalMaterial3ExpressiveApi::class)
@Composable
private fun MenuLineRow(
    line: MenuPart.Line,
    style: PopoverStyle,
    isOpen: Boolean,
    onTop: (Float) -> Unit,
    onHover: () -> Unit,
    onOpen: () -> Unit,
    onAct: () -> Unit
) {
    val colors = Tracklet.colors
    val interactions = remember { MutableInteractionSource() }
    val hovered by interactions.collectIsHoveredAsState()
    LaunchedEffect(hovered) { if (hovered) onHover() }
    val ink = if (line.danger) colors.danger else colors.text
    if (LocalLook.current == Look.Desktop) {
        // Material's menu item, which draws its own hover and focus.
        DropdownMenuItem(
            onClick = { if (line.sub != null) onOpen() else onAct() },
            text = { Text(line.title, style = Tracklet.type.body, maxLines = 1, overflow = TextOverflow.Ellipsis) },
            shape = RoundedCornerShape(style.rowRadius),
            contentPadding = PaddingValues(horizontal = 12.dp),
            modifier = Modifier
                .fillMaxWidth()
                .height(style.rowHeight)
                .pointerHoverIcon(PointerIcon.Hand)
                .background(
                    if (isOpen) style.hover else androidx.compose.ui.graphics.Color.Transparent,
                    RoundedCornerShape(style.rowRadius)
                )
                .onGloballyPositioned { onTop(it.positionInWindow().y) }
                .onPreviewKeyEvent {
                    val right = it.key == Key.DirectionRight && it.type == KeyEventType.KeyDown
                    if (right && line.sub != null) onOpen()
                    right && line.sub != null
                },
            leadingIcon = {
                Box(Modifier.size(18.dp), contentAlignment = Alignment.Center) {
                    when {
                        line.checkbox != null -> CheckBox(line.checkbox)
                        line.leading != null -> line.leading.invoke()
                    }
                }
            },
            trailingContent = { LineEnd(line) },
            colors = MenuDefaults.itemColors().copy(textColor = ink),
            interactionSource = interactions
        )
        return
    }
    Row(
        Modifier
            .fillMaxWidth()
            .clip(RoundedCornerShape(style.rowRadius))
            .background(if (hovered || isOpen) style.hover else androidx.compose.ui.graphics.Color.Transparent)
            .onGloballyPositioned { onTop(it.positionInWindow().y) }
            .onPreviewKeyEvent {
                val right = it.key == Key.DirectionRight && it.type == KeyEventType.KeyDown
                if (right && line.sub != null) onOpen()
                right && line.sub != null
            }
            .hoverable(interactions)
            .selectable(selected = false, interactionSource = interactions, indication = null, role = Role.Button) {
                if (line.sub != null) onOpen() else onAct()
            }
            .heightIn(min = style.rowHeight)
            .padding(horizontal = Space.md),
        horizontalArrangement = Arrangement.spacedBy(Space.md),
        verticalAlignment = Alignment.CenterVertically
    ) {
        Box(Modifier.size(18.dp), contentAlignment = Alignment.Center) {
            when {
                line.checkbox != null -> CheckBox(line.checkbox)
                line.leading != null -> line.leading.invoke()
            }
        }
        Text(
            line.title,
            style = Tracklet.type.body,
            color = ink,
            maxLines = 1,
            overflow = TextOverflow.Ellipsis,
            modifier = Modifier.weight(1f)
        )
        LineEnd(line)
    }
}

/** What a line says at its end: its setting, its keys, and the arrow to its card. */
@Composable
private fun LineEnd(line: MenuPart.Line) {
    val colors = Tracklet.colors
    Row(
        horizontalArrangement = Arrangement.spacedBy(Space.md),
        verticalAlignment = Alignment.CenterVertically
    ) {
        if (line.detail != null) {
            Text(line.detail, style = Tracklet.type.caption, color = colors.textTertiary, maxLines = 1)
        }
        if (line.keys.isNotEmpty()) {
            Row(horizontalArrangement = Arrangement.spacedBy(3.dp)) { line.keys.forEach { Keycap(it) } }
        }
        if (line.sub != null) {
            Icon(
                TrackletIcons.ChevronRight,
                contentDescription = null,
                tint = colors.textTertiary,
                modifier = Modifier.size(16.dp)
            )
        }
    }
}

/**
 * Places a card beside `anchor` (a menu, in the parent): to its right, or to its left when there
 * is no room, level with `top` and kept `gap` inside every edge.
 */
private fun Modifier.placedBeside(anchor: Rect, top: Float, gap: androidx.compose.ui.unit.Dp): Modifier =
    layout { measurable, constraints ->
        val placeable = measurable.measure(constraints.copy(minWidth = 0, minHeight = 0))
        val g = gap.roundToPx()
        val overlap = 4.dp.roundToPx()
        val right = anchor.right.roundToInt() - overlap
        val x = if (right + placeable.width > constraints.maxWidth - g) {
            anchor.left.roundToInt() - placeable.width + overlap
        } else {
            right
        }
        val y = top.roundToInt() - Space.xs.roundToPx()
        val at = IntOffset(
            x.coerceIn(g, maxOf(g, constraints.maxWidth - placeable.width - g)),
            y.coerceIn(g, maxOf(g, constraints.maxHeight - placeable.height - g))
        )
        layout(constraints.maxWidth, constraints.maxHeight) { placeable.place(at) }
    }

/** A box that is ticked or not. */
@Composable
internal fun CheckBox(ticked: Boolean) {
    val colors = Tracklet.colors
    if (LocalLook.current == Look.Desktop) {
        // The row is what is pressed: the box only shows.
        Box(Modifier.size(18.dp), contentAlignment = Alignment.Center) {
            Checkbox(
                checked = ticked,
                onCheckedChange = null,
                colors = CheckboxDefaults.colors(checkedColor = colors.accent, checkmarkColor = colors.accentFg)
            )
        }
        return
    }
    val shape = RoundedCornerShape(5.dp)
    Box(
        Modifier
            .size(18.dp)
            .clip(shape)
            .background(if (ticked) colors.accent else androidx.compose.ui.graphics.Color.Transparent)
            .border(1.5.dp, if (ticked) colors.accent else colors.textTertiary, shape),
        contentAlignment = Alignment.Center
    ) {
        if (ticked) {
            Icon(
                TrackletIcons.Check,
                contentDescription = null,
                tint = colors.accentFg,
                modifier = Modifier.size(14.dp)
            )
        }
    }
}
