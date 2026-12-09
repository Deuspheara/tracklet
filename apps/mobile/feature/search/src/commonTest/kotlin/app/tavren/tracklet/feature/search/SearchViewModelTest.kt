package app.tavren.tracklet.feature.search

import app.tavren.tracklet.data.BrowseRepository
import app.tavren.tracklet.data.DirectoryRepository
import app.tavren.tracklet.data.IssueList
import app.tavren.tracklet.data.IssueRepository
import app.tavren.tracklet.model.Directory
import app.tavren.tracklet.model.Failure
import app.tavren.tracklet.model.Favorite
import app.tavren.tracklet.model.FavoriteKind
import app.tavren.tracklet.model.Issue
import app.tavren.tracklet.model.IssueDetail
import app.tavren.tracklet.model.IssueEdit
import app.tavren.tracklet.model.IssueQuery
import app.tavren.tracklet.model.Line
import app.tavren.tracklet.model.ListChoice
import app.tavren.tracklet.model.NewIssue
import app.tavren.tracklet.model.NewProject
import app.tavren.tracklet.model.Priority
import app.tavren.tracklet.model.Project
import app.tavren.tracklet.model.ProjectInfo
import app.tavren.tracklet.model.ProjectUpdate
import app.tavren.tracklet.model.SavedView
import app.tavren.tracklet.model.TrackletException
import app.tavren.tracklet.model.ViewDraft
import kotlin.test.AfterTest
import kotlin.test.BeforeTest
import kotlin.test.Test
import kotlin.test.assertEquals
import kotlinx.coroutines.CompletableDeferred
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.ExperimentalCoroutinesApi
import kotlinx.coroutines.flow.Flow
import kotlinx.coroutines.flow.MutableStateFlow
import kotlinx.coroutines.flow.launchIn
import kotlinx.coroutines.test.StandardTestDispatcher
import kotlinx.coroutines.test.TestScope
import kotlinx.coroutines.test.advanceTimeBy
import kotlinx.coroutines.test.advanceUntilIdle
import kotlinx.coroutines.test.resetMain
import kotlinx.coroutines.test.runCurrent
import kotlinx.coroutines.test.runTest
import kotlinx.coroutines.test.setMain

private fun issue(id: String) = Issue(id, "ENG-$id", "Issue $id", "team", "todo", Priority.None)

@OptIn(ExperimentalCoroutinesApi::class)
class SearchViewModelTest {
    private val dispatcher = StandardTestDispatcher()
    private val issues = FakeIssues()
    private val browse = FakeBrowse()

    @BeforeTest
    fun main() = Dispatchers.setMain(dispatcher)

    @AfterTest
    fun reset() = Dispatchers.resetMain()

    private fun test(body: suspend TestScope.(SearchViewModel) -> Unit) = runTest(dispatcher) {
        val directory = object : DirectoryRepository {
            override val directory = MutableStateFlow<Directory?>(names)
            override suspend fun refresh(force: Boolean) = Unit
        }
        val model = SearchViewModel(issues, directory, browse)
        model.state.launchIn(backgroundScope)
        body(model)
    }

    @Test
    fun theServerIsAskedOnceTypingPauses() = test { model ->
        listOf("e", "en", "eng").forEach {
            model.type(it)
            advanceTimeBy(PAUSE / 2)
        }
        advanceUntilIdle()

        assertEquals(listOf("eng"), issues.asked)
        assertEquals(listOf("server"), model.found())
    }

    @Test
    fun atMostOneRequestIsUnderWay() = test { model ->
        issues.gate = CompletableDeferred()

        model.type("a")
        advanceTimeBy(PAUSE * 2)
        model.type("ab")
        advanceTimeBy(PAUSE * 2)
        model.type("abc")
        advanceTimeBy(PAUSE * 2)

        assertEquals(listOf("a", "ab", "abc"), issues.asked)
        assertEquals(1, issues.underWay)
        issues.gate?.complete(Unit)
        advanceUntilIdle()
        assertEquals(0, issues.underWay)
    }

    @Test
    fun otherThingsAreFoundByNameWithoutAskingForIssues() = test { model ->
        model.look(SearchType.Projects)
        model.type("atl")
        advanceUntilIdle()

        assertEquals(listOf("p"), model.found())
        assertEquals(emptyList(), issues.asked)
        assertEquals(false, model.state.value.searching)

        // Back among everything, the issues are asked for.
        model.look(SearchType.All)
        advanceUntilIdle()
        assertEquals(listOf("p", "server"), model.found())
        assertEquals(listOf("atl"), issues.asked)
    }

    @Test
    fun whatWasOpenedLatelyShowsBeforeAnythingIsTyped() = test { model ->
        issues.kept = mapOf("seen" to issue("seen"))
        browse.recent.value = listOf(
            Favorite(FavoriteKind.Project, "p", "An old name"),
            Favorite(FavoriteKind.Issue, "seen", "Old title")
        )
        advanceUntilIdle()

        assertEquals(listOf("Atlas", "ENG-seen: Issue seen"), model.state.value.hits.map { it.target.name })

        model.look(SearchType.Issues)
        advanceUntilIdle()
        assertEquals(listOf("seen"), model.found())
    }

    @Test
    fun whatThePhoneKeepsShowsAtOnceAndStaysWithoutANetwork() = test { model ->
        issues.failure = Failure.Unreachable

        model.type("eng")
        runCurrent()
        assertEquals(listOf("kept"), model.found())

        advanceUntilIdle()
        assertEquals(listOf("kept"), model.found())
        assertEquals(Failure.Unreachable, model.state.value.failure)
    }

    @Test
    fun anEmptiedFieldListsNothing() = test { model ->
        model.type("eng")
        advanceUntilIdle()

        model.type("")
        advanceUntilIdle()

        assertEquals(emptyList(), model.found())
    }
}

private fun SearchViewModel.found() = state.value.hits.map { it.target.id }

private val names = Directory(
    "w",
    "Demo",
    "me",
    emptyList(),
    emptyList(),
    projects = listOf(Project("p", "Atlas", "#4cb782"))
)

private class FakeBrowse : BrowseRepository {
    override suspend fun createProject(project: NewProject): String = error("not used")
    override val projects = MutableStateFlow<List<ProjectInfo>?>(null)
    override val views = MutableStateFlow<List<SavedView>?>(null)
    override val favorites = MutableStateFlow(emptyList<Favorite>())
    override val recent = MutableStateFlow(emptyList<Favorite>())
    override val pinned = MutableStateFlow<String?>(null)

    override suspend fun refreshViews(force: Boolean) = Unit

    override suspend fun saveView(view: ViewDraft) = Unit

    override suspend fun deleteView(viewId: String) = Unit
    override fun updates(projectId: String): Flow<List<ProjectUpdate>?> = error("not used")
    override suspend fun refreshProjects(force: Boolean) = error("not used")
    override suspend fun refreshUpdates(projectId: String, force: Boolean) = error("not used")
    override suspend fun refreshFavorites(force: Boolean) = Unit
    override suspend fun toggleFavorite(favorite: Favorite) = error("not used")
    override suspend fun viewed(target: Favorite) = error("not used")
    override suspend fun pin(projectId: String?) = error("not used")
}

private class FakeIssues : IssueRepository {
    val asked = mutableListOf<String>()
    var failure: Failure? = null
    var gate: CompletableDeferred<Unit>? = null
    var underWay = 0
    var kept = mapOf<String, Issue>()

    override suspend fun search(words: String): List<Issue> {
        asked += words
        underWay += 1
        try {
            gate?.await()
        } finally {
            underWay -= 1
        }
        failure?.let { throw TrackletException(it) }
        return listOf(issue("server"))
    }

    override suspend fun searchKept(words: String) = listOf(issue("kept"))

    override fun known(ids: List<String>): Flow<Map<String, Issue>> = MutableStateFlow(kept.filterKeys { it in ids })

    override fun list(query: IssueQuery): Flow<IssueList> = error("not used")
    override fun choice(list: String, usual: ListChoice): Flow<ListChoice> = error("not used")
    override suspend fun choose(list: String, choice: ListChoice) = error("not used")
    override suspend fun refresh(query: IssueQuery, force: Boolean) = error("not used")
    override suspend fun loadMore(query: IssueQuery) = error("not used")
    override fun detail(name: String): Flow<IssueDetail?> = error("not used")
    override suspend fun refreshDetail(name: String, force: Boolean) = error("not used")
    override suspend fun edit(issueId: String, edit: IssueEdit) = error("not used")
    override suspend fun comment(issueId: String, lines: List<Line>, parentId: String?) = error("not used")
    override suspend fun react(issueId: String, emoji: String, on: Boolean, commentId: String?) = error("not used")
    override suspend fun create(draft: NewIssue): String = error("not used")
    override suspend fun attach(issueId: String, filename: String, bytes: ByteArray) = error("not used")
    override suspend fun editComment(issueId: String, commentId: String, lines: List<Line>) = error("not used")
    override suspend fun deleteComment(issueId: String, commentId: String) = error("not used")
    override suspend fun saveDescription(issueId: String, lines: List<Line>, base: String) = error("not used")
}
