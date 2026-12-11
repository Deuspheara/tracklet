package app.tavren.tracklet.feature.inbox

import androidx.lifecycle.ViewModel
import androidx.lifecycle.viewModelScope
import app.tavren.tracklet.data.Announcement
import app.tavren.tracklet.data.Announcements
import app.tavren.tracklet.data.DirectoryRepository
import app.tavren.tracklet.data.InboxRepository
import app.tavren.tracklet.data.PushRepository
import app.tavren.tracklet.model.Directory
import app.tavren.tracklet.model.Failure
import app.tavren.tracklet.model.Inbox
import app.tavren.tracklet.model.InboxView
import app.tavren.tracklet.model.Notice
import app.tavren.tracklet.model.NoticeKind
import app.tavren.tracklet.model.Person
import app.tavren.tracklet.model.TrackletException
import app.tavren.tracklet.presentation.SharedWords
import app.tavren.tracklet.presentation.commands.Command
import app.tavren.tracklet.presentation.selection.moveCursor
import kotlinx.coroutines.flow.MutableStateFlow
import kotlinx.coroutines.flow.SharingStarted
import kotlinx.coroutines.flow.combine
import kotlinx.coroutines.flow.stateIn
import kotlinx.coroutines.flow.update
import kotlinx.coroutines.launch

/** One notification, with who it came from. */
data class NoticeRow(val notice: Notice, val actor: Person?) {
    /** "ENG-12: Fix the thing", or the document's name. */
    val heading: String
        get() = notice.issue?.let { "${it.identifier}: ${it.title}" } ?: notice.title

    val reason: String
        get() {
            val who = actor?.name ?: SharedWords.noticeSomeone
            return when (notice.kind) {
                NoticeKind.Assigned -> SharedWords.noticeAssigned(who)
                NoticeKind.Mentioned -> SharedWords.noticeMentioned(who)
                NoticeKind.Status -> SharedWords.noticeStatus(who)
                NoticeKind.Comment -> SharedWords.noticeComment(who)
                NoticeKind.Reminder -> SharedWords.noticeReminder
                NoticeKind.Reaction -> SharedWords.noticeReaction(who)
                NoticeKind.Document -> SharedWords.noticeDocument(who)
                NoticeKind.Other -> SharedWords.noticeUpdated(who)
            }
        }
}

data class InboxState(
    val rows: List<NoticeRow> = emptyList(),
    val unread: Int = 0,
    val view: InboxView = InboxView(),
    /** How many the choice of kinds leaves out. */
    val filteredOut: Int = 0,
    /** When the newest notification there is was made, shown or not. */
    val newest: Long? = null,
    /** The notification whose actions are open. */
    val acting: NoticeRow? = null,
    val filtering: Boolean = false,
    /** Push notifications can be had and have not been turned down. */
    val offersPush: Boolean = false,
    val loading: Boolean = true,
    val refreshing: Boolean = false,
    val failure: Failure? = null,
    /** The notification the keyboard is on, if it has been used. */
    val cursor: String? = null,
    /** The notification last opened, which a wide window marks beside its issue. */
    val open: String? = null
)

/** What a key asked of the inbox that its screen does. */
sealed interface InboxKey {
    /** Done, or nothing to do: the key is used. */
    data object Done : InboxKey

    /** Not the inbox's: the key goes on. */
    data object Ignored : InboxKey

    data class Open(val row: NoticeRow) : InboxKey

    data object Compose : InboxKey

    /** The list of shortcuts. */
    data object Help : InboxKey
}

/** What is open or under way, which is not kept. */
private data class Here(
    val cursor: String? = null,
    val open: String? = null,
    val actingOn: String? = null,
    val filtering: Boolean = false,
    val refreshing: Boolean = false,
    val failure: Failure? = null
)

private fun present(kept: Inbox?, names: Directory?, view: InboxView, here: Here): InboxState {
    val items = kept?.items.orEmpty()
    var listed = items.filter { view.showSnoozed || it.snoozedUntil == null }
    if (!view.showRead) listed = listed.filterNot { it.read }
    val wanted = listed.filter { view.kinds.isEmpty() || it.kind in view.kinds }
    // The server's order is newest first; a stable sort keeps it within each half.
    val ordered = if (view.unreadFirst) wanted.sortedBy { it.read } else wanted
    val rows = ordered.map { NoticeRow(it, names?.person(it.actorId)) }
    return InboxState(
        rows = rows,
        unread = kept?.unread ?: 0,
        view = view,
        filteredOut = listed.size - wanted.size,
        newest = items.maxOfOrNull { it.createdAt },
        acting = rows.firstOrNull { it.notice.id == here.actingOn },
        filtering = here.filtering,
        loading = kept == null && here.failure == null,
        refreshing = here.refreshing,
        failure = here.failure,
        cursor = here.cursor?.takeIf { id -> rows.any { it.notice.id == id } },
        open = here.open
    )
}

class InboxViewModel(
    private val inbox: InboxRepository,
    directory: DirectoryRepository,
    private val announcements: Announcements,
    private val push: PushRepository
) : ViewModel() {
    private val here = MutableStateFlow(Here())

    val state = combine(inbox.inbox, directory.directory, inbox.view, here, ::present)
        .combine(push.offered) { shown, offered -> shown.copy(offersPush = offered) }
        .stateIn(viewModelScope, SharingStarted.WhileSubscribed(5_000), InboxState())

    fun shown() = ask { inbox.refresh(force = false) }

    fun refresh() {
        here.update { it.copy(refreshing = true) }
        ask { inbox.refresh(force = true) }
    }

    fun choose(view: InboxView) {
        viewModelScope.launch { inbox.choose(view) }
    }

    /** A key's command, where nothing lies over the inbox. */
    fun key(command: Command): InboxKey {
        val shown = state.value
        if (shown.acting != null || shown.filtering) return InboxKey.Ignored
        val order = shown.rows.map { it.notice.id }
        val row = shown.rows.firstOrNull { it.notice.id == shown.cursor }
        return when {
            command == Command.CreateIssue -> InboxKey.Compose

            command == Command.OpenHelp -> InboxKey.Help

            command == Command.SelectNext || command == Command.SelectPrevious -> {
                if (order.isEmpty()) return InboxKey.Ignored
                val next = moveCursor(order, shown.cursor, if (command == Command.SelectNext) 1 else -1)
                here.update { it.copy(cursor = next) }
                InboxKey.Done
            }

            command == Command.ClearSelection && row != null -> {
                here.update { it.copy(cursor = null) }
                InboxKey.Done
            }

            row == null -> InboxKey.Ignored

            command == Command.OpenIssue -> InboxKey.Open(row)

            command == Command.InboxToggleUnread -> {
                setRead(row, !row.notice.read)
                InboxKey.Done
            }

            // Snoozing asks until when: the actions hold the choices.
            command == Command.InboxSnooze || command == Command.OpenIssueMenu -> {
                actOn(row)
                InboxKey.Done
            }

            else -> InboxKey.Ignored
        }
    }

    /** The keyboard's focus came to a row: the cursor follows it. */
    fun point(row: NoticeRow) = here.update { it.copy(cursor = row.notice.id) }

    fun actOn(row: NoticeRow?) = here.update { it.copy(actingOn = row?.notice?.id) }

    fun filter(open: Boolean) = here.update { it.copy(filtering = open) }

    /** The notification was opened, which reads it. */
    fun opened(row: NoticeRow) {
        here.update { it.copy(open = row.notice.id) }
        if (!row.notice.read) change { inbox.setRead(row.notice.id, true) }
    }

    fun setRead(row: NoticeRow, read: Boolean) = change { inbox.setRead(row.notice.id, read) }

    fun archive(row: NoticeRow) = change {
        inbox.archive(row.notice.id)
        announcements.say(Announcement(SharedWords.noticeDeleted, SharedWords.noticeUndo) { inbox.restore(row.notice) })
    }

    fun snooze(row: NoticeRow, until: Long) = change {
        inbox.snooze(row.notice.id, until)
        val before = row.notice.snoozedUntil
        announcements.say(
            Announcement(SharedWords.noticeSnoozed, SharedWords.noticeUndo) {
                inbox.snooze(row.notice.id, before)
            }
        )
    }

    fun unsnooze(row: NoticeRow) = change { inbox.snooze(row.notice.id, null) }

    fun turnOnPush() = push.ask()

    fun declinePush() = push.decline()

    fun readAll() {
        val newest = state.value.newest ?: return
        change { inbox.readAll(newest) }
    }

    private fun change(act: suspend () -> Unit) {
        actOn(null)
        viewModelScope.launch { act() }
    }

    private fun ask(request: suspend () -> Unit) {
        viewModelScope.launch {
            val failure = try {
                request()
                null
            } catch (failed: TrackletException) {
                failed.failure
            }
            here.update { it.copy(refreshing = false, failure = failure) }
        }
    }
}
