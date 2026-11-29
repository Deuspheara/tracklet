package app.tavren.tracklet.data

import app.tavren.tracklet.model.Change
import app.tavren.tracklet.model.Failure
import app.tavren.tracklet.model.Inbox
import app.tavren.tracklet.model.Notice
import app.tavren.tracklet.model.NoticeKind
import app.tavren.tracklet.model.PendingChange
import kotlin.test.Test
import kotlin.test.assertEquals
import kotlinx.coroutines.ExperimentalCoroutinesApi
import kotlinx.coroutines.flow.first
import kotlinx.coroutines.test.advanceTimeBy
import kotlinx.coroutines.test.runCurrent
import kotlinx.coroutines.test.runTest

private fun notice(id: String, at: Long, read: Boolean = false, snoozedUntil: Long? = null) =
    Notice(id, NoticeKind.Comment, "Issue $id", "g", at, read, snoozedUntil = snoozedUntil)

/** Newest first: two unread, one read, one snoozed until 5 000. */
private val kept = Inbox(
    listOf(
        notice("new", 40),
        notice("old", 30),
        notice("seen", 20, read = true),
        notice("later", 10, snoozedUntil = 5_000)
    ),
    unread = 2,
    snoozed = 1
)

private fun Inbox.after(vararg changes: Change, now: Long = 1_000): Inbox =
    checkNotNull(overlaid(this, changes.mapIndexed { at, change -> PendingChange("$at", change, 0) }, now))

private fun Inbox.said() = Triple(items.map { it.id }, unread, snoozed)

@OptIn(ExperimentalCoroutinesApi::class)
class InboxTest {
    @Test
    fun aDeletedNotificationComesBackWhereItWas() {
        val gone = kept.after(Change.ArchiveNotice("old"))
        assertEquals(Triple(listOf("new", "seen", "later"), 1, 1), gone.said())

        val back = kept.after(Change.ArchiveNotice("old"), Change.RestoreNotice(kept.items[1]))

        assertEquals(kept.said(), back.said())
    }

    @Test
    fun aSnoozedNotificationIsCountedApartUntilItIsBroughtBack() {
        val hidden = kept.after(Change.SnoozeNotice("new", 9_000))
        assertEquals(1 to 2, hidden.unread to hidden.snoozed)
        assertEquals(9_000L, hidden.items.first().snoozedUntil)

        val back = hidden.after(Change.SnoozeNotice("new", null))

        assertEquals(kept.said(), back.said())
    }

    @Test
    fun aSnoozeWhoseTimeHasComeIsOver() {
        val later = kept.after(now = 6_000)

        assertEquals(null, later.items.last().snoozedUntil)
        assertEquals(3 to 0, later.unread to later.snoozed)
    }

    @Test
    fun readingAllLeavesWhatCameSinceAndWhatIsSnoozed() {
        val read = kept.after(Change.ReadNotices(through = 30))

        assertEquals(listOf(false, true, true, false), read.items.map { it.read })
        assertEquals(1, read.unread)
    }

    @Test
    fun whatIsDoneOfflineShowsAtOnceAndIsSentInOrderLater() = runTest {
        val app = App(this)
        app.api.inbox = kept
        app.signIn()
        val inbox = DefaultInboxRepository(app.api, app.places, app.fetches, app.outbox)
        inbox.refresh()
        app.api.failure = Failure.Unreachable
        app.outbox.start()

        inbox.archive("old")
        inbox.restore(kept.items[1])
        inbox.snooze("new", app.now + 1_000)
        inbox.readAll(through = 40)
        runCurrent()

        val shown = checkNotNull(inbox.inbox.first())
        assertEquals(listOf("new", "old", "seen", "later"), shown.items.map { it.id })
        assertEquals(0, shown.unread)

        app.api.asked.clear()
        app.api.failure = null
        app.outbox.retry()
        advanceTimeBy(60_000)
        runCurrent()

        assertEquals(
            listOf("archive old", "restore old", "inbox", "snooze new ${app.now + 1_000}", "read-all 40"),
            app.api.asked
        )
        assertEquals(0, app.outbox.waiting.first())
    }
}
