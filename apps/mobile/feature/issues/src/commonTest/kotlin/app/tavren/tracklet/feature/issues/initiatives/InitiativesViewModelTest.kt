package app.tavren.tracklet.feature.issues.initiatives

import app.tavren.tracklet.data.Announcements
import app.tavren.tracklet.data.InitiativesRepository
import app.tavren.tracklet.feature.issues.FakeBrowse
import app.tavren.tracklet.feature.issues.FakeDirectory
import app.tavren.tracklet.model.Failure
import app.tavren.tracklet.model.Health
import app.tavren.tracklet.model.Initiative
import app.tavren.tracklet.model.InitiativeStatus
import app.tavren.tracklet.model.NewInitiative
import app.tavren.tracklet.model.TrackletException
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

private class FakeInitiatives : InitiativesRepository {
    override suspend fun create(initiative: NewInitiative, at: Long) = error("not used")
    var all = listOf<Initiative>()
    var failure: Failure? = null
    var asked = 0
    val updates = mutableListOf<Triple<String, Health, String>>()
    val statuses = mutableListOf<Pair<String, InitiativeStatus>>()
    val archived = mutableListOf<String>()

    private fun fail() {
        failure?.let { throw TrackletException(it) }
    }

    override suspend fun initiatives(): List<Initiative> {
        asked++
        fail()
        return all
    }

    override suspend fun postUpdate(initiativeId: String, health: Health, body: String, at: Long) {
        fail()
        updates += Triple(initiativeId, health, body)
    }

    override suspend fun setStatus(initiativeId: String, status: InitiativeStatus) {
        fail()
        statuses += initiativeId to status
    }

    override suspend fun archive(initiativeId: String, at: Long) {
        fail()
        archived += initiativeId
    }
}

@OptIn(ExperimentalCoroutinesApi::class)
class InitiativesViewModelTest {
    private val dispatcher = UnconfinedTestDispatcher()
    private val fake = FakeInitiatives()

    private fun initiative(id: String, status: InitiativeStatus = InitiativeStatus.Active, parent: String? = null) =
        Initiative(id, "Name $id", "", "", status, null, null, parent, emptyList(), emptyList())

    @BeforeTest
    fun main() = Dispatchers.setMain(dispatcher)

    @AfterTest
    fun reset() = Dispatchers.resetMain()

    private fun test(body: suspend TestScope.(InitiativesViewModel) -> Unit) = runTest(dispatcher) {
        val model = InitiativesViewModel(fake, FakeDirectory(), FakeBrowse(), Announcements())
        model.state.launchIn(backgroundScope)
        body(model)
    }

    @Test
    fun theInitiativesAreListedByStatus() = test { model ->
        fake.all = listOf(initiative("a", InitiativeStatus.Completed), initiative("b"), initiative("c"))
        model.refresh()
        val state = model.state.value
        assertEquals(listOf(InitiativeStatus.Active, InitiativeStatus.Completed), state.sections.map { it.status })
        assertEquals(false, state.loading)
    }

    @Test
    fun aFailureIsKeptUntilTheNextAsk() = test { model ->
        fake.failure = Failure.Unreachable
        model.refresh()
        assertEquals(Failure.Unreachable, model.state.value.failure)
        fake.failure = null
        model.refresh()
        assertEquals(null, model.state.value.failure)
    }

    @Test
    fun anInitiativeKnowsItsParentAndChildren() = test { model ->
        fake.all = listOf(initiative("a"), initiative("b", parent = "a"))
        model.refresh()
        model.show("a")
        val state = model.state.value
        assertEquals(listOf("b"), state.children(state.opened!!).map { it.id })
        model.show("b")
        assertEquals("a", model.state.value.let { it.parent(it.opened!!) }?.id)
    }

    @Test
    fun anUpdateIsPostedOnTheOpenInitiativeAndEmptyOnesAreNot() = test { model ->
        fake.all = listOf(initiative("a"))
        model.refresh()
        model.show("a")
        model.writing(true)
        model.postUpdate(Health.AtRisk, "  ")
        assertEquals(emptyList(), fake.updates)
        model.postUpdate(Health.AtRisk, " Slipping ")
        assertEquals(listOf(Triple("a", Health.AtRisk, "Slipping")), fake.updates)
        assertEquals(false, model.state.value.writing)
    }

    @Test
    fun theStatusIsChangedAndTheListAskedAgain() = test { model ->
        fake.all = listOf(initiative("a"))
        model.refresh()
        model.show("a")
        val before = fake.asked
        model.setStatus(InitiativeStatus.Completed)
        assertEquals(listOf("a" to InitiativeStatus.Completed), fake.statuses)
        assertEquals(before + 1, fake.asked)
    }

    @Test
    fun archivingClosesThePage() = test { model ->
        fake.all = listOf(initiative("a"))
        model.refresh()
        model.show("a")
        model.archive()
        assertEquals(listOf("a"), fake.archived)
        assertEquals(null, model.state.value.open)
    }
}
