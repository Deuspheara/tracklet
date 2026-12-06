package app.tavren.tracklet.feature.issues.list

import app.tavren.tracklet.data.InsightsRepository
import app.tavren.tracklet.model.Failure
import app.tavren.tracklet.model.Grouping
import app.tavren.tracklet.model.InsightMeasure
import app.tavren.tracklet.model.Insights
import app.tavren.tracklet.model.IssueQuery
import app.tavren.tracklet.model.TrackletException
import app.tavren.tracklet.model.TrendUnit
import kotlin.test.AfterTest
import kotlin.test.BeforeTest
import kotlin.test.Test
import kotlin.test.assertEquals
import kotlin.test.assertNotNull
import kotlin.test.assertNull
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.ExperimentalCoroutinesApi
import kotlinx.coroutines.test.UnconfinedTestDispatcher
import kotlinx.coroutines.test.resetMain
import kotlinx.coroutines.test.setMain

private data class Asked(val query: IssueQuery, val measure: InsightMeasure, val by: Grouping, val segment: Grouping?)

private class FakeInsights : InsightsRepository {
    val asked = mutableListOf<Asked>()
    var failure: Failure? = null

    override suspend fun insights(
        query: IssueQuery,
        measure: InsightMeasure,
        by: Grouping,
        segment: Grouping?
    ): Insights {
        asked += Asked(query, measure, by, segment)
        failure?.let { throw TrackletException(it) }
        return Insights(asked.size, asked.size.toDouble(), emptyList(), emptyList(), TrendUnit.Week, emptyList())
    }
}

@OptIn(ExperimentalCoroutinesApi::class)
class InsightsViewModelTest {
    private val fake = FakeInsights()
    private val team = IssueQuery(team = "t")

    @BeforeTest
    fun main() = Dispatchers.setMain(UnconfinedTestDispatcher())

    @AfterTest
    fun reset() = Dispatchers.resetMain()

    @Test
    fun theFiguresAreAskedForTheIssuesTheListHolds() {
        val model = InsightsViewModel(fake)
        model.about(team)
        assertEquals(listOf(Asked(team, InsightMeasure.Count, Grouping.Status, null)), fake.asked)
        assertEquals(1, model.state.value.insights?.issues)
        assertEquals(false, model.state.value.loading)
    }

    @Test
    fun theSameListIsNotAskedAgain() {
        val model = InsightsViewModel(fake)
        model.about(team)
        model.about(team)
        model.about(team.copy(team = "other"))
        assertEquals(listOf("t", "other"), fake.asked.map { it.query.team })
    }

    @Test
    fun anotherMeasureOrSplitIsAskedAndAChangeOfTabIsNot() {
        val model = InsightsViewModel(fake)
        model.about(team)
        model.measure(InsightMeasure.Estimate)
        model.splitBy(Grouping.Priority)
        model.tab(InsightsTab.Trend)
        model.measure(InsightMeasure.Estimate)
        assertEquals(
            listOf(
                InsightMeasure.Count to Grouping.Status,
                InsightMeasure.Estimate to Grouping.Status,
                InsightMeasure.Estimate to Grouping.Priority
            ),
            fake.asked.map { it.measure to it.by }
        )
        assertEquals(InsightsTab.Trend, model.state.value.tab)
    }

    @Test
    fun aSegmentIsNeverTheSplitItself() {
        val model = InsightsViewModel(fake)
        model.about(team)
        model.segmentBy(Grouping.Status)
        assertNull(model.state.value.segment)
        model.segmentBy(Grouping.Assignee)
        model.splitBy(Grouping.Assignee)
        assertNull(model.state.value.segment)
        assertEquals(Grouping.Assignee, fake.asked.last().by)
        assertNull(fake.asked.last().segment)
    }

    @Test
    fun durationsAreAskedWithoutSegments() {
        val model = InsightsViewModel(fake)
        model.about(team)
        model.segmentBy(Grouping.Priority)
        model.measure(InsightMeasure.LeadTime)
        assertEquals(Grouping.Priority, fake.asked[1].segment)
        assertNull(fake.asked.last().segment)
    }

    @Test
    fun aFailureIsKeptAndAskedAgainOnRetry() {
        fake.failure = Failure.Unreachable
        val model = InsightsViewModel(fake)
        model.about(team)
        assertEquals(Failure.Unreachable, model.state.value.failure)
        assertNull(model.state.value.insights)
        fake.failure = null
        model.refresh()
        assertNull(model.state.value.failure)
        assertNotNull(model.state.value.insights)
    }
}
