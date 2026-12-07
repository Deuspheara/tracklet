package app.tavren.tracklet.feature.issues.archive

import app.tavren.tracklet.data.Announcements
import app.tavren.tracklet.data.ArchiveRepository
import app.tavren.tracklet.feature.issues.FakeDirectory
import app.tavren.tracklet.model.PutAwayIssue
import app.tavren.tracklet.model.TeamArchive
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

private class FakeArchive : ArchiveRepository {
    var held = TeamArchive(
        30,
        listOf(PutAwayIssue("a", "ENG-1", "Old", 1)),
        listOf(PutAwayIssue("d", "ENG-2", "Gone", 2)),
        emptyList(),
        emptyList()
    )
    val brought = mutableListOf<String>()

    override suspend fun archive(team: String) = held

    override suspend fun unarchive(issueId: String) {
        brought += "unarchive $issueId"
        held = held.copy(issues = held.issues.filterNot { it.id == issueId })
    }

    override suspend fun restore(issueId: String) {
        brought += "restore $issueId"
        held = held.copy(deleted = held.deleted.filterNot { it.id == issueId })
    }
}

@OptIn(ExperimentalCoroutinesApi::class)
class ArchiveViewModelTest {
    private val dispatcher = UnconfinedTestDispatcher()
    private val archive = FakeArchive()

    @BeforeTest
    fun main() = Dispatchers.setMain(dispatcher)

    @AfterTest
    fun reset() = Dispatchers.resetMain()

    private fun test(body: suspend TestScope.(ArchiveViewModel) -> Unit) = runTest(dispatcher) {
        val model = ArchiveViewModel(archive, FakeDirectory(), Announcements())
        model.state.launchIn(backgroundScope)
        body(model)
    }

    @Test
    fun whatTheFirstTeamPutAwayIsShown() = test { model ->
        assertEquals(1, model.state.value.archive?.issues?.size)
        assertEquals(1, model.state.value.archive?.deleted?.size)
    }

    @Test
    fun anArchivedIssueComesBack() = test { model ->
        model.unarchive("a")
        assertEquals(listOf("unarchive a"), archive.brought)
        assertEquals(0, model.state.value.archive?.issues?.size)
    }

    @Test
    fun aDeletedIssueComesBack() = test { model ->
        model.restore("d")
        assertEquals(listOf("restore d"), archive.brought)
        assertEquals(0, model.state.value.archive?.deleted?.size)
    }
}
