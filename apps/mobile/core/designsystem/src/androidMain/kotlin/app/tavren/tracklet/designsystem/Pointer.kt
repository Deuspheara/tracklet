/**
 * A mouse or a trackpad over the rows of a list, as on the desktop (`crates/ui/src/modality.rs`):
 * hover marks a row until the keyboard is used, the secondary button opens the row's menu, and
 * Shift or Control with a click selects. A finger is left to the row's own click.
 */
package app.tavren.tracklet.designsystem

import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.interaction.MutableInteractionSource
import androidx.compose.foundation.interaction.collectIsFocusedAsState
import androidx.compose.foundation.interaction.collectIsHoveredAsState
import androidx.compose.runtime.Composable
import androidx.compose.runtime.Stable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.setValue
import androidx.compose.runtime.staticCompositionLocalOf
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.drawBehind
import androidx.compose.ui.focus.onFocusChanged
import androidx.compose.ui.geometry.CornerRadius
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.geometry.Size
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.RectangleShape
import androidx.compose.ui.graphics.Shape
import androidx.compose.ui.graphics.drawscope.DrawScope
import androidx.compose.ui.input.pointer.PointerEvent
import androidx.compose.ui.input.pointer.PointerEventPass
import androidx.compose.ui.input.pointer.PointerEventType
import androidx.compose.ui.input.pointer.PointerType
import androidx.compose.ui.input.pointer.isCtrlPressed
import androidx.compose.ui.input.pointer.isPrimaryPressed
import androidx.compose.ui.input.pointer.isSecondaryPressed
import androidx.compose.ui.input.pointer.isShiftPressed
import androidx.compose.ui.input.pointer.pointerInput
import androidx.compose.ui.semantics.selected
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.unit.LayoutDirection
import androidx.compose.ui.unit.dp

/** Which was used last, the keyboard or the pointer: hover is not shown while it is the keyboard. */
@Stable
class InputModality {
    var keyboard by mutableStateOf(false)
}

/** The screen's modality; a list's rows read it, its keys and its pointer set it. */
val LocalInputModality = staticCompositionLocalOf { InputModality() }

/** Notes that the pointer moved, so that hover shows again after keyboard use. */
fun Modifier.pointerModality(modality: InputModality): Modifier = pointerInput(modality) {
    awaitPointerEventScope {
        while (true) {
            val event = awaitPointerEvent(PointerEventPass.Initial)
            if (event.type == PointerEventType.Move && event.changes.any { it.type == PointerType.Mouse }) {
                modality.keyboard = false
            }
        }
    }
}

/** Where a row stands in its list's selection, as it is drawn. */
data class RowMarks(val selected: Boolean = false, val cursor: Boolean = false)

/** What a row does with a mouse and with keyboard focus. */
data class RowPointer(
    /** The secondary button: the row's menu. */
    val onMenu: () -> Unit,
    /** A click with Shift or Control: true when it selected, and the row's click is not made. */
    val onModifiedClick: (shift: Boolean, primary: Boolean) -> Boolean,
    /** The keyboard's focus came to the row. */
    val onFocus: () -> Unit
)

/**
 * A mouse's secondary button and modified clicks, seen before the row's own click: a handled one
 * is used up, press to release, so that the row does not also open.
 */
fun Modifier.rowPointer(pointer: RowPointer?): Modifier {
    if (pointer == null) return this
    return onFocusChanged { if (it.isFocused) pointer.onFocus() }
        .pointerInput(pointer) {
            awaitPointerEventScope {
                while (true) {
                    val event = awaitPointerEvent(PointerEventPass.Initial)
                    if (!pointer.answers(event)) continue
                    event.changes.forEach { it.consume() }
                    do {
                        val next = awaitPointerEvent(PointerEventPass.Initial)
                        next.changes.forEach { it.consume() }
                    } while (next.changes.any { it.pressed })
                }
            }
        }
}

/** Whether a mouse press is the menu's or a modified click this row took. */
private fun RowPointer.answers(event: PointerEvent): Boolean {
    val mouse = event.changes.firstOrNull()?.type == PointerType.Mouse
    if (event.type != PointerEventType.Press || !mouse) return false
    val keys = event.keyboardModifiers
    return when {
        event.buttons.isSecondaryPressed -> {
            onMenu()
            true
        }

        event.buttons.isPrimaryPressed && (keys.isShiftPressed || keys.isCtrlPressed) ->
            onModifiedClick(keys.isShiftPressed, keys.isCtrlPressed)

        else -> false
    }
}

/**
 * How a row is marked, as the large-screen design draws it (style v2,
 * `prototypes/large-screens/index.html`): the selected fill, the hover fill while the pointer is
 * used, a thin accent bar at the start for the keyboard's cursor, and a ring for focus. `shape`
 * is the row's. A row that is none of them is drawn exactly as before.
 */
@Composable
fun Modifier.rowMarks(
    marks: RowMarks,
    interactions: MutableInteractionSource,
    shape: Shape = RectangleShape
): Modifier {
    val hovered by interactions.collectIsHoveredAsState()
    val focused by interactions.collectIsFocusedAsState()
    val keyboard = LocalInputModality.current.keyboard
    val colors = Tracklet.colors
    val fill = when {
        marks.selected -> colors.rowSelected
        hovered && !keyboard -> colors.rowHover
        else -> null
    }
    var marked = this
    if (marks.selected) marked = marked.semantics { selected = true }
    if (fill != null) marked = marked.background(fill, shape)
    if (marks.cursor) marked = marked.drawBehind { cursorBar(colors.accent) }
    if (focused) marked = marked.border(2.dp, colors.borderFocus, shape)
    return marked
}

/** The cursor's bar: 2 wide at the row's start, short of its top and bottom by 10. */
private fun DrawScope.cursorBar(color: Color) {
    val width = 2.dp.toPx()
    val inset = 10.dp.toPx()
    val left = if (layoutDirection == LayoutDirection.Ltr) 0f else size.width - width
    drawRoundRect(
        color,
        topLeft = Offset(left, inset),
        size = Size(width, (size.height - 2 * inset).coerceAtLeast(width)),
        cornerRadius = CornerRadius(width / 2)
    )
}
