package app.tavren.tracklet.feature.issues.documents

import app.tavren.tracklet.data.Announcements
import app.tavren.tracklet.data.DocumentsRepository
import app.tavren.tracklet.feature.issues.FakeDirectory
import app.tavren.tracklet.model.Description
import app.tavren.tracklet.model.Document
import app.tavren.tracklet.model.DocumentComment
import app.tavren.tracklet.model.DocumentVersion
import app.tavren.tracklet.model.Failure
import app.tavren.tracklet.model.Line
import app.tavren.tracklet.model.LineKind
import app.tavren.tracklet.model.Span
import app.tavren.tracklet.model.TrackletException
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

private data class Saved(val id: String, val title: String?, val lines: List<Line>?, val base: String)

private class FakeDocuments : DocumentsRepository {
    var all = listOf<Document>()
    var failure: Failure? = null

    /** The next saves are refused as a conflict. */
    var conflicting = false
    val made = mutableListOf<String?>()
    val saved = mutableListOf<Saved>()
    val archived = mutableListOf<String>()

    private fun check() = failure?.let { throw TrackletException(it) }

    override suspend fun documents(): List<Document> {
        check()
        return all
    }

    override suspend fun create(teamId: String?, at: Long): String {
        made += teamId
        all = all + Document("new", "", teamId)
        return "new"
    }

    override suspend fun save(id: String, title: String?, lines: List<Line>?, base: String) {
        check()
        if (conflicting) throw TrackletException(Failure.Conflict(Description()))
        saved += Saved(id, title, lines, base)
    }

    var comments = listOf<DocumentComment>()
    var versions = listOf<DocumentVersion>()
    val said = mutableListOf<Triple<String?, String, Long>>()
    val settled = mutableListOf<Pair<String, Long?>>()

    override suspend fun comments(documentId: String): List<DocumentComment> = comments

    override suspend fun comment(
        document: Document,
        parentId: String?,
        quote: String,
        offset: Long,
        body: String,
        at: Long
    ) {
        said += Triple(parentId, body, offset)
        comments =
            comments +
            DocumentComment("c${said.size}", "me", parentId, quote, offset, body, createdAt = said.size.toLong())
    }

    override suspend fun resolve(commentId: String, at: Long?) {
        settled += commentId to at
        comments = comments.map { if (it.id == commentId) it.copy(resolvedAt = at) else it }
    }

    override suspend fun versions(documentId: String): List<DocumentVersion> = versions

    override suspend fun archive(id: String, at: Long) {
        archived += id
        all = all.filterNot { it.id == id }
    }
}

@OptIn(ExperimentalCoroutinesApi::class)
class DocumentsViewModelTest {
    private val dispatcher = UnconfinedTestDispatcher()
    private val documents = FakeDocuments()

    private fun line(words: String) = Line(LineKind.Paragraph, listOf(Span(words)))

    private fun doc(id: String, title: String, team: String? = null, words: String = "Hello") =
        Document(id, title, team, text = Description(listOf(line(words)), "v1"))

    @BeforeTest
    fun main() = Dispatchers.setMain(dispatcher)

    @AfterTest
    fun reset() = Dispatchers.resetMain()

    private fun test(body: suspend TestScope.(DocumentsViewModel) -> Unit) = runTest(dispatcher) {
        val model = DocumentsViewModel(documents, FakeDirectory(), Announcements())
        model.state.launchIn(backgroundScope)
        body(model)
    }

    @Test
    fun aFailureIsShownWhenNothingCameYet() = runTest(dispatcher) {
        documents.failure = Failure.Unreachable
        val model = DocumentsViewModel(documents, FakeDirectory(), Announcements())
        model.state.launchIn(backgroundScope)
        assertEquals(Failure.Unreachable, model.state.value.failure)
    }

    @Test
    fun templatesAreListedAfterTheDocuments() = test { model ->
        documents.all = listOf(doc("a", "A").copy(template = true), doc("b", "B"))
        model.refresh()
        assertEquals(listOf("b", "a"), model.state.value.listed.map { it.id })
    }

    @Test
    fun aTeamFilterNarrowsTheList() = test { model ->
        documents.all = listOf(doc("a", "A", "t1"), doc("b", "B", "t2"))
        model.refresh()
        model.filter("t2")
        assertEquals(listOf("b"), model.state.value.listed.map { it.id })
    }

    @Test
    fun savingSendsOnlyWhatChangedFromTheVersionItStartedFrom() = test { model ->
        documents.all = listOf(doc("a", "Plan"))
        model.refresh()
        model.show("a")
        model.edit()
        model.retitle("Roadmap")
        model.save()
        assertEquals(listOf(Saved("a", "Roadmap", null, "v1")), documents.saved)
        assertNull(model.state.value.edit)
    }

    @Test
    fun savingTheTextSendsItsLines() = test { model ->
        documents.all = listOf(doc("a", "Plan"))
        model.refresh()
        model.show("a")
        model.edit()
        model.type("Hello there")
        model.save()
        val saved = documents.saved.single()
        assertNull(saved.title)
        assertEquals("Hello there", saved.lines?.single()?.spans?.joinToString("") { it.text })
    }

    @Test
    fun anUnchangedEditSendsNothing() = test { model ->
        documents.all = listOf(doc("a", "Plan"))
        model.refresh()
        model.show("a")
        model.edit()
        model.save()
        assertEquals(emptyList(), documents.saved)
        assertNull(model.state.value.edit)
    }

    @Test
    fun aConflictKeepsTheTextAndTakesTheNewVersionAsTheBase() = test { model ->
        documents.all = listOf(doc("a", "Plan"))
        model.refresh()
        model.show("a")
        model.edit()
        model.type("Mine")
        documents.conflicting = true
        documents.all = listOf(doc("a", "Plan", words = "Theirs").let { it.copy(text = it.text.copy(version = "v2")) })
        model.save()
        assertEquals(true, model.state.value.edit?.conflict)
        assertEquals("Mine", model.state.value.edit?.text)
        documents.conflicting = false
        model.save()
        assertEquals("v2", documents.saved.single().base)
        assertNull(model.state.value.edit)
    }

    @Test
    fun makingADocumentOpensItForWriting() = test { model ->
        model.filter("t1")
        model.create()
        assertEquals(listOf<String?>("t1"), documents.made)
        assertEquals("new", model.state.value.open)
        assertTrue(model.state.value.edit != null)
    }

    @Test
    fun archivingClosesTheDocumentAndDropsItFromTheList() = test { model ->
        documents.all = listOf(doc("a", "Plan"))
        model.refresh()
        model.show("a")
        model.archive()
        assertEquals(listOf("a"), documents.archived)
        assertNull(model.state.value.open)
        assertEquals(emptyList(), model.state.value.documents)
    }

    @Test
    fun passagesAreTheLinesWithTheirOffsets() {
        val document = doc("a", "Plan", words = "Hello").let {
            it.copy(text = it.text.copy(lines = listOf(line("Hello"), line(""), line("World"))))
        }
        assertEquals(listOf(Passage("Hello", 0), Passage("World", 7)), document.passages())
    }

    @Test
    fun aCommentOnAPassageIsSentAndTheThreadsAreListed() = test { model ->
        documents.all = listOf(doc("a", "Plan"))
        model.refresh()
        model.show("a")
        model.panel(DocPanel.Comments)
        model.compose(Passage("Hello", 0), null)
        model.send("  Why?  ")
        assertEquals(listOf(Triple<String?, String, Long>(null, "Why?", 0L)), documents.said)
        model.compose(null, "c1")
        model.send("Because")
        val thread = model.state.value.threads.single()
        assertEquals("Why?", thread.root.body)
        assertEquals(listOf("Because"), thread.replies.map { it.body })
    }

    @Test
    fun resolvingAThreadAndOpeningItAgain() = test { model ->
        documents.all = listOf(doc("a", "Plan"))
        documents.comments = listOf(DocumentComment("r", "me", body = "Why?"))
        model.refresh()
        model.show("a")
        model.panel(DocPanel.Comments)
        model.resolve("r", true)
        assertTrue(model.state.value.threads.single().root.resolvedAt != null)
        model.resolve("r", false)
        assertNull(model.state.value.threads.single().root.resolvedAt)
    }

    @Test
    fun theSamePanelAgainClosesIt() = test { model ->
        documents.all = listOf(doc("a", "Plan"))
        model.refresh()
        model.show("a")
        model.panel(DocPanel.Versions)
        assertEquals(DocPanel.Versions, model.state.value.panel)
        model.panel(DocPanel.Versions)
        assertNull(model.state.value.panel)
    }

    @Test
    fun restoringAVersionSendsItsTitleAndTextOverTheCurrentVersion() = test { model ->
        documents.all = listOf(doc("a", "Plan"))
        documents.versions = listOf(DocumentVersion("v", "Old plan", "me", 1, Description(listOf(line("Older")), "x")))
        model.refresh()
        model.show("a")
        model.panel(DocPanel.Versions)
        model.preview("v")
        assertEquals("Old plan", model.state.value.preview?.title)
        model.restore()
        val saved = documents.saved.single()
        assertEquals("Old plan", saved.title)
        assertEquals("v1", saved.base)
        assertNull(model.state.value.preview)
    }
}
