package app.tavren.tracklet.presentation.selection

import kotlin.test.Test
import kotlin.test.assertEquals
import kotlin.test.assertFalse
import kotlin.test.assertTrue

class ListSelectionTest {
    private val order = listOf("a", "b", "c", "d")

    @Test
    fun rangesRunEitherWayAndSurviveAMissingAnchor() {
        // As the desktop's own test of `range_of`.
        assertEquals(listOf("b", "c"), rangeOf(order, "b", "c"))
        assertEquals(order, rangeOf(order, "d", "a"))
        assertEquals(listOf("c"), rangeOf(order, "gone", "c"))
        assertEquals(emptyList(), rangeOf(order, "a", "gone"))
    }

    @Test
    fun aPlainClickOnlyMovesTheAnchor() {
        val result = ListSelection(setOf("a")).click("c", shift = false, primary = false, order = order)
        assertFalse(result.selecting)
        assertEquals(setOf("a"), result.selection.selected)
        assertEquals("c", result.selection.anchor)
    }

    @Test
    fun shiftClickDrawsARangeFromTheAnchorAndRedrawsIt() {
        val first = ListSelection().click("b", false, false, order).selection
        val range = first.click("d", shift = true, primary = false, order = order).selection
        assertEquals(setOf("b", "c", "d"), range.selected)
        // A second Shift-click replaces the range, keeping the anchor.
        assertEquals(setOf("a", "b"), range.click("a", true, false, order).selection.selected)
    }

    @Test
    fun theMainModifierTogglesAndKeepsTheRest() {
        val two = ListSelection().click("a", false, true, order).selection.click("c", false, true, order).selection
        assertEquals(setOf("a", "c"), two.selected)
        assertEquals(setOf("c"), two.click("a", false, true, order).selection.selected)
        // A range after a toggle keeps what was toggled before it.
        assertEquals(setOf("a", "c", "d"), two.click("d", true, false, order).selection.selected)
    }

    @Test
    fun shiftArrowsGrowAndShrinkFromTheCursor() {
        var state = Extended(ListSelection(), "b")
        state = state.selection.extend(state.cursor, 1, order)
        assertEquals(setOf("b", "c"), state.selection.selected)
        assertEquals("c", state.cursor)
        state = state.selection.extend(state.cursor, 1, order)
        state = state.selection.extend(state.cursor, -1, order)
        assertEquals(setOf("b", "c"), state.selection.selected)
        // Held at the end of the list.
        state = state.selection.extend("d", 1, order)
        assertEquals("d", state.cursor)
    }

    @Test
    fun selectAllAndClear() {
        assertEquals(order.toSet(), ListSelection().selectAll(order).selected)
        assertTrue(ListSelection().selectAll(order).cleared().isEmpty)
    }

    @Test
    fun anActionReachesTheSelectionOnlyFromInsideIt() {
        val selection = ListSelection(setOf("c", "a"))
        assertEquals(listOf("a", "c"), selection.targets("c", order))
        assertEquals(listOf("b"), selection.targets("b", order))
    }

    @Test
    fun issuesNoLongerShownLeaveTheSelection() {
        val kept = ListSelection(setOf("a", "b"), anchor = "b", base = setOf("a")).within(listOf("a", "c"))
        assertEquals(ListSelection(setOf("a"), null, setOf("a")), kept)
    }

    @Test
    fun theCursorStopsAtTheEnds() {
        assertEquals("a", moveCursor(order, "a", -1))
        assertEquals("d", moveCursor(order, "c", 5))
        assertEquals("a", moveCursor(order, null, 1))
    }
}
