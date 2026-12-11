package app.tavren.tracklet.model

import kotlinx.serialization.SerialName
import kotlinx.serialization.Serializable

/** One property of an issue, set to a new value. A null clears it. */
@Serializable
sealed interface IssueEdit {
    @Serializable
    @SerialName("title")
    data class Title(val title: String) : IssueEdit

    @Serializable
    @SerialName("state")
    data class State(val stateId: String) : IssueEdit

    @Serializable
    @SerialName("priority")
    data class SetPriority(val priority: Priority) : IssueEdit

    @Serializable
    @SerialName("assignee")
    data class Assignee(val userId: String?) : IssueEdit

    @Serializable
    @SerialName("delegate")
    data class Delegate(val agentId: String?) : IssueEdit

    @Serializable
    @SerialName("labels")
    data class Labels(val labelIds: List<String>) : IssueEdit

    @Serializable
    @SerialName("project")
    data class InProject(val projectId: String?) : IssueEdit

    @Serializable
    @SerialName("cycle")
    data class InCycle(val cycleId: String?) : IssueEdit

    @Serializable
    @SerialName("estimate")
    data class Estimate(val points: Int?) : IssueEdit

    @Serializable
    @SerialName("due")
    data class Due(val day: Long?) : IssueEdit

    /** The issue it is a sub-issue of; null for a top-level one. */
    @Serializable
    @SerialName("parent")
    data class Parent(val parentId: String?) : IssueEdit

    /** The milestone of the issue's project. */
    @Serializable
    @SerialName("milestone")
    data class Milestone(val milestoneId: String?) : IssueEdit
}

/** `issue` as it reads once the edit is made. */
fun IssueEdit.applyTo(issue: Issue): Issue = when (this) {
    is IssueEdit.Title -> issue.copy(title = title)

    is IssueEdit.State -> issue.copy(stateId = stateId)

    is IssueEdit.SetPriority -> issue.copy(priority = priority)

    is IssueEdit.Assignee -> issue.copy(assigneeId = userId)

    is IssueEdit.Delegate -> issue.copy(delegateId = agentId)

    is IssueEdit.Labels -> issue.copy(labelIds = labelIds)

    // A milestone belongs to its project.
    is IssueEdit.InProject ->
        issue.copy(projectId = projectId, milestoneId = issue.milestoneId.takeIf { projectId == issue.projectId })

    is IssueEdit.InCycle -> issue.copy(cycleId = cycleId)

    is IssueEdit.Estimate -> issue.copy(estimate = points)

    is IssueEdit.Due -> issue.copy(dueOn = day)

    is IssueEdit.Parent -> issue.copy(parentId = parentId)

    is IssueEdit.Milestone -> issue.copy(milestoneId = milestoneId)
}

/** Something done on the phone that the server has to be told. */
@Serializable
sealed interface Change {
    @Serializable
    @SerialName("edit-issue")
    data class EditIssue(val issueId: String, val edit: IssueEdit) : Change

    @Serializable
    @SerialName("create-issue")
    data class CreateIssue(val draft: NewIssue) : Change

    @Serializable
    @SerialName("comment")
    data class AddComment(
        val issueId: String,
        val commentId: String,
        val lines: List<Line>,
        val parentId: String? = null
    ) : Change

    @Serializable
    @SerialName("edit-comment")
    data class EditComment(val issueId: String, val commentId: String, val lines: List<Line>) : Change

    @Serializable
    @SerialName("delete-comment")
    data class DeleteComment(val issueId: String, val commentId: String) : Change

    /** Send a file to an issue; what it holds is kept on the phone under `attachmentId`. */
    @Serializable
    @SerialName("attach")
    data class Attach(
        val issueId: String,
        val attachmentId: String,
        val filename: String,
        val contentType: String,
        val size: Long
    ) : Change

    /** Have, or no longer have, your own reaction. */
    @Serializable
    @SerialName("react")
    data class React(val issueId: String, val emoji: String, val on: Boolean, val commentId: String? = null) : Change

    /** Put the issue away without deleting it, or bring it back. */
    @Serializable
    @SerialName("archive-issue")
    data class ArchiveIssue(val issueId: String, val archived: Boolean) : Change

    /** Delete the issue, which the server keeps for a while, or restore it. */
    @Serializable
    @SerialName("trash-issue")
    data class TrashIssue(val issueId: String, val trashed: Boolean) : Change

    /** Say that the issue is `kind` of `other`. */
    @Serializable
    @SerialName("relate")
    data class Relate(val issueId: String, val kind: RelationKind, val other: IssueLink) : Change

    @Serializable
    @SerialName("unrelate")
    data class Unrelate(val issueId: String, val relationId: String) : Change

    /** Be reminded of the issue at `at`, in milliseconds. */
    @Serializable
    @SerialName("remind")
    data class Remind(val issueId: String, val at: Long) : Change

    /** Drop the reminder `reminderId`. */
    @Serializable
    @SerialName("forget-reminder")
    data class ForgetReminder(val issueId: String, val reminderId: String) : Change

    /** Follow what happens to the issue, or stop. */
    @Serializable
    @SerialName("subscribe")
    data class Subscribe(val issueId: String, val subscribed: Boolean) : Change

    @Serializable
    @SerialName("read-notice")
    data class ReadNotice(val noticeId: String, val read: Boolean) : NoticeChange

    @Serializable
    @SerialName("archive-notice")
    data class ArchiveNotice(val noticeId: String) : NoticeChange

    /** A null `until` brings it back. */
    @Serializable
    @SerialName("snooze-notice")
    data class SnoozeNotice(val noticeId: String, val until: Long?) : NoticeChange

    /** Bring back a notification that was deleted; `notice` is as it was, to show it at once. */
    @Serializable
    @SerialName("restore-notice")
    data class RestoreNotice(val notice: Notice) : NoticeChange

    /** Keep something at hand, or let go of it. */
    @Serializable
    @SerialName("favorite")
    data class SetFavorite(val favorite: Favorite, val kept: Boolean) : ShortcutChange

    /** Give a project a place in the bar, or with null take it out. */
    @Serializable
    @SerialName("bar-project")
    data class SetBarProject(val projectId: String?) : ShortcutChange

    /** Mail notifications this way from now on. */
    @Serializable
    @SerialName("mail-prefs")
    data class SetMailPrefs(val prefs: MailPrefs) : Change

    /** Read what had arrived by `through`, in milliseconds: what came since was not seen. */
    @Serializable
    @SerialName("read-notices")
    data class ReadNotices(val through: Long) : NoticeChange
}

/** A change to what is kept at hand. */
@Serializable
sealed interface ShortcutChange : Change

/** What is kept at hand once `change` is made. */
fun Shortcuts.after(change: ShortcutChange): Shortcuts = when (change) {
    is Change.SetFavorite -> keeping(change.favorite, change.kept)
    is Change.SetBarProject -> copy(bar = change.projectId)
}

/** A change to the inbox. */
@Serializable
sealed interface NoticeChange : Change

/**
 * A change waiting to be sent. `id` is its idempotency key: however often it is sent, the server
 * makes it once. `at` is when it was made, in milliseconds.
 */
@Serializable
data class PendingChange(val id: String, val change: Change, val at: Long)
