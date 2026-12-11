package app.tavren.tracklet.feature.issues.project

import app.tavren.tracklet.data.Announcements
import app.tavren.tracklet.data.ProjectsRepository
import app.tavren.tracklet.feature.issues.FakeActions
import app.tavren.tracklet.feature.issues.FakeBrowse
import app.tavren.tracklet.feature.issues.FakeDirectory
import app.tavren.tracklet.feature.issues.FakeIssues
import app.tavren.tracklet.feature.issues.FakeSession
import app.tavren.tracklet.feature.issues.list.ListSources
import app.tavren.tracklet.model.Failure
import app.tavren.tracklet.model.Health
import app.tavren.tracklet.model.ProjectInfo
import app.tavren.tracklet.model.ProjectStatus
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

private class FakeProjects : ProjectsRepository {
    var failure: Failure? = null
    val done = mutableListOf<String>()

    private fun ask(what: String) {
        failure?.let { throw TrackletException(it) }
        done += what
    }

    override suspend fun postUpdate(projectId: String, health: Health, body: String, at: Long) =
        ask("update $projectId $health $body")

    override suspend fun setStatus(projectId: String, status: ProjectStatus) = ask("status $projectId $status")

    override suspend fun setLead(projectId: String, personId: String?) = ask("lead $projectId $personId")

    override suspend fun setDates(projectId: String, startOn: Long?, targetOn: Long?) =
        ask("dates $projectId $startOn $targetOn")
}

@OptIn(ExperimentalCoroutinesApi::class)
class ProjectViewModelTest {
    private val dispatcher = UnconfinedTestDispatcher()
    private val fake = FakeProjects()
    private val browse = FakeBrowse()

    @BeforeTest
    fun main() = Dispatchers.setMain(dispatcher)

    @AfterTest
    fun reset() = Dispatchers.resetMain()

    private fun test(body: suspend TestScope.(ProjectViewModel) -> Unit) = runTest(dispatcher) {
        browse.projects.value = listOf(
            ProjectInfo("p", "Atlas", "", ProjectStatus.Planned, startOn = 10, targetOn = 20)
        )
        val announcements = Announcements()
        val sources =
            ListSources(FakeIssues(), FakeDirectory(), FakeSession(), browse, FakeActions(), announcements)
        val model = ProjectViewModel("p", sources, announcements, fake)
        model.state.launchIn(backgroundScope)
        body(model)
    }

    @Test
    fun anUpdateIsPostedAndTheFormCloses() = test { model ->
        model.writing(true)
        model.postUpdate(Health.AtRisk, "  ")
        assertEquals(emptyList(), fake.done)
        model.postUpdate(Health.AtRisk, " Slipping ")
        assertEquals(listOf("update p AtRisk Slipping"), fake.done)
        assertEquals(false, model.state.value.writing)
    }

    @Test
    fun anUpdateThatFailsKeepsTheFormOpen() = test { model ->
        fake.failure = Failure.Unreachable
        model.writing(true)
        model.postUpdate(Health.OnTrack, "Fine")
        assertEquals(true, model.state.value.writing)
        assertEquals(false, model.state.value.saving)
        assertEquals(Failure.Unreachable, model.state.value.postFailure)
    }

    @Test
    fun statusLeadAndDatesAreSent() = test { model ->
        model.setStatus(ProjectStatus.Completed)
        model.setLead(null)
        model.setTarget(25)
        model.setStart(null)
        assertEquals(
            listOf("status p Completed", "lead p null", "dates p 10 25", "dates p null 20"),
            fake.done
        )
    }

    @Test
    fun aTargetBeforeTheStartIsNotSent() = test { model ->
        model.setTarget(5)
        model.setStart(30)
        assertEquals(emptyList(), fake.done)
    }
}
