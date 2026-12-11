package app.tavren.tracklet.presentation

import app.tavren.tracklet.model.CycleSummary
import app.tavren.tracklet.model.Progress
import kotlin.test.Test
import kotlin.test.assertEquals
import kotlin.test.assertNull

class NewCyclesTest {
    private val cycles = listOf(
        CycleSummary("a", "t", 3, "", "", 100, 113, Progress(0, 0), 0, Progress(0, 0))
    )

    @Test
    fun aNewCycleFollowsTheTeamsLast() {
        assertEquals(114, nextCycleStart(cycles, "t", today = 105))
        assertEquals(200, nextCycleStart(cycles, "t", today = 200))
        assertEquals(105, nextCycleStart(cycles, "other", today = 105))
        assertEquals(4, nextCycleNumber(cycles, "t"))
        assertEquals(1, nextCycleNumber(cycles, "other"))
        assertEquals(127, cycleEnd(114, weeks = 2))
    }

    @Test
    fun daysThatRunIntoACycleOfTheTeamAreSaid() {
        assertEquals("a", overlappedCycle(cycles, "t", 113, 126)?.id)
        assertNull(overlappedCycle(cycles, "t", 114, 127))
        assertNull(overlappedCycle(cycles, "other", 100, 113))
    }

    @Test
    fun aChangedCycleKeepsItsLastDayUnlessItsStartOrLengthChanged() {
        val short = cycles.first().copy(endsOn = 109)
        assertEquals(1, cycleWeeks(short.copy(endsOn = 100)))
        assertEquals(1, cycleWeeks(short))
        assertEquals(2, cycleWeeks(cycles.first()))
        assertEquals(109, editedCycleEnd(short, startsOn = 100, weeks = 1))
        assertEquals(113, editedCycleEnd(short, startsOn = 100, weeks = 2))
        assertEquals(108, editedCycleEnd(short, startsOn = 102, weeks = 1))
        assertNull(overlappedCycle(cycles, "t", 100, 113, except = "a"))
    }
}
