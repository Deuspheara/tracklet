package app.tavren.tracklet.feature.compose

import app.tavren.tracklet.data.Announcement
import app.tavren.tracklet.data.Announcements
import app.tavren.tracklet.data.DirectoryRepository
import app.tavren.tracklet.data.Drafts
import app.tavren.tracklet.data.IssueList
import app.tavren.tracklet.data.IssueRepository
import app.tavren.tracklet.data.LinkInbox
import app.tavren.tracklet.data.Shares
import app.tavren.tracklet.model.AppLink
import app.tavren.tracklet.model.Directory
import app.tavren.tracklet.model.Failure
import app.tavren.tracklet.model.Issue
import app.tavren.tracklet.model.IssueDetail
import app.tavren.tracklet.model.IssueEdit
import app.tavren.tracklet.model.IssueQuery
import app.tavren.tracklet.model.Line
import app.tavren.tracklet.model.LineKind
import app.tavren.tracklet.model.ListChoice
import app.tavren.tracklet.model.NewIssue
import app.tavren.tracklet.model.Person
import app.tavren.tracklet.model.SharedContent
import app.tavren.tracklet.model.SharedFile
import app.tavren.tracklet.model.StateKind
import app.tavren.tracklet.model.Team
import app.tavren.tracklet.model.WorkflowState
import kotlin.test.AfterTest
import kotlin.test.BeforeTest
import kotlin.test.Test
import kotlin.test.assertEquals
import kotlin.test.assertIs
import kotlin.test.assertTrue
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.ExperimentalCoroutinesApi
import kotlinx.coroutines.flow.Flow
import kotlinx.coroutines.flow.MutableStateFlow
import kotlinx.coroutines.launch
import kotlinx.coroutines.test.TestScope
import kotlinx.coroutines.test.UnconfinedTestDispatcher
import kotlinx.coroutines.test.resetMain
import kotlinx.coroutines.test.runTest
import kotlinx.coroutines.test.setMain
import kotlinx.serialization.KSerializer
import kotlinx.serialization.json.Json

private val names = Directory(
    "w",
    "Demo",
    "me",
    listOf(
        Team("team", "ENG", "Engineering", listOf("me"), listOf(WorkflowState("todo", "Todo", StateKind.Todo)))
    ),
    emptyList()
)

private object Names : DirectoryRepository {
    override val directory = MutableStateFlow<Directory?>(names)

    override suspend fun refresh(force: Boolean) = Unit
}

private class MemoryDrafts : Drafts {
    val kept = mutableMapOf<String, String>()
    val files = mutableMapOf<String, ByteArray>()

    override suspend fun <T> read(name: String, shape: KSerializer<T>): T? =
        kept[name]?.let { Json.decodeFromString(shape, it) }

    override suspend fun <T> keep(name: String, shape: KSerializer<T>, draft: T?) {
        if (draft == null) kept.remove(name) else kept[name] = Json.encodeToString(shape, draft)
    }

    override suspend fun keepFile(id: String, bytes: ByteArray) {
        files[id] = bytes
    }

    override suspend fun file(id: String) = files[id]

    override suspend fun dropFile(id: String) {
        files -= id
    }
}

private class Filed : IssueRepository {
    val created = mutableListOf<NewIssue>()
    val attached = mutableListOf<Pair<String, String>>()

    override suspend fun create(draft: NewIssue): String {
        created += draft
        return draft.id
    }

    override suspend fun attach(issueId: String, filename: String, bytes: ByteArray) {
        attached += issueId to filename
    }

    override fun list(query: IssueQuery): Flow<IssueList> = error("not used")
    override fun choice(list: String, usual: ListChoice): Flow<ListChoice> = error("not used")
    override fun known(ids: List<String>): Flow<Map<String, Issue>> = error("not used")
    override suspend fun choose(list: String, choice: ListChoice) = error("not used")
    override suspend fun refresh(query: IssueQuery, force: Boolean) = error("not used")
    override suspend fun loadMore(query: IssueQuery) = error("not used")
    override fun detail(name: String): Flow<IssueDetail?> = error("not used")
    override suspend fun refreshDetail(name: String, force: Boolean) = error("not used")
    override suspend fun search(words: String): List<Issue> = error("not used")
    override suspend fun searchKept(words: String): List<Issue> = error("not used")
    override suspend fun edit(issueId: String, edit: IssueEdit) = error("not used")
    override suspend fun comment(issueId: String, lines: List<Line>, parentId: String?) = error("not used")
    override suspend fun react(issueId: String, emoji: String, on: Boolean, commentId: String?) = error("not used")
    override suspend fun editComment(issueId: String, commentId: String, lines: List<Line>) = error("not used")
    override suspend fun deleteComment(issueId: String, commentId: String) = error("not used")
    override suspend fun saveDescription(issueId: String, lines: List<Line>, base: String) = error("not used")
}

@OptIn(ExperimentalCoroutinesApi::class)
class NewIssueTest {
    private val dispatcher = UnconfinedTestDispatcher()
    private val issues = Filed()
    private val drafts = MemoryDrafts()
    private val announcements = Announcements()
    private val shares = Shares()
    private val links = LinkInbox()

    @BeforeTest
    fun main() = Dispatchers.setMain(dispatcher)

    @AfterTest
    fun reset() = Dispatchers.resetMain()

    private fun sheet() = NewIssueViewModel(issues, Names, KeptDrafts(drafts, announcements, links, shares))

    private fun test(body: suspend TestScope.(NewIssueViewModel) -> Unit) = runTest(dispatcher) { body(sheet()) }

    private fun NewIssueViewModel.write() {
        on(NewIssueEvent.TitleChanged("A crash"))
        on(NewIssueEvent.DescriptionChanged("- on launch\nask @Grace"))
        on(NewIssueEvent.Mentioned(Person("g", "Grace", "#000000", isAgent = false)))
        on(NewIssueEvent.SubIssueAdded)
        on(NewIssueEvent.SubIssueChanged(0, "Find it"))
        on(NewIssueEvent.SubIssueAdded)
        on(NewIssueEvent.FilePicked("trace.txt", byteArrayOf(1)))
    }

    @Test
    fun aDraftSurvivesTheAppBeingClosed() = test { first ->
        first.write()

        val again = sheet()

        val state = again.state.value
        assertEquals("A crash", state.title)
        assertEquals(listOf("Find it", ""), state.subIssues)
        assertEquals(listOf("trace.txt"), state.files.map { it.name })
        assertEquals(1, drafts.files.size)
    }

    @Test
    fun filingCreatesOneIssueWithItsPartsAndForgetsTheDraft() = test { model ->
        val said = mutableListOf<Announcement>()
        backgroundScope.launch { announcements.all.collect { said += it } }
        model.write()

        model.on(NewIssueEvent.Create)
        model.on(NewIssueEvent.Create)

        val filed = issues.created.single()
        assertEquals(listOf("Find it"), filed.subIssues)
        assertEquals(LineKind.Bullet, filed.lines.first().kind)
        assertEquals("u:g", filed.lines.last().spans.last().mention)
        assertEquals(listOf(filed.id to "trace.txt"), issues.attached)
        assertTrue(drafts.kept.isEmpty() && drafts.files.isEmpty())
        assertTrue(model.state.value.created)
        assertEquals("View", said.single().action)
        said.single().act()
        assertEquals(AppLink.Issue(filed.id), links.link.value)
    }

    @Test
    fun aFileTheServerWouldNotTakeIsRefusedAndTheRestStays() = test { model ->
        model.write()

        model.on(NewIssueEvent.FilePicked("tool.exe", byteArrayOf(1)))

        assertIs<Failure.Refused>(model.state.value.failure)
        assertEquals(listOf("trace.txt"), model.state.value.files.map { it.name })
    }

    @Test
    fun discardingLeavesNothingBehind() = test { model ->
        model.write()

        model.on(NewIssueEvent.Discard)

        assertTrue(!model.state.value.written)
        assertTrue(drafts.kept.isEmpty() && drafts.files.isEmpty())
    }

    @Test
    fun whatWasSharedBeforeTheSheetOpenedStartsTheDraft() = runTest(dispatcher) {
        val files = listOf(SharedFile("shot.png", byteArrayOf(1)))
        shares.receive(SharedContent("A page", "https://a.test", files))

        val model = sheet()

        val state = model.state.value
        assertEquals("A page", state.title)
        assertEquals("https://a.test", state.description)
        assertEquals(listOf("shot.png"), state.files.map { it.name })
        assertEquals(emptyList(), shares.waiting.value)
    }

    @Test
    fun whatIsSharedIntoAWrittenDraftIsAddedToIt() = test { model ->
        model.write()

        shares.receive(SharedContent(text = "It also happens offline."))

        assertEquals("A crash", model.state.value.title)
        assertEquals(
            "- on launch\nask @Grace\nIt also happens offline.",
            model.state.value.description
        )
    }

    @Test
    fun anIssueMadeOfAShareIsFiledLikeAnyOther() = test { model ->
        shares.receive(SharedContent(text = "Fix the crash\nSeen on launch."))

        model.on(NewIssueEvent.Create)

        val filed = issues.created.single()
        assertEquals("Fix the crash", filed.title)
        assertEquals("Seen on launch.", filed.lines.single().text)
    }
}
