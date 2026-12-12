package app.tavren.tracklet.feature.issues.page

import app.tavren.tracklet.data.Announcement
import app.tavren.tracklet.data.Announcements
import app.tavren.tracklet.feature.issues.FakeActions
import app.tavren.tracklet.feature.issues.FakeBrowse
import app.tavren.tracklet.feature.issues.FakeDirectory
import app.tavren.tracklet.feature.issues.FakeIssues
import app.tavren.tracklet.feature.issues.FakeMedia
import app.tavren.tracklet.feature.issues.FakeModeration
import app.tavren.tracklet.feature.issues.FakeSession
import app.tavren.tracklet.feature.issues.issue
import app.tavren.tracklet.model.Activity
import app.tavren.tracklet.model.Comment
import app.tavren.tracklet.model.DescriptionVersion
import app.tavren.tracklet.model.DescriptionVersionDetail
import app.tavren.tracklet.model.DiffChange
import app.tavren.tracklet.model.DiffHunk
import app.tavren.tracklet.model.DiffLine
import app.tavren.tracklet.model.Failure
import app.tavren.tracklet.model.IssueDetail
import app.tavren.tracklet.model.IssueEdit
import app.tavren.tracklet.model.Line
import app.tavren.tracklet.model.LineKind
import app.tavren.tracklet.model.Person
import app.tavren.tracklet.model.REPORT_NOTE_LIMIT
import app.tavren.tracklet.model.Reaction
import app.tavren.tracklet.model.RelationKind
import app.tavren.tracklet.model.Reminder
import app.tavren.tracklet.model.ReportReason
import app.tavren.tracklet.model.Span
import app.tavren.tracklet.model.paragraphs
import kotlin.test.AfterTest
import kotlin.test.BeforeTest
import kotlin.test.Test
import kotlin.test.assertEquals
import kotlin.test.assertNull
import kotlin.test.assertTrue
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.ExperimentalCoroutinesApi
import kotlinx.coroutines.flow.launchIn
import kotlinx.coroutines.launch
import kotlinx.coroutines.test.TestScope
import kotlinx.coroutines.test.UnconfinedTestDispatcher
import kotlinx.coroutines.test.resetMain
import kotlinx.coroutines.test.runTest
import kotlinx.coroutines.test.setMain

@OptIn(ExperimentalCoroutinesApi::class)
class IssuePageTest {
    private val dispatcher = UnconfinedTestDispatcher()
    private val issues = FakeIssues()
    private val actions = FakeActions()
    private val media = FakeMedia()
    private val announcements = Announcements()
    private val moderation = FakeModeration()
    private val first = Comment("c1", "me", createdAt = 20, lines = emptyList())
    private val answer = Comment("c2", "me", createdAt = 40, lines = emptyList(), parentId = "c1")
    private val page = IssueDetail(
        issue = issue("1", "todo"),
        comments = listOf(first, answer),
        activity = listOf(Activity("a", "me", "Ada", createdAt = 30, field = "priority", to = "High")),
        reactions = listOf(Reaction("👍", 1, mine = true))
    )

    @BeforeTest
    fun main() = Dispatchers.setMain(dispatcher)

    @AfterTest
    fun reset() = Dispatchers.resetMain()

    private fun test(body: suspend TestScope.(IssuePageViewModel) -> Unit) = runTest(dispatcher) {
        issues.pages.value = mapOf("1" to page)
        val model = IssuePageViewModel(
            "1",
            PageSources(issues, FakeDirectory(), actions, media, announcements, FakeSession(), FakeBrowse(), moderation)
        )
        model.state.launchIn(backgroundScope)
        body(model)
    }

    @Test
    fun theFeedStartsWithTheCreationAndKeepsRepliesWithTheirComment() {
        val feed = feedOf(page)

        assertEquals(listOf("created", "comment-c1", "event-a"), feed.map { it.key })
        assertEquals(listOf(answer), (feed[1] as FeedItem.Thread).replies)
    }

    private val original =
        DescriptionVersion("v1", 1, "me", "Ada", createdAt = 0, updatedAt = 0, added = 3, removed = 0)
    private val rewrite =
        DescriptionVersion("v2", 2, "ag", "Builder", createdAt = 25, updatedAt = 35, added = 12, removed = 3)

    @Test
    fun eachEditOfTheDescriptionIsAnEntryButNotWhatItWasCreatedWith() {
        val feed = feedOf(page.copy(descriptionVersions = listOf(rewrite, original)))

        assertEquals(listOf("created", "comment-c1", "event-a", "description-v2"), feed.map { it.key })
        assertEquals("edited the description · +12 −3", edited(rewrite))
    }

    @Test
    fun aVersionShowsWhatItChangedAndSaysWhenItCannotBeLoaded() = test { model ->
        val change = DescriptionVersionDetail(
            rewrite,
            "new",
            listOf(DiffHunk(1, 1, 1, 1, listOf(DiffLine(DiffChange.Removed, "old"), DiffLine(DiffChange.Added, "new"))))
        )
        actions.versions = mapOf("v2" to change)

        model.open(Overlay.Version("v2"))
        assertEquals(VersionLook("v2", detail = change), model.state.value.looked.version)

        actions.failure = Failure.Unreachable
        model.open(Overlay.Version("v2"))
        assertEquals(VersionLook("v2", failed = true), model.state.value.looked.version)
        // Only the sheet says so: the page itself is still there.
        assertEquals(null, model.state.value.failure)
    }

    @Test
    fun linkedCodeReadsAsTheWebAppSaysIt() {
        fun said(field: String, event: String?, link: String) =
            describe(Activity("a", "me", "GitHub", 0, field, event, link))

        assertEquals("linked pull request #4", said("github", "opened", "pull request #4"))
        assertEquals("saw pull request #4 merged", said("github", "merged", "pull request #4"))
        assertEquals("saw commit 1a2b reach the default branch", said("external", "merged", "commit 1a2b"))
        assertEquals("saw merge request !7 closed", said("external", "closed", "merge request !7"))
        assertEquals("saw pull request #4 marked ready for review", said("github", "ready", "pull request #4"))
        assertEquals("linked branch fix", said("github", null, "branch fix"))
    }

    @Test
    fun changesReadAsSentences() {
        fun said(field: String, from: String? = null, to: String? = null) =
            describe(Activity("a", "me", "Ada", 0, field, from, to))

        assertEquals("moved from Todo to Done", said("state_id", "Todo", "Done"))
        assertEquals("self-assigned the issue", said("assignee_id", to = "Ada"))
        assertEquals("assigned the issue to Grace", said("assignee_id", to = "Grace"))
        assertEquals("set priority to High", said("priority", to = "High"))
        assertEquals("changed priority from No priority to Urgent", said("priority", "No priority", "Urgent"))
        assertEquals("changed priority from Low to Medium", said("priority", "Low", "Medium"))
        // A value we do not know is shown as sent.
        assertEquals("set priority to 7", said("priority", to = "7"))
        assertEquals("removed the project", said("project_id", from = "Apollo"))
    }

    @Test
    fun aReplyToAReplyAnswersTheThread() = test { model ->
        model.reply(answer)
        model.writeComment("Agreed")
        model.send()

        assertEquals(listOf<Pair<String, String?>>("Agreed" to "c1"), issues.comments)
        assertEquals("", model.state.value.doing.comment)
    }

    @Test
    fun yourOwnReactionIsTakenBack() = test { model ->
        model.react(null, "👍")
        model.react(null, "🎉")

        assertEquals(listOf("👍" to false, "🎉" to true), issues.reactions)
    }

    @Test
    fun aTitleIsSavedOnlyWhenItChangedAndSaysSomething() = test { model ->
        model.editTitle("   ")
        model.saveTitle()
        model.editTitle("Issue 1")
        model.saveTitle()
        model.editTitle("Better ")
        model.saveTitle()

        assertEquals(listOf<IssueEdit>(IssueEdit.Title("Better")), issues.edits)
    }

    /** What the page sends the person to while `doing` happens. */
    private fun TestScope.leads(model: IssuePageViewModel, doing: () -> Unit): List<PageEvent> {
        val led = mutableListOf<PageEvent>()
        val listening = backgroundScope.launch { model.leads.collect { led += it } }
        doing()
        listening.cancel()
        return led
    }

    private fun TestScope.said(): List<Announcement> {
        val said = mutableListOf<Announcement>()
        backgroundScope.launch { announcements.all.collect { said += it } }
        return said
    }

    @Test
    fun archivingLeavesThePageAndCanBeUndone() = test { model ->
        val said = said()

        val led = leads(model) { model.archive() }

        assertEquals(listOf<PageEvent>(PageEvent.Leave), led)
        assertEquals("ENG-1 archived" to "Undo", said.single().words to said.single().action)
        said.single().act()
        assertEquals(listOf("archive 1 true", "archive 1 false"), actions.done)
    }

    @Test
    fun deletingLeavesThePageToo() = test { model ->
        val led = leads(model) { model.delete() }

        assertEquals(listOf<PageEvent>(PageEvent.Leave), led)
        assertEquals(listOf("trash 1 true"), actions.done)
    }

    @Test
    fun aCopyIsOpenedAndOneThatCannotBeMadeIsSaid() = test { model ->
        assertEquals(listOf<PageEvent>(PageEvent.Open("copy")), leads(model) { model.duplicate() })

        actions.failure = Failure.Unreachable
        assertEquals(emptyList(), leads(model) { model.duplicate() })
        assertEquals(Failure.Unreachable, model.state.value.failure)
    }

    @Test
    fun aSubIssueStartsAsItsParentsOwn() = test { model ->
        model.open(Overlay.SubIssue("  A part  "))
        model.addSubIssue()

        val draft = issues.created.single()
        assertEquals(Triple("A part", "1", "team"), Triple(draft.title, draft.parentId, draft.teamId))
        assertNull(model.state.value.doing.overlay)
    }

    @Test
    fun aSubIssueDraggedToAnotherPlaceIsRankedAmongItsSiblings() = test { model ->
        issues.pages.value = mapOf(
            "1" to page.copy(children = listOf(issue("a", "todo"), issue("b", "todo"), issue("c", "todo")))
        )

        model.moveChild("a", 2)
        model.moveChild("c", 9)
        model.moveChild("x", 0)

        assertEquals(listOf("place a b,c 2", "place c a,b 2"), actions.done)
    }

    @Test
    fun aRelationIsOfferedWithIssuesNotYetRelated() = test { model ->
        issues.found = listOf(issue("1", "todo"), issue("2", "todo"))

        model.open(Overlay.Related(RelationKind.Blocks))
        assertEquals(listOf("2"), model.state.value.looked.candidates.map { it.id })
        model.relate(issues.found[1])

        assertEquals(listOf("relate 1 Blocks 2"), actions.done)
    }

    @Test
    fun theReminderShownIsTheOneAskedFor() = test { model ->
        actions.reminding = Reminder("r", 5)

        model.open(Overlay.Remind)
        assertEquals(Reminder("r", 5), model.state.value.looked.reminder)
        model.forgetReminder()

        assertEquals(listOf("forget 1 r"), actions.done)
    }

    @Test
    fun theAddressSharedIsTheBrowserApps() = test { model ->
        assertEquals("https://server.test/app/demo/issue/ENG-1", model.webAddress())
        assertTrue("/eng-1-" in model.branchName().orEmpty())
    }

    @Test
    fun aFileIsOpenedAtItsSignedAddress() = test { model ->
        assertEquals(
            listOf<PageEvent>(PageEvent.Browse("https://files.test/a")),
            leads(model) { model.openFile("a") }
        )

        media.found = null
        val said = said()
        assertEquals(emptyList(), leads(model) { model.openFile("a") })
        assertEquals(1, said.size)
    }

    @Test
    fun yourCommentIsRewrittenInTheBarKeepingItsLook() = test { model ->
        val mine = Comment("c9", "me", 50, listOf(Line(LineKind.Bullet, listOf(Span("bold", bold = true)))))

        model.rewriteComment(mine)
        assertEquals("- bold", model.state.value.doing.comment)
        model.writeComment("- bolder")
        model.send()

        val (id, lines) = issues.reworded.single()
        assertEquals("c9", id)
        assertEquals(listOf(Line(LineKind.Bullet, listOf(Span("bolder", bold = true)))), lines)
        assertNull(model.state.value.doing.rewriting)
        assertEquals(emptyList(), issues.comments)
    }

    @Test
    fun aCommentLeftAsItWasIsNotSentAgain() = test { model ->
        model.rewriteComment(first.copy(lines = paragraphs("same")))
        model.send()

        assertEquals(emptyList(), issues.reworded)
    }

    @Test
    fun someoneNamedInTheBarIsMentioned() = test { model ->
        model.mention(Person("g", "Grace Okafor", "#000000", isAgent = false))
        model.writeComment("ask @Grace Okafor")
        model.send()

        assertEquals("u:g", issues.sent.single().last().spans.last().mention)
    }

    @Test
    fun aDeletedCommentGoesAndStopsBeingRewritten() = test { model ->
        model.rewriteComment(first)
        model.deleteComment("c1")

        assertEquals(listOf("c1"), issues.deleted)
        assertEquals("", model.state.value.doing.comment)
    }

    @Test
    fun aReportNeedsAReasonThenSaysItWasSent() = test { model ->
        model.open(Overlay.Report("c1", "g"))
        model.sendReport()
        assertEquals(emptyList(), moderation.reports)

        model.writeReport(ReportReason.Spam, "adverts")
        model.sendReport()

        assertEquals(listOf("1 c1 Spam adverts"), moderation.reports)
        assertEquals(true, (model.state.value.doing.overlay as Overlay.Report).sent)
    }

    @Test
    fun aRefusedReportStaysWithWhatWasWritten() = test { model ->
        moderation.failure = Failure.Unreachable
        model.open(Overlay.Report(null, "g"))
        model.writeReport(ReportReason.Abuse, "x".repeat(REPORT_NOTE_LIMIT + 5))
        model.sendReport()

        val report = model.state.value.doing.overlay as Overlay.Report
        assertEquals(Failure.Unreachable, report.failure)
        assertEquals(false, report.sent)
        assertEquals(REPORT_NOTE_LIMIT, report.note.length)
    }

    @Test
    fun blockingClosesTheQuestionAndAFailureKeepsIt() = test { model ->
        moderation.failure = Failure.Unreachable
        model.open(Overlay.Block("g"))
        model.block()
        assertEquals(Failure.Unreachable, (model.state.value.doing.overlay as Overlay.Block).failure)

        moderation.failure = null
        model.block()

        assertEquals(listOf("g"), moderation.blockedNow)
        assertNull(model.state.value.doing.overlay)
    }
}
