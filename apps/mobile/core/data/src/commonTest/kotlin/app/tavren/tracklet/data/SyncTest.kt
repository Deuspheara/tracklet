package app.tavren.tracklet.data

import app.tavren.tracklet.model.Change
import app.tavren.tracklet.model.Failure
import app.tavren.tracklet.model.IssueEdit
import app.tavren.tracklet.model.IssueQuery
import app.tavren.tracklet.model.NewIssue
import app.tavren.tracklet.model.WorkspaceRef
import app.tavren.tracklet.model.paragraphs
import kotlin.test.Test
import kotlin.test.assertEquals
import kotlin.test.assertTrue
import kotlinx.coroutines.CompletableDeferred
import kotlinx.coroutines.ExperimentalCoroutinesApi
import kotlinx.coroutines.async
import kotlinx.coroutines.flow.first
import kotlinx.coroutines.launch
import kotlinx.coroutines.test.TestScope
import kotlinx.coroutines.test.advanceTimeBy
import kotlinx.coroutines.test.runCurrent
import kotlinx.coroutines.test.runTest

/** The repositories as the app puts them together, over a server and a store in memory. */
@OptIn(ExperimentalCoroutinesApi::class)
internal class App(
    scope: TestScope,
    val api: FakeApi = FakeApi(),
    val vault: FakeVault = FakeVault(),
    val stores: FakeStores = FakeStores()
) {
    var now = 1_000_000L
    val places = Places(stores)
    val session = DefaultSessionRepository(api, vault, places) { now / 1000 }
    val signals = Signals()
    val fetches = Fetches(places, session, scope.backgroundScope, signals) { now }
    val watched = Watched()
    private val sender = ChangeSender(api, watched, fetches)
    val outbox = Outbox(places, session, sender, fetches, signals, scope.backgroundScope)
    val issues = DefaultIssueRepository(api, places, fetches, outbox, watched)
    val actions = DefaultIssueActions(api, places, fetches, outbox)
    val media = DefaultMedia(api, places, fetches)
    private val shown = Shown(
        watched,
        DefaultDirectoryRepository(api, places, fetches),
        issues,
        DefaultInboxRepository(api, places, fetches, outbox)
    )
    val live = DefaultLive(api, places, session, fetches, outbox, signals, shown, scope.backgroundScope)
    val store get() = stores.kept.getValue("tracklet-me-w")

    suspend fun signIn() = session.verifyCode("https://server.test", "ada@demo.test", "123456")
}

@OptIn(ExperimentalCoroutinesApi::class)
class SyncTest {
    private val mine = IssueQuery(assignee = "me")

    @Test
    fun twoScreensAskingForTheSameListMakeOneRequest() = runTest {
        val app = App(this)
        app.signIn()
        val gate = CompletableDeferred<Unit>()
        app.api.gate = gate

        val one = async { app.issues.refresh(mine) }
        val two = async { app.issues.refresh(mine) }
        runCurrent()
        gate.complete(Unit)
        one.await()
        two.await()

        assertEquals(listOf("list assignee=me"), app.api.asked)
    }

    @Test
    fun aFreshAnswerIsNotAskedForAgainUnlessAsked() = runTest {
        val app = App(this)
        app.signIn()

        app.issues.refresh(mine)
        app.now += 10_000
        app.issues.refresh(mine)
        assertEquals(1, app.api.asked.size)
        app.issues.refresh(mine, force = true)
        app.now += 60_000
        app.issues.refresh(mine)

        assertEquals(3, app.api.asked.size)
    }

    @Test
    fun aChangeShowsAtOnceAndIsSentWhenTheNetworkReturns() = runTest {
        val app = App(this)
        app.signIn()
        app.issues.refresh(mine)
        app.api.asked.clear()
        app.api.failure = Failure.Unreachable
        app.outbox.start()

        app.issues.edit("1", IssueEdit.State("doing"))
        runCurrent()

        val shown = app.issues.list(mine).first()
        assertEquals("doing", shown.issues.single().stateId)
        assertEquals(setOf("1"), shown.waiting)

        app.api.failure = null
        advanceTimeBy(3_000)
        runCurrent()

        // Sent again under the same key, so the server makes the change once.
        assertEquals(2, app.api.asked.size)
        assertEquals(app.api.asked[0], app.api.asked[1])
        assertTrue(app.store.queue.isEmpty())
        assertEquals(emptySet(), app.issues.list(mine).first().waiting)
    }

    @Test
    fun changesGoInTheOrderTheyWereMade() = runTest {
        val app = App(this)
        app.signIn()
        app.issues.refresh(mine)
        app.api.asked.clear()
        app.api.failure = Failure.Unreachable
        app.outbox.start()

        val id = app.issues.create(NewIssue("team", "Filed offline"))
        app.issues.comment(id, paragraphs("And a word"))
        runCurrent()
        app.api.failure = null
        app.outbox.retry()
        runCurrent()

        // Attempts that failed repeat the first change under its own key, and nothing overtakes it.
        val sent = app.api.asked.filterNot { it.startsWith("list") }.distinct()
        assertEquals(listOf("create", "comment"), sent.map { it.substringBefore(' ') })
        assertTrue(app.store.queue.isEmpty())
    }

    @Test
    fun aDraftIsListedAndReadableBeforeTheServerHasIt() = runTest {
        val app = App(this)
        app.signIn()
        app.issues.refresh(mine)
        app.api.failure = Failure.Unreachable

        val id = app.issues.create(NewIssue("team", "Filed offline", "Why", assigneeId = "me"))

        val row = app.issues.list(mine).first().issues.first()
        assertEquals(id to "", row.id to row.identifier)
        assertEquals("todo", row.stateId)
        val page = app.issues.detail(id).first()!!
        assertEquals("Why", page.description.lines.single().text)
        // The server does not know it yet, so it is not asked about it.
        app.issues.refreshDetail(id)
    }

    @Test
    fun aRefusedChangeIsUndoneAndSaid() = runTest {
        val app = App(this)
        app.signIn()
        app.issues.refresh(mine)
        app.api.failure = Failure.Refused("not allowed")
        val refused = async { app.outbox.refusals.first() }
        app.outbox.start()

        app.issues.edit("1", IssueEdit.Title("Theirs"))
        runCurrent()

        assertEquals(Failure.Refused("not allowed"), refused.await().failure)
        assertEquals("Issue 1", app.issues.list(mine).first().issues.single().title)
        assertTrue(app.store.queue.isEmpty())
    }

    @Test
    fun whatWasNotSentGoesAfterARestart() = runTest {
        val first = App(this)
        first.signIn()
        first.issues.refresh(mine)
        first.api.failure = Failure.Unreachable
        first.issues.edit("1", IssueEdit.Title("Kept"))
        val change = first.store.queue.single()

        val next = App(this, vault = first.vault, stores = first.stores)
        next.api.listed = first.api.listed
        next.session.restore()
        next.outbox.start()
        runCurrent()

        assertEquals(listOf("edit 1 ${change.id}"), next.api.asked)
        assertTrue(next.store.queue.isEmpty())
    }

    @Test
    fun anIssueReassignedAwayLeavesTheAssignedList() = runTest {
        val app = App(this)
        app.signIn()
        app.issues.refresh(mine)
        app.api.failure = Failure.Unreachable

        app.issues.edit("1", IssueEdit.Assignee("grace"))

        assertEquals(emptyList(), app.issues.list(mine).first().issues)
    }

    @Test
    fun aSessionTheServerForgotEndsWhenAListAsks() = runTest {
        val app = App(this)
        app.signIn()
        app.api.failure = Failure.SignedOut

        val asking = launch {
            try {
                app.issues.refresh(mine)
            } catch (_: app.tavren.tracklet.model.TrackletException) {
                // The screen says so; the session ends all the same.
            }
        }
        asking.join()

        assertEquals(SessionState.SignedOut, app.session.state.value)
    }

    @Test
    fun aSearchThatIsOvertakenStops() = runTest {
        val app = App(this)
        app.signIn()
        val gate = CompletableDeferred<Unit>()
        app.api.gate = gate

        val first = launch { app.issues.search("one") }
        runCurrent()
        first.cancel()
        runCurrent()
        gate.complete(Unit)
        runCurrent()

        // The request was dropped with its caller: nothing it would have answered was kept.
        assertEquals(1, app.api.asked.size)
        assertEquals(emptyList(), app.store.search("Issue", 10))
    }

    @Test
    fun aReactionIsLaidOverThePageOnce() = runTest {
        val change = Change.React("1", "👍", on = true)
        val page = app.tavren.tracklet.model.IssueDetail(issue("1"))
        val pending = app.tavren.tracklet.model.PendingChange("a", change, 0)

        val once = overlaid(page, "1", listOf(pending), "me", names)!!
        val twice = overlaid(once, "1", listOf(pending), "me", names)!!

        assertEquals(1, twice.reactions.single().count)
    }

    @Test
    fun whatWasDoneInAWorkspaceOneLeftIsStillSent() = runTest {
        val app = App(this)
        app.api.workspaces = listOf(WorkspaceRef("w", "Demo", "demo"), WorkspaceRef("x", "Other", "other"))
        app.signIn()
        app.issues.refresh(mine)
        app.api.failure = Failure.Unreachable
        app.outbox.start()
        app.issues.edit("1", IssueEdit.Title("Renamed offline"))
        runCurrent()

        app.session.switchTo("w")
        app.api.failure = null
        app.session.switchTo("x")
        assertEquals(1, app.outbox.waiting.first())
        app.outbox.retry()
        runCurrent()

        assertEquals(0, app.outbox.waiting.first())
        assertTrue(app.api.asked.any { it.startsWith("edit 1 ") })
    }

    @Test
    fun aVersionTooOldKeepsWhatWaits() = runTest {
        val app = App(this)
        app.signIn()
        app.issues.refresh(mine)
        app.api.failure = Failure.Outdated
        app.outbox.start()

        app.issues.edit("1", IssueEdit.Title("Later"))
        runCurrent()
        advanceTimeBy(600_000)

        assertEquals(1, app.store.queue.size)
    }

    @Test
    fun nothingShortOfAGoneSessionErasesWhatIsKept() = runTest {
        // No network or something in between, a server error, a refusal of one thing, an old app.
        val failures = listOf(
            Failure.Unreachable,
            Failure.Unexpected,
            Failure.Refused("not allowed"),
            Failure.NotFound,
            Failure.Outdated
        )
        for (failure in failures) {
            val app = App(this)
            app.signIn()
            app.issues.refresh(mine)
            app.api.failure = failure
            app.outbox.start()

            app.issues.edit("1", IssueEdit.Title("Offline"))
            runCurrent()
            runCatching { app.issues.refresh(mine, force = true) }
            advanceTimeBy(600_000)
            runCurrent()

            assertEquals(emptyList<String>(), app.stores.deleted, "$failure")
            assertTrue(app.session.state.value is SessionState.SignedIn, "$failure")
        }
    }
}
