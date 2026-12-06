package app.tavren.tracklet.presentation

import app.tavren.tracklet.model.ProjectInfo
import app.tavren.tracklet.model.ProjectStatus
import kotlin.test.Test
import kotlin.test.assertEquals

/** TRK-251: the timeline's arithmetic, as the desktop's. */
class TimelineFiguresTest {
    private fun project(name: String, start: Long?, target: Long?) =
        ProjectInfo("id-$name", name, "", ProjectStatus.Planned, startOn = start, targetOn = target)

    @Test
    fun daysSnapToDaysOrWeeks() {
        assertEquals(2, snapDays(2.4f, false))
        assertEquals(-3, snapDays(-2.6f, false))
        assertEquals(7, snapDays(4f, true))
        assertEquals(0, snapDays(3f, true))
        assertEquals(-7, snapDays(-10f, true))
    }

    @Test
    fun movingShiftsBothEnds() {
        assertEquals(102L to 132L, draggedDates(DragMode.Move, 100, 130, 2))
    }

    @Test
    fun aBarKeepsAtLeastOneDay() {
        assertEquals(129L to 130L, draggedDates(DragMode.ResizeStart, 100, 130, 50))
        assertEquals(100L to 101L, draggedDates(DragMode.ResizeEnd, 100, 130, -50))
        assertEquals(100L to 133L, draggedDates(DragMode.ResizeEnd, 100, 130, 3))
    }

    @Test
    fun onlyTheWideZoomsSnapToWeeks() {
        assertEquals(listOf(false, false, true, true), TimelineZoom.entries.map { it.snapsToWeeks })
    }

    @Test
    fun projectsWithBothDatesAreOrderedByStart() {
        val rows = timelineRows(
            listOf(project("b", 20, 30), project("none", null, null), project("half", 5, null), project("a", 10, 40))
        )
        assertEquals(listOf("a", "b"), rows.dated.map { it.name }.sorted())
        assertEquals(listOf("a", "b"), rows.dated.map { it.name })
        assertEquals(listOf("half", "none"), rows.undated.map { it.name })
    }

    @Test
    fun theSpanTakesInTodayAndTheBars() {
        val rows = timelineRows(listOf(project("a", 100, 140)))
        assertEquals(70L..230L, rows.span(120))
        assertEquals(60L..230L, rows.span(90))
    }

    @Test
    fun monthsAreMarkedOnTheirFirstDay() {
        // 2026-12-01 is day 20_788; 2027-01-01 is day 20_819, 2027-02-01 is day 20_850.
        val marks = monthMarks(20_780L..20_860L)
        assertEquals(listOf("DEC", "JAN", "FEB"), marks.map { it.name })
        assertEquals(listOf(null, 2027, null), marks.map { it.year })
    }

    @Test
    fun durationsAreSaidInWords() {
        assertEquals("6 weeks", project("a", 0, 41).duration())
        assertEquals("3 days", project("a", 0, 2).duration())
        assertEquals("1 day", project("a", 5, 5).duration())
        assertEquals("", project("a", null, null).duration())
    }
}
