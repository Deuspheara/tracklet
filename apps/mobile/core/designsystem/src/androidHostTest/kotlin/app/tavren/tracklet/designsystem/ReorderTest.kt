package app.tavren.tracklet.designsystem

import kotlin.test.Test
import kotlin.test.assertEquals

class ReorderTest {
    @Test
    fun aRowIsPutWhereTheDragLeavesItWithinTheColumn() {
        assertEquals(2, reorderTarget(0, 4, 90f, 44f))
        assertEquals(0, reorderTarget(2, 4, -100f, 44f))
        assertEquals(3, reorderTarget(1, 4, 500f, 44f))
        assertEquals(0, reorderTarget(0, 4, -500f, 44f))
    }

    @Test
    fun aShortPullLeavesItWhereItWas() {
        assertEquals(1, reorderTarget(1, 4, 20f, 44f))
    }
}
