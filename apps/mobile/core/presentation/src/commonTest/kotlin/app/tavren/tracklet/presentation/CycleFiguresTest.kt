package app.tavren.tracklet.presentation

import app.tavren.tracklet.model.CycleSummary
import app.tavren.tracklet.model.InsightPeriod
import app.tavren.tracklet.model.Progress
import app.tavren.tracklet.model.ProgressDay
import app.tavren.tracklet.model.TrendUnit
import kotlin.test.Test
import kotlin.test.assertEquals
import kotlin.test.assertNull

class CycleFiguresTest {
    private fun cycle(id: String, from: Long, to: Long, done: Int = 0, total: Int = 0) = CycleSummary(
        id, "t", id.toInt(), "", "", from, to, Progress(done, total), 0, Progress()
    )

    @Test
    fun theServersDaysMakeTheThreeLines() {
        val c = cycle("1", 100, 103, total = 5)
        val series = progressSeries(c, listOf(ProgressDay(100, 4, 1, 0), ProgressDay(101, 5, 3, 1)), 101)

        assertEquals(listOf(4, 5, 5, 5), series?.scope)
        assertEquals(listOf(1, 3), series?.started)
        assertEquals(listOf(0, 1), series?.completed)
        assertEquals(1, series?.today)
        assertNull(progressSeries(c, emptyList(), 90))
    }

    @Test
    fun cyclesAreSortedByWhereTheyStand() {
        val sections = cycleSections(
            listOf(cycle("1", 1, 14), cycle("2", 15, 28), cycle("3", 29, 42), cycle("4", 43, 56)),
            today = 20
        )
        assertEquals(listOf(CyclePhase.Current, CyclePhase.Upcoming, CyclePhase.Past), sections.map { it.phase })
        assertEquals(listOf("2"), sections[0].cycles.map { it.id })
        assertEquals(listOf("3", "4"), sections[1].cycles.map { it.id })
        assertEquals(listOf("1"), sections[2].cycles.map { it.id })
    }

    @Test
    fun emptyPhasesAreLeftOut() {
        assertEquals(listOf(CyclePhase.Past), cycleSections(listOf(cycle("1", 1, 14)), today = 30).map { it.phase })
    }

    @Test
    fun timingSaysWhereTheCycleIs() {
        assertEquals("Day 8 of 14", cycle("1", 10, 23).timing(today = 17))
        assertEquals("Starts in 1 day", cycle("1", 10, 23).timing(today = 9))
        assertEquals("Starts in 3 days", cycle("1", 10, 23).timing(today = 7))
        assertEquals("Ended", cycle("1", 10, 23).timing(today = 24))
        assertEquals(7, cycle("1", 10, 23).daysLeft(today = 17))
        assertEquals(0, cycle("1", 10, 23).daysLeft(today = 30))
    }

    @Test
    fun percentIsOfTheScope() {
        assertEquals(33, cycle("1", 1, 2, done = 1, total = 3).percentDone())
        assertEquals(0, cycle("1", 1, 2).percentDone())
    }

    @Test
    fun theScopeGrowsAsIssuesAreMadeAndTheFinishedCountStopsAtToday() {
        val c = cycle("1", 100, 109, done = 3, total = 6)
        val series = scopeSeries(
            c,
            listOf(InsightPeriod(100, 4, 0), InsightPeriod(102, 1, 1), InsightPeriod(104, 1, 2)),
            TrendUnit.Day,
            today = 105
        )
        assertEquals(listOf(4, 4, 5, 5, 6, 6, 6, 6, 6, 6), series.scope)
        assertEquals(listOf(0, 0, 1, 1, 3, 3), series.completed)
        assertEquals(5, series.today)
    }

    @Test
    fun issuesMadeBeforeTheWindowAreInTheScopeFromTheFirstDay() {
        val series = scopeSeries(cycle("1", 100, 103, total = 5), listOf(InsightPeriod(102, 2, 0)), TrendUnit.Day, 103)
        assertEquals(listOf(3, 3, 5, 5), series.scope)
        assertEquals(listOf(0, 0, 0, 0), series.completed)
    }

    @Test
    fun beforeAndAfterTheCycleThereIsNoToday() {
        val c = cycle("1", 100, 103)
        assertNull(scopeSeries(c, emptyList(), TrendUnit.Day, 90).today)
        assertNull(scopeSeries(c, emptyList(), TrendUnit.Day, 120).today)
    }
}
