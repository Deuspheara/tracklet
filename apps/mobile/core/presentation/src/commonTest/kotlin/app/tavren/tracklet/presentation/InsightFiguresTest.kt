package app.tavren.tracklet.presentation

import app.tavren.tracklet.model.InsightBar
import app.tavren.tracklet.model.InsightMeasure
import app.tavren.tracklet.model.InsightPeriod
import app.tavren.tracklet.model.TrendUnit
import kotlin.test.Test
import kotlin.test.assertEquals

class InsightFiguresTest {
    private fun bar(value: Double) = InsightBar("k", "n", value, 1, emptyList())

    @Test
    fun wholeFiguresHaveNoDecimalAndOthersOne() {
        assertEquals("12", figure(12.0, InsightMeasure.Count))
        assertEquals("3.5 d", figure(3.5, InsightMeasure.LeadTime))
        assertEquals("8 pts", figure(8.0, InsightMeasure.Estimate))
        assertEquals("0 d", figure(0.0, InsightMeasure.CycleTime))
    }

    @Test
    fun sharesAreWholePercents() {
        assertEquals("33%", share(1, 3))
        assertEquals("", share(0, 0))
    }

    @Test
    fun daysCountedFromTheEpochAreNamedByTheirDate() {
        assertEquals("Jan 1", periodName(InsightPeriod(0, 0, 0), TrendUnit.Day))
        // 2024-02-29 is the 19782nd day, a leap day.
        assertEquals("Feb 29", periodName(InsightPeriod(19_782, 0, 0), TrendUnit.Week))
        assertEquals("Mar", periodName(InsightPeriod(19_783, 0, 0), TrendUnit.Month))
        assertEquals(Triple(1969, 12, 31), civil(-1))
    }

    @Test
    fun barsAreAsWideAsTheirShareOfTheGreatest() {
        assertEquals(listOf(1f, 0.5f, 0f), barFractions(listOf(bar(4.0), bar(2.0), bar(0.0))))
        assertEquals(listOf(0f), barFractions(listOf(bar(0.0))))
        assertEquals(emptyList(), barFractions(emptyList()))
    }
}
