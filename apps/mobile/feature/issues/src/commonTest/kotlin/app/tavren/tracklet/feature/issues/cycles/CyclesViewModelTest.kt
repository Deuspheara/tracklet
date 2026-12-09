package app.tavren.tracklet.feature.issues.cycles

import app.tavren.tracklet.data.Announcements
import app.tavren.tracklet.data.CyclesRepository
import app.tavren.tracklet.feature.issues.FakeDirectory
import app.tavren.tracklet.feature.issues.FakeIssues
import app.tavren.tracklet.model.CycleSummary
import app.tavren.tracklet.model.Failure
import app.tavren.tracklet.model.IssueEdit
import app.tavren.tracklet.model.NewCycle
import app.tavren.tracklet.model.Progress
import app.tavren.tracklet.model.ProgressDay
import app.tavren.tracklet.model.RolledOver
import app.tavren.tracklet.model.TrackletException
import app.tavren.tracklet.presentation.CyclePhase
import app.tavren.tracklet.presentation.WallClock
import kotlin.test.AfterTest
import kotlin.test.BeforeTest
import kotlin.test.Test
import kotlin.test.assertEquals
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.ExperimentalCoroutinesApi
import kotlinx.coroutines.flow.launchIn
import kotlinx.coroutines.test.TestScope
import kotlinx.coroutines.test.UnconfinedTestDispatcher
import kotlinx.coroutines.test.resetMain
import kotlinx.coroutines.test.runTest
import kotlinx.coroutines.test.setMain

private class FakeCycles : CyclesRepository {
    override suspend fun create(cycle: NewCycle) = error("not used")

    override suspend fun progress(cycleId: String): List<ProgressDay> = emptyList()

    var all = listOf<CycleSummary>()
    var failure: Failure? = null
    val started = mutableListOf<Pair<String, Long>>()
    val rolled = mutableListOf<String>()
    var asked = 0

    override suspend fun cycles(teamIds: List<String>): List<CycleSummary> {
        asked++
        failure?.let { throw TrackletException(it) }
        return all.filter { it.teamId in teamIds }
    }

    override suspend fun start(cycleId: String, today: Long) {
        failure?.let { throw TrackletException(it) }
        started += cycleId to today
    }

    override suspend fun rollOver(cycleId: String): RolledOver {
        rolled += cycleId
        return RolledOver("next", "Cycle 3", 4)
    }
}

@OptIn(ExperimentalCoroutinesApi::class)
class CyclesViewModelTest {
    private val dispatcher = UnconfinedTestDispatcher()
    private val cycles = FakeCycles()
    private val issues = FakeIssues()
    private val announcements = Announcements()

    // 2026-12-06, a day counted since 1970-01-01.
    private val today = 20_798L

    private fun cycle(number: Int, from: Long, to: Long, team: String = "team") =
        CycleSummary("c$number", team, number, "", "", from, to, Progress(1, 4), 2, Progress())

    @BeforeTest
    fun main() = Dispatchers.setMain(dispatcher)

    @AfterTest
    fun reset() = Dispatchers.resetMain()

    private fun test(body: suspend TestScope.(CyclesViewModel) -> Unit) = runTest(dispatcher) {
        val model = CyclesViewModel(cycles, FakeDirectory(), issues, announcements, WallClock(now = { today * DAY }))
        model.state.launchIn(backgroundScope)
        body(model)
    }

    @Test
    fun theCyclesOfMyTeamsAreSortedByWhereTheyStand() = test { model ->
        cycles.all = listOf(
            cycle(1, today - 20, today - 7),
            cycle(2, today - 3, today + 10),
            cycle(3, today + 11, today + 24),
            cycle(9, today, today + 5, team = "other")
        )
        model.refresh()
        val state = model.state.value
        assertEquals(listOf(CyclePhase.Current, CyclePhase.Upcoming, CyclePhase.Past), state.sections.map { it.phase })
        assertEquals(listOf("c2", "c3", "c1"), state.cycles.map { it.id })
        assertEquals(false, state.loading)
    }

    @Test
    fun aFailureIsKeptUntilTheNextAsk() = test { model ->
        cycles.failure = Failure.Unreachable
        model.refresh()
        assertEquals(Failure.Unreachable, model.state.value.failure)
        cycles.failure = null
        model.refresh()
        assertEquals(null, model.state.value.failure)
    }

    @Test
    fun aCycleIsOpenedAndClosed() = test { model ->
        cycles.all = listOf(cycle(2, today - 3, today + 10))
        model.refresh()
        model.show("c2")
        assertEquals("c2", model.state.value.opened?.id)
        model.show(null)
        assertEquals(null, model.state.value.opened)
    }

    @Test
    fun startingAskedTheServerForTodayAndTheCyclesAgain() = test { model ->
        cycles.all = listOf(cycle(3, today + 5, today + 18))
        model.refresh()
        val before = cycles.asked
        model.start("c3")
        assertEquals(listOf("c3" to today), cycles.started)
        assertEquals(before + 1, cycles.asked)
        assertEquals(false, model.state.value.busy)
    }

    @Test
    fun rollingOverIsTheServersAndTheCyclesAreAskedAgain() = test { model ->
        cycles.all = listOf(cycle(2, today - 3, today + 10))
        model.refresh()
        model.rollOver("c2")
        assertEquals(listOf("c2"), cycles.rolled)
    }

    @Test
    fun anIssueAddedGoesToTheOpenCycle() = test { model ->
        cycles.all = listOf(cycle(2, today - 3, today + 10))
        model.refresh()
        model.show("c2")
        model.add("issue-1")
        assertEquals(listOf<Pair<String, IssueEdit>>("issue-1" to IssueEdit.InCycle("c2")), issues.editsBy)
    }

    private companion object {
        const val DAY = 86_400_000L
    }
}
