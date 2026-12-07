/** Dragging a row of a list onto a group, with a mouse, on a wide window. */
package app.tavren.tracklet.feature.issues.list

import androidx.compose.foundation.lazy.LazyListState
import androidx.compose.runtime.Composable
import androidx.compose.runtime.rememberUpdatedState
import androidx.compose.ui.Modifier
import androidx.compose.ui.input.pointer.AwaitPointerEventScope
import androidx.compose.ui.input.pointer.PointerEvent
import androidx.compose.ui.input.pointer.PointerEventPass
import androidx.compose.ui.input.pointer.PointerEventType
import androidx.compose.ui.input.pointer.PointerInputChange
import androidx.compose.ui.input.pointer.PointerType
import androidx.compose.ui.input.pointer.isAltPressed
import androidx.compose.ui.input.pointer.isCtrlPressed
import androidx.compose.ui.input.pointer.isPrimaryPressed
import androidx.compose.ui.input.pointer.isShiftPressed
import androidx.compose.ui.input.pointer.pointerInput
import androidx.compose.ui.platform.LocalViewConfiguration
import app.tavren.tracklet.presentation.IssueSection
import app.tavren.tracklet.presentation.SECTION_KEY_PREFIX
import app.tavren.tracklet.presentation.groupOfKey

/** The key of the item of the list at `y` (from the top of the list), if one is there. */
private fun LazyListState.keyAt(y: Float): Any? =
    layoutInfo.visibleItemsInfo.firstOrNull { y >= it.offset && y < it.offset + it.size }?.key

/** Where a carried row is: whether it is carried yet, the group and the row it is over, and Alt. */
private class Carry(val rowId: String) {
    var carrying = false
    var over: String? = null
    var onto: String? = null
    var alt = false
}

/** A press of the primary button of a mouse, with no Shift or Control: what picks a row up. */
private fun PointerEvent.picksUp(): Boolean {
    val mouse = changes.firstOrNull()?.type == PointerType.Mouse
    val plain = !keyboardModifiers.isShiftPressed && !keyboardModifiers.isCtrlPressed
    return type == PointerEventType.Press && mouse && plain && buttons.isPrimaryPressed
}

private suspend fun AwaitPointerEventScope.follow(
    press: PointerInputChange,
    rowId: String,
    slop: Float,
    list: LazyListState,
    sections: () -> List<IssueSection>,
    onTarget: (String?) -> Unit
): Carry {
    val carry = Carry(rowId)
    do {
        val event = awaitPointerEvent(PointerEventPass.Initial)
        val change = event.changes.firstOrNull()
        if (change != null) {
            if (!carry.carrying && (change.position - press.position).getDistance() > slop) carry.carrying = true
            if (carry.carrying) {
                change.consume()
                val item = list.keyAt(change.position.y)
                carry.over = groupOfKey(sections(), item)
                carry.onto = (item as? String)?.takeIf { !it.startsWith(SECTION_KEY_PREFIX) && it != rowId }
                carry.alt = event.keyboardModifiers.isAltPressed
                onTarget(carry.over)
            }
        }
    } while (event.changes.any { it.pressed })
    return carry
}

/**
 * A row pulled with the primary button of a mouse, past the slop, is carried: `onTarget` says
 * which group it is over (null when none, and at the end), and letting go over a group other than
 * its own calls `onDrop`, with the row it is over, if it is over one, and whether Alt is held.
 * What was carried is not also clicked. Touch is not taken: it scrolls.
 */
@Composable
internal fun Modifier.dragToGroup(
    list: LazyListState,
    sections: List<IssueSection>,
    onTarget: (String?) -> Unit,
    onDrop: (id: String, group: String, onto: String?, alt: Boolean) -> Unit
): Modifier {
    val latest = rememberUpdatedState(sections)
    val slop = LocalViewConfiguration.current.touchSlop
    return pointerInput(list) {
        awaitPointerEventScope {
            while (true) {
                val down = awaitPointerEvent(PointerEventPass.Initial)
                val press = down.changes.firstOrNull()
                val grabbed = press?.takeIf { down.picksUp() }?.let { list.keyAt(it.position.y) as? String }
                val rowId = grabbed?.takeIf { !it.startsWith(SECTION_KEY_PREFIX) }
                if (press != null && rowId != null) {
                    val carry = follow(press, rowId, slop, list, { latest.value }, onTarget)
                    onTarget(null)
                    val group = carry.over
                    val adopting = carry.alt && carry.onto != null
                    val elsewhere = group != groupOfKey(latest.value, rowId)
                    val drops = carry.carrying && (adopting || elsewhere)
                    if (group != null && drops) onDrop(rowId, group, carry.onto, carry.alt)
                }
            }
        }
    }
}
