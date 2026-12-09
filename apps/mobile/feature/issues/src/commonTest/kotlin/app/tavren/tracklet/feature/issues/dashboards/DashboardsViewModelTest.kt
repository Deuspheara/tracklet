package app.tavren.tracklet.feature.issues.dashboards

import app.tavren.tracklet.data.Announcements
import app.tavren.tracklet.data.DashboardsRepository
import app.tavren.tracklet.data.InsightsRepository
import app.tavren.tracklet.feature.issues.FakeBrowse
import app.tavren.tracklet.feature.issues.FakeDirectory
import app.tavren.tracklet.model.DashTile
import app.tavren.tracklet.model.Dashboard
import app.tavren.tracklet.model.Failure
import app.tavren.tracklet.model.Grouping
import app.tavren.tracklet.model.InsightMeasure
import app.tavren.tracklet.model.Insights
import app.tavren.tracklet.model.IssueQuery
import app.tavren.tracklet.model.SavedView
import app.tavren.tracklet.model.TileEdit
import app.tavren.tracklet.model.TileKind
import app.tavren.tracklet.model.TileScope
import app.tavren.tracklet.model.TrackletException
import app.tavren.tracklet.model.TrendUnit
import kotlin.test.AfterTest
import kotlin.test.BeforeTest
import kotlin.test.Test
import kotlin.test.assertEquals
import kotlin.test.assertIs
import kotlin.test.assertNull
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.ExperimentalCoroutinesApi
import kotlinx.coroutines.flow.launchIn
import kotlinx.coroutines.test.TestScope
import kotlinx.coroutines.test.UnconfinedTestDispatcher
import kotlinx.coroutines.test.resetMain
import kotlinx.coroutines.test.runTest
import kotlinx.coroutines.test.setMain

private class FakeDashboards : DashboardsRepository {
    val edits = mutableListOf<TileEdit>()

    override suspend fun editTiles(id: String, edit: TileEdit) {
        edits += edit
    }

    var all = listOf<Dashboard>()
    var failure: Failure? = null
    val made = mutableListOf<String>()
    val renamed = mutableListOf<Pair<String, String>>()
    val deleted = mutableListOf<String>()

    private fun check() = failure?.let { throw TrackletException(it) }

    override suspend fun dashboards(): List<Dashboard> {
        check()
        return all
    }

    override suspend fun create(name: String, at: Long): String {
        check()
        made += name
        all = all + Dashboard("new", name, "me", emptyList())
        return "new"
    }

    override suspend fun rename(id: String, name: String) {
        check()
        renamed += id to name
        all = all.map { if (it.id == id) it.copy(name = name) else it }
    }

    override suspend fun delete(id: String) {
        check()
        deleted += id
        all = all.filterNot { it.id == id }
    }
}

private class FakeInsights : InsightsRepository {
    val asked = mutableListOf<IssueQuery>()
    var failing: IssueQuery? = null

    override suspend fun insights(
        query: IssueQuery,
        measure: InsightMeasure,
        by: Grouping,
        segment: Grouping?
    ): Insights {
        asked += query
        if (query == failing) throw TrackletException(Failure.Unreachable)
        return Insights(asked.size, 1.0, emptyList(), emptyList(), TrendUnit.Week, emptyList())
    }
}

@OptIn(ExperimentalCoroutinesApi::class)
class DashboardsViewModelTest {
    private val dispatcher = UnconfinedTestDispatcher()
    private val dashboards = FakeDashboards()
    private val insights = FakeInsights()
    private val browse = FakeBrowse()

    private fun tile(scope: TileScope = TileScope.All, slice: Grouping? = Grouping.Status) =
        DashTile(TileKind.Columns, scope, InsightMeasure.Count, slice, null)

    @BeforeTest
    fun main() = Dispatchers.setMain(dispatcher)

    @AfterTest
    fun reset() = Dispatchers.resetMain()

    private fun test(body: suspend TestScope.(DashboardsViewModel) -> Unit) = runTest(dispatcher) {
        browse.views.value = listOf(SavedView("v", "Bugs", "me", filter = "{}"))
        val model = DashboardsViewModel(dashboards, insights, browse, Announcements(), FakeDirectory())
        model.state.launchIn(backgroundScope)
        body(model)
    }

    @Test
    fun theDashboardsAreListedByName() = test { model ->
        assertEquals(emptyList(), model.state.value.dashboards)
        assertEquals(false, model.state.value.loading)
    }

    @Test
    fun aFailureIsShownWhenNothingCameYet() = runTest(dispatcher) {
        dashboards.failure = Failure.Unreachable
        val model = DashboardsViewModel(dashboards, insights, browse, Announcements(), FakeDirectory())
        model.state.launchIn(backgroundScope)
        assertEquals(Failure.Unreachable, model.state.value.failure)
    }

    @Test
    fun openingADashboardAsksForEachOfItsCharts() = test { model ->
        dashboards.all = listOf(Dashboard("d", "Team health", "me", listOf(tile(), tile(TileScope.Team("t")))))
        model.refresh()
        model.show("d")
        assertEquals(listOf(IssueQuery(), IssueQuery(team = "t")), insights.asked.takeLast(2))
        assertEquals(2, model.state.value.figures.size)
        assertIs<TileFigures.Ready>(model.state.value.figures[0])
    }

    @Test
    fun aChartOfAViewAsksForTheFilterOfTheView() = test { model ->
        dashboards.all = listOf(Dashboard("d", "Bugs", "me", listOf(tile(TileScope.View("v")))))
        model.refresh()
        model.show("d")
        assertEquals("v", insights.asked.last().saved?.viewId)
    }

    @Test
    fun aChartOfAViewThatIsGoneCannotBeDrawn() = test { model ->
        dashboards.all = listOf(Dashboard("d", "Old", "me", listOf(tile(TileScope.View("gone")))))
        model.refresh()
        model.show("d")
        assertEquals(TileFigures.Unreadable, model.state.value.figures.single())
    }

    @Test
    fun aChartSplitByLabelsCannotBeDrawnYet() = test { model ->
        dashboards.all = listOf(Dashboard("d", "Labels", "me", listOf(tile(slice = null))))
        model.refresh()
        model.show("d")
        assertEquals(TileFigures.Unreadable, model.state.value.figures.single())
        assertEquals(0, insights.asked.size)
    }

    @Test
    fun oneChartFailingLeavesTheOthers() = test { model ->
        insights.failing = IssueQuery(team = "t")
        dashboards.all = listOf(Dashboard("d", "Mixed", "me", listOf(tile(), tile(TileScope.Team("t")))))
        model.refresh()
        model.show("d")
        assertIs<TileFigures.Ready>(model.state.value.figures[0])
        assertIs<TileFigures.Failed>(model.state.value.figures[1])
    }

    @Test
    fun makingADashboardOpensIt() = test { model ->
        model.create("  Roadmap ")
        assertEquals(listOf("Roadmap"), dashboards.made)
        assertEquals("new", model.state.value.open)
    }

    @Test
    fun anEmptyNameMakesNothing() = test { model ->
        model.create("   ")
        assertEquals(emptyList(), dashboards.made)
    }

    @Test
    fun renamingChangesTheOpenDashboard() = test { model ->
        dashboards.all = listOf(Dashboard("d", "Old", "me", emptyList()))
        model.refresh()
        model.show("d")
        model.rename("Fresh")
        assertEquals(listOf("d" to "Fresh"), dashboards.renamed)
        assertEquals("Fresh", model.state.value.opened?.name)
    }

    @Test
    fun deletingClosesTheDashboardAndRemovesIt() = test { model ->
        dashboards.all = listOf(Dashboard("d", "Old", "me", emptyList()))
        model.refresh()
        model.show("d")
        model.delete()
        assertEquals(listOf("d"), dashboards.deleted)
        assertNull(model.state.value.open)
        assertEquals(emptyList(), model.state.value.dashboards)
    }
}
