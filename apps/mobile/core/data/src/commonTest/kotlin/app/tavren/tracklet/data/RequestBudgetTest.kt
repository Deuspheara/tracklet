package app.tavren.tracklet.data

import app.tavren.tracklet.model.IssueQuery
import app.tavren.tracklet.model.LiveEvent
import kotlin.test.Test
import kotlin.test.assertEquals
import kotlinx.coroutines.ExperimentalCoroutinesApi
import kotlinx.coroutines.Job
import kotlinx.coroutines.channels.Channel
import kotlinx.coroutines.flow.launchIn
import kotlinx.coroutines.flow.receiveAsFlow
import kotlinx.coroutines.test.TestScope
import kotlinx.coroutines.test.advanceTimeBy
import kotlinx.coroutines.test.runCurrent
import kotlinx.coroutines.test.runTest

/**
 * What each screen may ask of the server. A change here is a change of what a phone on a slow
 * network waits for: raise a number only knowing why.
 */
@OptIn(ExperimentalCoroutinesApi::class)
class RequestBudgetTest {
    private val mine = IssueQuery(assignee = "me")
    private val events = Channel<LiveEvent>(Channel.UNLIMITED)

    private fun TestScope.asked(app: App): List<String> {
        advanceTimeBy(1_000)
        runCurrent()
        return app.api.asked.toList().sorted().also { app.api.asked.clear() }
    }

    /** Show a list as its screen does, and give what takes it off screen again. */
    private suspend fun TestScope.showList(app: App): Job {
        val shown = app.issues.list(mine).launchIn(backgroundScope)
        app.issues.refresh(mine)
        return shown
    }

    @Test
    fun openingTheAppAndWalkingThroughItAsksForEachThingOnce() = runTest {
        val app = App(this)
        app.api.listed = listOf(issue("1"))
        app.api.stream = { events.receiveAsFlow() }
        app.signIn()
        app.api.asked.clear()
        val directory = DefaultDirectoryRepository(app.api, app.places, app.fetches)
        val inbox = DefaultInboxRepository(app.api, app.places, app.fetches, app.outbox)
        app.outbox.start()

        // The app comes to the front on My issues, and the stream takes up where it was left.
        // (The very first time, with no point to resume from, what was just fetched is fetched
        // again: it may be older than the point the stream starts at.)
        app.store.saveCursor(1)
        app.live.start()
        app.live.inFront(true)
        events.trySend(LiveEvent.Ready(1, resumed = true))
        directory.refresh()
        val list = showList(app)
        // The names came with signing in, and the stream had no news.
        assertEquals(listOf("list assignee=me"), asked(app))

        // An issue is opened, then left.
        val page = app.issues.detail("1").launchIn(backgroundScope)
        app.issues.refreshDetail("1")
        assertEquals(listOf("page 1"), asked(app))
        page.cancel()

        // The inbox, the first time it is shown.
        list.cancel()
        inbox.refresh()
        assertEquals(listOf("inbox"), asked(app))

        // Back to the list, the inbox and the issue again: nothing is old yet.
        inbox.refresh()
        showList(app)
        app.issues.refreshDetail("1")
        assertEquals(emptyList(), asked(app))

        // An hour later, with the stream following, nothing aged: only news makes it ask.
        app.now += 3_600_000
        showList(app)
        inbox.refresh()
        assertEquals(emptyList(), asked(app))
    }
}
