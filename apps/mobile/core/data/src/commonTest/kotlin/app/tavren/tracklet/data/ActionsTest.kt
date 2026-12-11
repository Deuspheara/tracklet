package app.tavren.tracklet.data

import app.tavren.tracklet.model.Failure
import app.tavren.tracklet.model.IssueEdit
import app.tavren.tracklet.model.IssueFilter
import app.tavren.tracklet.model.IssueLink
import app.tavren.tracklet.model.IssueQuery
import app.tavren.tracklet.model.Line
import app.tavren.tracklet.model.LineKind
import app.tavren.tracklet.model.Milestone
import app.tavren.tracklet.model.NewIssue
import app.tavren.tracklet.model.RelationKind
import app.tavren.tracklet.model.Span
import app.tavren.tracklet.model.TextDraft
import app.tavren.tracklet.model.TrackletException
import app.tavren.tracklet.model.paragraphs
import kotlin.test.Test
import kotlin.test.assertEquals
import kotlin.test.assertFailsWith
import kotlin.test.assertNull
import kotlin.test.assertTrue
import kotlinx.coroutines.ExperimentalCoroutinesApi
import kotlinx.coroutines.flow.first
import kotlinx.coroutines.flow.launchIn
import kotlinx.coroutines.test.TestScope
import kotlinx.coroutines.test.advanceTimeBy
import kotlinx.coroutines.test.runCurrent
import kotlinx.coroutines.test.runTest

@OptIn(ExperimentalCoroutinesApi::class)
class ActionsTest {
    private val mine = IssueQuery(assignee = "me")

    /** Signed in with two issues listed and one open, and no network from then on. */
    private suspend fun TestScope.offline(): App {
        val app = App(this)
        app.api.listed = listOf(issue("1"), issue("2"))
        app.signIn()
        app.issues.refresh(mine)
        app.issues.refreshDetail("1")
        app.api.asked.clear()
        app.api.failure = Failure.Unreachable
        app.outbox.start()
        return app
    }

    private suspend fun TestScope.online(app: App) {
        app.api.failure = null
        advanceTimeBy(120_000)
        runCurrent()
    }

    private suspend fun App.listedIds() = issues.list(mine).first().issues.map { it.id }

    private suspend fun App.page() = issues.detail("1").first()!!

    @Test
    fun aSubscriptionShowsAtOnceAndIsSentLater() = runTest {
        val app = offline()

        app.actions.subscribe("1", subscribed = true)
        assertTrue(app.page().subscribed)

        online(app)
        assertTrue("subscribe 1 true" in app.api.asked)
        assertTrue(app.page().subscribed)
    }

    @Test
    fun aListNarrowedByAssigneeLeavesOutWhoIsNotChosen() = runTest {
        val app = App(this)
        app.api.listed = listOf(issue("1").copy(assigneeId = "a"), issue("2").copy(assigneeId = null))
        app.signIn()
        val nobody = IssueQuery(filter = IssueFilter(assigneeIds = setOf(IssueFilter.UNASSIGNED)))
        app.issues.refresh(nobody)
        app.api.failure = Failure.Unreachable
        app.outbox.start()
        app.issues.list(nobody).launchIn(backgroundScope)

        // The waiting edit gives the second issue to someone: it no longer belongs.
        app.issues.edit("2", IssueEdit.Assignee("a"))

        assertTrue(app.issues.list(nobody).first().issues.none { it.id == "2" })
    }

    @Test
    fun anArchivedIssueLeavesTheListAtOnceAndForGood() = runTest {
        val app = offline()
        app.issues.list(mine).launchIn(backgroundScope)

        app.actions.archive("1", archived = true)
        assertEquals(listOf("2"), app.listedIds())

        app.api.listed = listOf(issue("2"))
        online(app)
        assertEquals(listOf("2"), app.listedIds())
        assertTrue("archive 1 true" in app.api.asked)
    }

    @Test
    fun aDeletedIssueSaysSoAndCanBeBroughtBack() = runTest {
        val app = offline()

        app.actions.trash("1", trashed = true)
        assertTrue(app.page().deleted)
        assertEquals(listOf("2"), app.listedIds())

        app.actions.trash("1", trashed = false)
        assertEquals(false, app.page().deleted)

        online(app)
        assertEquals(
            listOf("trash 1 true", "trash 1 false"),
            app.api.asked.filter {
                it.startsWith("trash")
            }.distinct()
        )
    }

    @Test
    fun relationsShowAtOnceAndOneNotYetSentCanBeTakenBack() = runTest {
        val app = offline()
        val other = IssueLink("2", "ENG-2", "Issue 2", "todo")

        app.actions.relate("1", RelationKind.Blocks, other)
        val shown = app.page().relations.single()
        assertEquals(RelationKind.Blocks to "2", shown.kind to shown.issue.id)

        app.actions.unrelate("1", shown.id)
        assertEquals(emptyList(), app.page().relations)
    }

    @Test
    fun aSubIssueFiledOfflineShowsOnItsParent() = runTest {
        val app = offline()

        val id = app.issues.create(NewIssue("team", "A part", parentId = "1"))

        assertEquals(listOf(id), app.page().children.map { it.id })
    }

    @Test
    fun aMilestoneIsWrittenAsItsOwnRowAndKept() = runTest {
        val app = offline()

        app.issues.edit("1", IssueEdit.Milestone("m"))
        assertEquals("m", app.page().issue.milestoneId)

        online(app)
        assertEquals("milestone 1 m", app.api.asked.first { it.startsWith("milestone ") })
        assertEquals("m", app.store.issue("1").first()?.milestoneId)
    }

    @Test
    fun anotherProjectDropsTheMilestone() = runTest {
        val app = offline()

        app.issues.edit("1", IssueEdit.InProject("p"))
        app.issues.edit("1", IssueEdit.Milestone("m"))
        app.issues.edit("1", IssueEdit.InProject("q"))

        assertNull(app.page().issue.milestoneId)
    }

    @Test
    fun milestonesSeenOnceAreOfferedWithoutANetwork() = runTest {
        val app = App(this)
        app.signIn()
        app.api.plans = listOf(Milestone("m", "p", "Beta"))
        app.actions.milestones("p")
        app.api.failure = Failure.Unreachable

        assertEquals(listOf("Beta"), app.actions.milestones("p").map { it.name })
    }

    @Test
    fun anAttachmentsAddressIsAskedForOnceWhileItLives() = runTest {
        val app = App(this)
        app.signIn()
        app.api.asked.clear()

        val first = app.media.address("attachment:a#50")
        app.media.address("attachment:a")
        app.now += 5 * 60_000
        app.media.address("attachment:a")

        assertEquals("http://files.test/a", first)
        assertEquals(listOf("attachment a", "attachment a"), app.api.asked)
        assertEquals("https://elsewhere.test/p.png", app.media.address("https://elsewhere.test/p.png"))
        assertNull(app.media.address("file:///etc/passwd"))
    }

    @Test
    fun aLinksPreviewIsAskedForOnceAndOnlyForAnAllowListedProvider() = runTest {
        val app = App(this)
        app.signIn()
        app.api.asked.clear()

        val first = app.media.preview("https://loom.com/share/1")
        app.media.preview("https://loom.com/share/1")
        assertNull(app.media.preview("https://loom.com/share/none"))
        assertNull(app.media.preview("https://loom.com/share/none"))
        assertNull(app.media.preview("https://example.com/a"))

        assertEquals("Demo", first?.title)
        assertEquals(listOf("preview https://loom.com/share/1", "preview https://loom.com/share/none"), app.api.asked)
    }

    @Test
    fun aPreviewThatCannotBeAskedForIsAskedAgainAndThumbnailsAreKept() = runTest {
        val app = App(this)
        app.signIn()
        app.api.failure = Failure.Unreachable

        assertNull(app.media.preview("https://youtu.be/x"))
        assertNull(app.media.thumbnail("p"))
        app.api.failure = null
        app.api.asked.clear()

        assertEquals("Demo", app.media.preview("https://youtu.be/x")?.title)
        app.media.thumbnail("p")
        assertEquals(listOf(7.toByte()), app.media.thumbnail("p")?.toList())
        assertEquals(listOf("preview https://youtu.be/x", "thumbnail p"), app.api.asked)
    }

    @Test
    fun aDiagramIsDrawnOnceAndOnlyIfItIsAFlowchart() = runTest {
        val app = App(this)
        app.signIn()
        app.api.asked.clear()

        app.media.diagram("flowchart TD\na-->b")
        app.media.diagram("flowchart TD\na-->b")
        assertNull(app.media.diagram("sequenceDiagram\nA->>B: hi"))

        assertEquals(listOf("diagram"), app.api.asked)
    }

    @Test
    fun aCommentIsRewrittenAndRemovedAtOnce() = runTest {
        val app = offline()
        app.issues.comment("1", paragraphs("first"))
        val id = app.page().comments.single().id

        app.issues.editComment("1", id, paragraphs("second"))
        assertEquals("second", app.page().comments.single().lines.single().text)

        app.issues.deleteComment("1", id)
        assertEquals(emptyList(), app.page().comments)
    }

    @Test
    fun aDescriptionIsSavedAtOnceOrNotAtAll() = runTest {
        val app = offline()

        assertFailsWith<TrackletException> { app.issues.saveDescription("1", paragraphs("new"), "v1") }
        assertEquals(0, app.outbox.waiting.first())

        app.api.failure = null
        app.issues.saveDescription("1", paragraphs("new"), "v1")
        assertEquals("v1+1", app.page().description.version)
    }

    @Test
    fun aDraftIsKeptUntilItIsForgotten() = runTest {
        val app = App(this)
        app.signIn()
        val drafts = DefaultDrafts(app.places)

        drafts.keepText("description:1", TextDraft("half a thought", "v1"))
        assertEquals("half a thought", drafts.text("description:1")?.text)
        drafts.keepText("description:1", null)

        assertNull(drafts.text("description:1"))
    }

    @Test
    fun aFileShowsAtOnceAndIsSentOnceAfterItsIssueIsFiled() = runTest {
        val app = offline()
        val id = app.issues.create(NewIssue("team", "With a picture"))
        app.issues.attach(id, "shot.PNG", byteArrayOf(1, 2))

        val page = app.issues.detail(id).first()!!
        assertEquals(listOf("shot.PNG"), page.attachments.map { it.filename })
        assertEquals(1, app.store.files.size)

        online(app)

        val sent = app.api.asked.filter { it.startsWith("create ") || it.startsWith("attach ") }
        assertEquals(listOf("create", "attach"), sent.map { it.substringBefore(' ') }.distinct())
        assertEquals("image/png", app.api.uploaded.single().first.contentType)
        assertTrue(app.store.files.isEmpty())
    }

    @Test
    fun aFileTheServerWouldNotTakeIsRefusedAtOnce() = runTest {
        val app = offline()

        listOf("tool.exe" to byteArrayOf(1), "empty.txt" to byteArrayOf()).forEach { (name, bytes) ->
            assertFailsWith<TrackletException> { app.issues.attach("1", name, bytes) }
        }

        assertEquals(0, app.outbox.waiting.first())
    }

    @Test
    fun anIssueStillToBeFiledShowsWhatWasWritten() = runTest {
        val app = offline()
        val lines = listOf(Line(LineKind.Bullet, listOf(Span("a point", bold = true))))

        val id = app.issues.create(NewIssue("team", "Written", lines = lines))

        assertEquals(lines, app.issues.detail(id).first()?.description?.lines)
    }
}
