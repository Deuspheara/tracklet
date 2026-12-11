package app.tavren.tracklet.data

import app.tavren.tracklet.database.Kept
import app.tavren.tracklet.model.Change
import app.tavren.tracklet.model.IssueEdit
import app.tavren.tracklet.model.IssueQuery
import app.tavren.tracklet.model.MailPrefs
import app.tavren.tracklet.model.NewAttachment
import app.tavren.tracklet.model.NoticeChange
import app.tavren.tracklet.model.PendingChange
import app.tavren.tracklet.model.ShortcutChange
import app.tavren.tracklet.model.Shortcuts
import app.tavren.tracklet.model.TrackletException
import app.tavren.tracklet.model.after
import app.tavren.tracklet.model.applyTo
import app.tavren.tracklet.network.TrackletApi
import kotlinx.coroutines.flow.first
import kotlinx.serialization.json.Json

/** Tells the server one change, and keeps what it answers. */
class ChangeSender(private val api: TrackletApi, private val watched: Watched, private val fetches: Fetches) {
    /** `onScreen`: the app is in `place`, whose lists are therefore the ones watched. */
    internal suspend fun send(place: Place, pending: PendingChange, onScreen: Boolean) {
        val workspace = place.workspace
        val store = place.store
        val key = pending.id
        when (val change = pending.change) {
            is Change.EditIssue -> edit(place, change, key)

            is Change.ArchiveIssue -> {
                api.setArchived(workspace, change.issueId, change.archived, key)
                if (change.archived) store.unlist(change.issueId)
                moved(place, onScreen)
            }

            is Change.TrashIssue -> {
                val page = api.setTrashed(workspace, change.issueId, change.trashed, key)
                store.saveDetail(page, fetches.time())
                if (change.trashed) store.unlist(change.issueId)
                moved(place, onScreen)
            }

            is Change.Relate -> store.saveDetail(
                api.relate(workspace, change.issueId, change.kind, change.other.id, key),
                fetches.time()
            )

            is Change.Unrelate -> store.saveDetail(
                api.unrelate(workspace, change.issueId, change.relationId, key),
                fetches.time()
            )

            is Change.Remind -> api.setReminder(workspace, place.account, change.issueId, change.at, key)

            is Change.ForgetReminder -> api.forgetReminder(workspace, change.reminderId, key)

            is Change.Subscribe -> subscribe(place, change, pending.at, key, onScreen)

            is Change.CreateIssue -> {
                store.saveIssues(listOf(api.createIssue(workspace, change.draft, key)))
                // Fetched while the draft still shows, so that the row does not blink out.
                // A new issue may belong to any list on screen.
                if (onScreen) watched.lists().forEach { query -> reload(place, query) }
            }

            is Change.AddComment -> store.saveDetail(
                api.addComment(workspace, change.issueId, change.commentId, change.lines, change.parentId, key),
                fetches.time()
            )

            is Change.EditComment -> store.saveDetail(
                api.editComment(workspace, change.issueId, change.commentId, change.lines, key),
                fetches.time()
            )

            is Change.DeleteComment -> store.saveDetail(
                api.deleteComment(workspace, change.issueId, change.commentId, key),
                fetches.time()
            )

            is Change.Attach -> attach(place, change, key)

            is Change.React -> {
                // The server toggles: nothing to send when it already stands as wanted.
                val page = store.detail(change.issueId).first()
                val reactions = if (change.commentId == null) {
                    page?.reactions
                } else {
                    page?.comments?.firstOrNull { it.id == change.commentId }?.reactions
                }
                val mine = reactions?.any { it.emoji == change.emoji && it.mine } ?: !change.on
                if (mine != change.on) {
                    store.saveDetail(
                        api.toggleReaction(workspace, change.issueId, change.emoji, change.commentId, key),
                        fetches.time()
                    )
                }
            }

            is Change.SetMailPrefs -> {
                api.setMailPrefs(workspace, place.account, change.prefs, key)
                // Written as chosen: the answer says nothing of the row.
                val kept = Json.encodeToString(MailPrefs.serializer(), change.prefs)
                store.saveAnswer(Kept.MAIL_PREFS, kept, fetches.time())
            }

            is ShortcutChange -> keep(place, change, key)

            is NoticeChange -> tell(place, change, key)
        }
    }

    /** The write answers nothing: the page is asked for, and My issues has its Subscribed list. */
    private suspend fun subscribe(place: Place, change: Change.Subscribe, at: Long, key: String, onScreen: Boolean) {
        val workspace = place.workspace
        api.setSubscription(workspace, place.account, change.issueId, change.subscribed, at, key)
        place.store.saveDetail(api.issue(workspace, change.issueId), fetches.time())
        moved(place, onScreen)
    }

    /** Tell the server what is kept at hand, and keep it as now chosen: the answer does not say. */
    private suspend fun keep(place: Place, change: ShortcutChange, key: String) {
        val workspace = place.workspace
        when (change) {
            is Change.SetFavorite ->
                api.setFavorite(workspace, place.account, change.favorite, change.kept, key)

            is Change.SetBarProject -> api.setBarProject(workspace, place.account, change.projectId, key)
        }
        // Nothing to add to when nothing was received yet: the whole is asked for then.
        val kept = readShortcuts(place.store.answer(Kept.SHORTCUTS).first()) ?: return
        val next = Json.encodeToString(Shortcuts.serializer(), kept.after(change))
        place.store.saveAnswer(Kept.SHORTCUTS, next, fetches.time())
    }

    /** Tell the server of the inbox, and keep the inbox it answers with. */
    private suspend fun tell(place: Place, change: NoticeChange, key: String) {
        val workspace = place.workspace
        val inbox = when (change) {
            is Change.ReadNotice -> api.readNotice(workspace, change.noticeId, change.read, key)

            is Change.ArchiveNotice -> api.archiveNotice(workspace, change.noticeId, key)

            is Change.SnoozeNotice -> api.snoozeNotice(workspace, change.noticeId, change.until, key)

            is Change.ReadNotices -> api.readAllNotices(workspace, change.through, key)

            is Change.RestoreNotice -> {
                api.restoreNotice(workspace, place.account, change.notice.id, key)
                // The answer says nothing of the inbox, which is read while the notice still shows.
                api.inbox(workspace)
            }
        }
        place.store.saveInbox(inbox, fetches.time())
    }

    private suspend fun attach(place: Place, change: Change.Attach, key: String) {
        // Without what it held there is nothing left to send.
        val bytes = place.store.file(change.attachmentId) ?: return
        val file = NewAttachment(
            change.attachmentId,
            change.issueId,
            change.filename,
            change.contentType,
            change.size
        )
        api.attach(place.workspace, file, bytes, key)
        place.store.outdate(Kept.detail(change.issueId))
        place.store.saveDetail(api.issue(place.workspace, change.issueId), fetches.time())
    }

    private suspend fun edit(place: Place, change: Change.EditIssue, key: String) {
        val edit = change.edit
        if (edit is IssueEdit.Milestone) {
            api.setMilestone(place.workspace, change.issueId, edit.milestoneId, key)
            // The answer says nothing of the issue: what was kept takes the change.
            place.store.issue(change.issueId).first()?.let { place.store.saveIssues(listOf(edit.applyTo(it))) }
        } else {
            place.store.saveIssues(listOf(api.editIssue(place.workspace, change.issueId, edit, key)))
        }
    }

    /** An issue came into or left the lists: those on screen are read again, the rest are old. */
    private suspend fun moved(place: Place, onScreen: Boolean) {
        place.store.outdate(Kept.LISTS)
        if (onScreen) watched.lists().forEach { query -> reload(place, query) }
    }

    private suspend fun reload(place: Place, query: IssueQuery) {
        try {
            val page = api.issues(place.workspace, query, cursor = null)
            place.store.saveList(query.key, page, first = true, fetches.time(), keepRest = true)
        } catch (_: TrackletException) {
            // The change was received; the list catches up the next time it is asked for.
        }
    }
}
