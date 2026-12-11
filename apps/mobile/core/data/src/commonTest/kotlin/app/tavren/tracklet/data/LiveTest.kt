package app.tavren.tracklet.data

import app.tavren.tracklet.database.Kept
import app.tavren.tracklet.model.Changes
import app.tavren.tracklet.model.Failure
import app.tavren.tracklet.model.IssueQuery
import app.tavren.tracklet.model.LiveEvent
import kotlin.test.Test
import kotlin.test.assertEquals
import kotlin.test.assertNull
import kotlinx.coroutines.ExperimentalCoroutinesApi
import kotlinx.coroutines.channels.Channel
import kotlinx.coroutines.flow.first
import kotlinx.coroutines.flow.launchIn
import kotlinx.coroutines.flow.receiveAsFlow
import kotlinx.coroutines.test.TestScope
import kotlinx.coroutines.test.advanceTimeBy
import kotlinx.coroutines.test.runCurrent
import kotlinx.coroutines.test.runTest

@OptIn(ExperimentalCoroutinesApi::class)
class LiveTest {
    private val mine = IssueQuery(assignee = "me")
    private val events = Channel<LiveEvent>(Channel.UNLIMITED)

    /** Signed in, with the list and one issue's page on screen and read once. */
    private suspend fun TestScope.shownApp(): App {
        val app = App(this)
        app.api.listed = listOf(issue("1"), issue("2"))
        app.api.stream = { events.receiveAsFlow() }
        app.signIn()
        app.issues.list(mine).launchIn(backgroundScope)
        app.issues.detail("1").launchIn(backgroundScope)
        app.issues.refresh(mine)
        app.issues.refreshDetail("1")
        runCurrent()
        return app
    }

    /** What is asked of the server once `event` has been heard. */
    private fun TestScope.after(app: App, vararg heard: LiveEvent): List<String> {
        app.api.asked.clear()
        heard.forEach { events.trySend(it) }
        advanceTimeBy(1_000)
        runCurrent()
        return app.api.asked.sorted()
    }

    private fun changed(vararg models: String, cursor: Long = 11, issues: List<String>? = emptyList()) =
        LiveEvent.Changed(Changes(cursor, models.toSet(), issues = issues))

    /** Following from point 10, with everything fetched. */
    private suspend fun TestScope.following(): App {
        val app = shownApp()
        app.live.start()
        runCurrent()
        after(app, LiveEvent.Ready(10, resumed = false))
        return app
    }

    @Test
    fun aStreamThatDidNotResumeAsksAgainForAllThatIsShown() = runTest {
        val app = shownApp()
        app.live.start()
        runCurrent()

        val asked = after(app, LiveEvent.Ready(10, resumed = false))

        assertEquals(listOf("inbox", "list assignee=me", "page 1"), asked)
        assertEquals(10, app.store.cursor())
    }

    @Test
    fun aChangeIsFetchedForWhatItTouchesOnly() = runTest {
        val app = following()

        assertEquals(listOf("page 1"), after(app, changed("comment", issues = listOf("1"))))
        assertEquals(emptyList(), after(app, changed("comment", cursor = 12, issues = listOf("2"))))
        assertEquals(
            listOf("inbox", "list assignee=me", "page 1"),
            after(app, changed("issue", cursor = 13, issues = listOf("1")))
        )
        assertEquals(13, app.store.cursor())
    }

    @Test
    fun whatIsNotOnScreenIsAskedForWhenItIsOpened() = runTest {
        val app = following()
        app.issues.refreshDetail("2")

        after(app, changed("comment", issues = listOf("2")))
        app.api.asked.clear()
        app.issues.refreshDetail("2")

        assertEquals(listOf("page 2"), app.api.asked)
    }

    @Test
    fun whileChangesAreFollowedWhatIsKeptStaysFresh() = runTest {
        val app = following()
        app.now += 5 * 60_000
        app.api.asked.clear()

        app.issues.refresh(mine)
        app.issues.refreshDetail("1")

        assertEquals(emptyList(), app.api.asked)
    }

    @Test
    fun aBlockMadeAnywhereMakesEverythingOld() {
        assertEquals(Touched.EVERYTHING, touched(Changes(1, setOf("user_block"), issues = emptyList())))
    }

    @Test
    fun aCommentMayMakeSomeoneAFollower() {
        val subscribed = Kept.list(IssueQuery(subscribed = true).key)

        val comment = touched(Changes(1, setOf("comment"), issues = emptyList()))
        val issue = touched(Changes(1, setOf("issue", "comment"), issues = emptyList()))

        assertEquals(listOf(subscribed), comment.names)
        assertEquals(true, Kept.LISTS in issue.names)
    }

    @Test
    fun anAgentsBranchMakesItsIssuePageOld() {
        assertEquals(
            listOf(Kept.detail("i")),
            touched(Changes(1, setOf("issue_workspace"), issues = listOf("i"))).names
        )
        assertEquals(listOf(Kept.DETAILS), touched(Changes(1, setOf("issue_workspace"), issues = null)).names)
    }

    @Test
    fun anEditedDescriptionMakesItsIssuePageOld() {
        val change = Changes(1, setOf("issue_description_version"), issues = listOf("i"))
        assertEquals(listOf(Kept.detail("i")), touched(change).names)
    }

    @Test
    fun unnamedIssuesMakeEveryOpenPageOld() = runTest {
        val app = following()

        assertEquals(listOf("page 1"), after(app, changed("reaction", issues = null)))
    }

    @Test
    fun behindNothingIsAskedAndInFrontOnlyWhatWasMissed() = runTest {
        val app = following()
        after(app, changed("comment", cursor = 14, issues = emptyList()))
        app.live.inFront(false)
        runCurrent()

        assertEquals(emptyList(), after(app))
        assertEquals(1, app.api.listened.size)

        app.now += 60 * 60_000
        app.live.inFront(true)
        runCurrent()
        val asked = after(app, changed("comment", cursor = 20, issues = listOf("1")), LiveEvent.Ready(20, true))

        assertEquals(listOf<Long?>(null, 14), app.api.listened)
        // Neither the list nor the names changed, so the hour away costs them nothing.
        assertEquals(listOf("page 1"), asked)
    }

    @Test
    fun anIssueTakenAwayIsForgotten() = runTest {
        val app = following()
        app.issues.refreshDetail("2")
        app.api.listed = listOf(issue("1"))

        after(
            app,
            LiveEvent.Changed(Changes(15, setOf("issue"), mapOf("issue" to listOf("2")), listOf("2")))
        )

        assertNull(app.store.detail("2").first())
        assertNull(app.store.keptAt(Kept.detail("2")))
    }

    @Test
    fun aStreamThatEndsIsOpenedAgainFromWhereItWas() = runTest {
        val app = following()
        events.close()
        runCurrent()
        app.api.stream = { Channel<LiveEvent>().receiveAsFlow() }

        advanceTimeBy(2_000)
        runCurrent()

        assertEquals(listOf<Long?>(null, 10), app.api.listened)
    }

    @Test
    fun aSessionRevokedWhileListeningSignsOut() = runTest {
        val app = shownApp()
        app.api.failure = Failure.SignedOut

        app.live.start()
        runCurrent()

        assertEquals(SessionState.SignedOut, app.session.state.value)
    }
}
