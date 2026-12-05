package app.tavren.tracklet.feature.inbox

import app.tavren.tracklet.data.Announcement
import app.tavren.tracklet.data.Announcements
import app.tavren.tracklet.model.Failure
import app.tavren.tracklet.model.Inbox
import app.tavren.tracklet.model.InboxView
import app.tavren.tracklet.model.NoticeKind
import app.tavren.tracklet.presentation.commands.Command
import kotlin.test.AfterTest
import kotlin.test.BeforeTest
import kotlin.test.Test
import kotlin.test.assertEquals
import kotlin.test.assertIs
import kotlin.test.assertNull
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.ExperimentalCoroutinesApi
import kotlinx.coroutines.launch
import kotlinx.coroutines.test.TestScope
import kotlinx.coroutines.test.UnconfinedTestDispatcher
import kotlinx.coroutines.test.resetMain
import kotlinx.coroutines.test.runTest
import kotlinx.coroutines.test.setMain

@OptIn(ExperimentalCoroutinesApi::class)
class InboxViewModelTest {
    private val inbox = FakeInbox()
    private val announcements = Announcements()
    private val push = FakePush()

    @BeforeTest
    fun setUp() = Dispatchers.setMain(UnconfinedTestDispatcher())

    @AfterTest
    fun tearDown() = Dispatchers.resetMain()

    /** Newest first: a comment, a read mention, a snoozed assignment. */
    private val three = Inbox(
        listOf(
            notice("1", NoticeKind.Comment, at = 30),
            notice("2", NoticeKind.Mentioned, at = 20, read = true),
            notice("3", NoticeKind.Assigned, at = 40, snoozedUntil = 900)
        ),
        unread = 1,
        snoozed = 1
    )

    private fun TestScope.watching(): InboxViewModel {
        inbox.inbox.value = three
        val model = InboxViewModel(inbox, FakeDirectory(), announcements, push)
        backgroundScope.launch(UnconfinedTestDispatcher(testScheduler)) { model.state.collect {} }
        return model
    }

    private fun InboxViewModel.shownIds() = state.value.rows.map { it.notice.id }

    @Test
    fun theSnoozedAreSeenOnlyWhenAskedFor() = runTest {
        val model = watching()

        assertEquals(listOf("1", "2"), model.shownIds())

        model.choose(InboxView(showSnoozed = true))

        assertEquals(listOf("1", "2", "3"), model.shownIds())
    }

    @Test
    fun readOnesCanBeHiddenAndUnreadOnesPutFirst() = runTest {
        val model = watching()

        model.choose(InboxView(showRead = false))
        assertEquals(listOf("1"), model.shownIds())

        inbox.inbox.value = three.copy(items = three.items.map { it.copy(read = it.id == "1") })
        model.choose(InboxView(unreadFirst = true))
        assertEquals(listOf("2", "1"), model.shownIds())
    }

    @Test
    fun aChoiceOfKindsSaysHowManyItLeavesOut() = runTest {
        val model = watching()

        model.choose(InboxView(kinds = setOf(NoticeKind.Mentioned)))

        assertEquals(listOf("2"), model.shownIds())
        // The snoozed one is not hidden by the choice of kinds.
        assertEquals(1, model.state.value.filteredOut)
    }

    @Test
    fun aDeletionCanBeUndone() = runTest {
        val model = watching()
        val said = mutableListOf<Announcement>()
        backgroundScope.launch(UnconfinedTestDispatcher(testScheduler)) { announcements.all.collect { said += it } }

        model.archive(model.state.value.rows.first())

        assertEquals(listOf("archive 1"), inbox.asked)
        assertEquals("Notification deleted" to "Undo", said.single().words to said.single().action)

        said.single().act()

        assertEquals("restore 1", inbox.asked.last())
    }

    @Test
    fun undoingASnoozePutsBackWhatWasThere() = runTest {
        val model = watching()
        model.choose(InboxView(showSnoozed = true))
        val said = mutableListOf<Announcement>()
        backgroundScope.launch(UnconfinedTestDispatcher(testScheduler)) { announcements.all.collect { said += it } }

        model.snooze(model.state.value.rows.first { it.notice.id == "3" }, 5_000)
        said.single().act()

        assertEquals(listOf("snooze 3 5000", "snooze 3 900"), inbox.asked)
    }

    @Test
    fun markingAllReadReachesTheNewestThereIsEvenUnshown() = runTest {
        val model = watching()

        model.readAll()

        assertEquals(listOf("read-all 40"), inbox.asked)
    }

    @Test
    fun aRefreshThatFailsIsSaidAndWhatWasKeptStays() = runTest {
        val model = watching()
        inbox.failure = Failure.Unreachable

        model.refresh()

        assertEquals(Failure.Unreachable, model.state.value.failure)
        assertEquals(false, model.state.value.refreshing)
        assertEquals(listOf("1", "2"), model.shownIds())
    }

    @Test
    fun pushIsOfferedUntilTurnedDown() = runTest {
        val model = watching()
        push.offered.value = true
        assertEquals(true, model.state.value.offersPush)

        model.turnOnPush()
        assertEquals(listOf("ask"), push.asked)

        model.declinePush()
        assertEquals(false, model.state.value.offersPush)
    }

    @Test
    fun theKeysMoveAlongTheInboxAndActOnTheOneTheyAreOn() = runTest {
        val model = watching()

        assertEquals(InboxKey.Ignored, model.key(Command.OpenIssue))
        model.key(Command.SelectNext)
        model.key(Command.SelectNext)
        assertEquals("2", model.state.value.cursor)

        model.key(Command.InboxToggleUnread)
        assertEquals("read 2 false", inbox.asked.last())

        model.key(Command.SelectPrevious)
        assertEquals("1", assertIs<InboxKey.Open>(model.key(Command.OpenIssue)).row.notice.id)

        // Snoozing asks until when, among the notification's actions.
        model.key(Command.InboxSnooze)
        assertEquals("1", model.state.value.acting?.notice?.id)
        assertEquals(InboxKey.Ignored, model.key(Command.SelectNext))
        model.actOn(null)

        model.key(Command.ClearSelection)
        assertNull(model.state.value.cursor)
    }

    @Test
    fun theCursorFollowsFocus() = runTest {
        val model = watching()

        model.point(model.state.value.rows.last())

        assertEquals("2", model.state.value.cursor)
    }
}
