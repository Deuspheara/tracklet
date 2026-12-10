/** An issue's page with the changes still waiting to be sent laid over it. */
package app.tavren.tracklet.data

import app.tavren.tracklet.model.Attachment
import app.tavren.tracklet.model.Change
import app.tavren.tracklet.model.Comment
import app.tavren.tracklet.model.Description
import app.tavren.tracklet.model.Directory
import app.tavren.tracklet.model.Issue
import app.tavren.tracklet.model.IssueDetail
import app.tavren.tracklet.model.Line
import app.tavren.tracklet.model.NewIssue
import app.tavren.tracklet.model.PendingChange
import app.tavren.tracklet.model.Reaction
import app.tavren.tracklet.model.Relation
import app.tavren.tracklet.model.applyTo
import app.tavren.tracklet.model.paragraphs

internal fun overlaid(
    kept: IssueDetail?,
    name: String,
    pending: List<PendingChange>,
    me: String,
    directory: Directory?
): IssueDetail? {
    var page = kept ?: pending.firstNotNullOfOrNull { waiting ->
        val draft = (waiting.change as? Change.CreateIssue)?.draft?.takeIf { it.id == name }
        draft?.let {
            IssueDetail(
                issue = it.asIssue(me, waiting.at, directory),
                description = Description(it.written())
            )
        }
    } ?: return null
    pending.forEach { page = page.with(it, me, directory) }
    return page
}

/** The page once the waiting change, if it is about this issue, is made. */
private fun IssueDetail.with(waiting: PendingChange, me: String, directory: Directory?): IssueDetail =
    when (val change = waiting.change) {
        is Change.EditIssue -> if (change.issueId == issue.id) copy(issue = change.edit.applyTo(issue)) else this

        is Change.AddComment -> if (change.issueId == issue.id) commented(change, waiting.at, me) else this

        is Change.React -> if (change.issueId == issue.id) reacted(change) else this

        is Change.Attach -> if (change.issueId == issue.id) attached(change, waiting.at) else this

        is Change.EditComment -> reworded(change.commentId, change.lines)

        is Change.DeleteComment -> without(change.commentId)

        is Change.Subscribe -> if (change.issueId == issue.id) copy(subscribed = change.subscribed) else this

        is Change.TrashIssue -> if (change.issueId == issue.id) copy(deleted = change.trashed) else this

        is Change.Relate -> if (change.issueId == issue.id) related(change, waiting.id) else this

        is Change.Unrelate -> copy(relations = relations.filterNot { it.id == change.relationId })

        is Change.CreateIssue -> if (change.draft.parentId == issue.id) {
            parted(change.draft.asIssue(me, waiting.at, directory))
        } else {
            this
        }

        else -> this
    }

private fun IssueDetail.commented(change: Change.AddComment, at: Long, me: String): IssueDetail =
    if (comments.any { it.id == change.commentId }) {
        this
    } else {
        val comment = Comment(change.commentId, me, at, change.lines, change.parentId, pending = true)
        copy(comments = comments + comment)
    }

/** A relation still to be sent carries the change's own id, by which it can be taken back. */
private fun IssueDetail.related(change: Change.Relate, id: String): IssueDetail =
    if (relations.any { it.kind == change.kind && it.issue.id == change.other.id }) {
        this
    } else {
        copy(relations = relations + Relation(id, change.kind, change.other))
    }

private fun IssueDetail.reworded(commentId: String, lines: List<Line>): IssueDetail = copy(
    comments = comments.map { if (it.id == commentId) it.copy(lines = lines, pending = true) else it }
)

/** Its replies go with it, as the server takes them. */
private fun IssueDetail.without(commentId: String): IssueDetail =
    copy(comments = comments.filterNot { it.id == commentId || it.parentId == commentId })

private fun IssueDetail.attached(change: Change.Attach, at: Long): IssueDetail =
    if (attachments.any { it.id == change.attachmentId }) {
        this
    } else {
        val file = Attachment(change.attachmentId, change.filename, change.contentType, change.size, at)
        copy(attachments = attachments + file)
    }

private fun IssueDetail.parted(child: Issue): IssueDetail =
    if (children.any { it.id == child.id }) this else copy(children = children + child)

private fun IssueDetail.reacted(change: Change.React): IssueDetail = if (change.commentId == null) {
    copy(reactions = reactions.with(change.emoji, change.on))
} else {
    copy(
        comments = comments.map {
            if (it.id == change.commentId) it.copy(reactions = it.reactions.with(change.emoji, change.on)) else it
        }
    )
}

/** The reactions once yours is, or is not, among those of `emoji`. */
private fun List<Reaction>.with(emoji: String, on: Boolean): List<Reaction> {
    val before = firstOrNull { it.emoji == emoji }
        ?: return if (on) this + Reaction(emoji, 1, mine = true) else this
    if (before.mine == on) return this
    val count = before.count + if (on) 1 else -1
    return mapNotNull {
        when {
            it.emoji != emoji -> it
            count == 0 -> null
            else -> it.copy(count = count, mine = on)
        }
    }
}

/** The text of a draft: its rich lines, or its plain words as paragraphs. */
private fun NewIssue.written(): List<Line> =
    lines.ifEmpty { if (description.isBlank()) emptyList() else paragraphs(description) }
