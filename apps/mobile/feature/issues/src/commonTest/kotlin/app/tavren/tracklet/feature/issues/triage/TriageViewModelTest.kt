package app.tavren.tracklet.feature.issues.triage

import app.tavren.tracklet.data.Announcements
import app.tavren.tracklet.data.TriageRepository
import app.tavren.tracklet.feature.issues.FakeDirectory
import app.tavren.tracklet.model.Failure
import app.tavren.tracklet.model.TrackletException
import app.tavren.tracklet.model.TriageQueue
import app.tavren.tracklet.model.TriageVerdict
import app.tavren.tracklet.model.WaitingIssue
import kotlin.test.AfterTest
import kotlin.test.BeforeTest
import kotlin.test.Test
import kotlin.test.assertEquals
import kotlin.test.assertNull
import kotlin.test.assertTrue
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.ExperimentalCoroutinesApi
import kotlinx.coroutines.flow.launchIn
import kotlinx.coroutines.test.TestScope
import kotlinx.coroutines.test.UnconfinedTestDispatcher
import kotlinx.coroutines.test.resetMain
import kotlinx.coroutines.test.runTest
import kotlinx.coroutines.test.setMain

private fun waiting(id: String, priority: Int = 2) = WaitingIssue(id, "ENG-$id", "Issue $id", priority, "s", null)

private class FakeTriage : TriageRepository {
    var queue = TriageQueue(true, false, 0, listOf(waiting("1"), waiting("2", priority = 0)))
    var failure: Failure? = null
    val decided = mutableListOf<Pair<String, TriageVerdict>>()
    val asked = mutableListOf<Pair<String, Boolean>>()

    override suspend fun queue(team: String, snoozedToo: Boolean): TriageQueue {
        asked += team to snoozedToo
        failure?.let { throw TrackletException(it) }
        return queue
    }

    override suspend fun decide(issueId: String, verdict: TriageVerdict) {
        failure?.let { throw TrackletException(it) }
        decided += issueId to verdict
        queue = queue.copy(waiting = queue.waiting.filterNot { it.id == issueId })
    }
}

@OptIn(ExperimentalCoroutinesApi::class)
class TriageViewModelTest {
    private val dispatcher = UnconfinedTestDispatcher()
    private val triage = FakeTriage()

    @BeforeTest
    fun main() = Dispatchers.setMain(dispatcher)

    @AfterTest
    fun reset() = Dispatchers.resetMain()

    private fun test(body: suspend TestScope.(TriageViewModel) -> Unit) = runTest(dispatcher) {
        val model = TriageViewModel(triage, FakeDirectory(), Announcements())
        model.state.launchIn(backgroundScope)
        body(model)
    }

    @Test
    fun theFirstTeamsQueueIsShown() = test { model ->
        assertEquals("team", model.state.value.team)
        assertEquals(listOf("1", "2"), model.state.value.queue?.waiting?.map { it.id })
        assertEquals(false, model.state.value.loading)
    }

    @Test
    fun acceptingTakesTheIssueOutOfTheQueue() = test { model ->
        model.decide("1", TriageVerdict.Accept)
        assertEquals(listOf<Pair<String, TriageVerdict>>("1" to TriageVerdict.Accept), triage.decided)
        assertEquals(listOf("2"), model.state.value.queue?.waiting?.map { it.id })
    }

    @Test
    fun anIssueWithoutAPriorityStaysWhereAPriorityIsRequired() = test { model ->
        triage.queue = triage.queue.copy(requirePriority = true)
        model.refresh()
        model.decide("2", TriageVerdict.Decline)
        assertTrue(triage.decided.isEmpty())
        model.decide("2", TriageVerdict.Snooze(3))
        assertEquals(1, triage.decided.size)
    }

    @Test
    fun showingTheOnesPutOffAsksAgain() = test { model ->
        model.showSnoozed(true)
        assertEquals("team" to true, triage.asked.last())
    }

    @Test
    fun aFailureIsKeptForTheScreen() = test { model ->
        triage.failure = Failure.Refused("No")
        model.refresh()
        assertEquals(Failure.Refused("No"), model.state.value.failure)
        triage.failure = null
        model.refresh()
        assertNull(model.state.value.failure)
    }
}
