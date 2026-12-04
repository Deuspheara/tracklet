package app.tavren.tracklet.feature.issues.page

import app.tavren.tracklet.model.Activity
import app.tavren.tracklet.model.Comment
import app.tavren.tracklet.model.DescriptionVersion
import app.tavren.tracklet.model.IssueDetail
import app.tavren.tracklet.presentation.formatDay
import app.tavren.tracklet.presentation.today

/** One entry of an issue's activity. */
sealed interface FeedItem {
    val key: String

    data class Created(val by: String, val at: Long) : FeedItem {
        override val key = "created"
    }

    data class Event(val activity: Activity) : FeedItem {
        override val key = "event-${activity.id}"
    }

    /** A stretch of one person's edits to the description. */
    data class Edited(val version: DescriptionVersion) : FeedItem {
        override val key = "description-${version.id}"
    }

    /** A comment and its replies. */
    data class Thread(val comment: Comment, val replies: List<Comment>) : FeedItem {
        override val key = "comment-${comment.id}"
    }
}

/** The creation, then recorded changes and threads of comments in time order. */
fun feedOf(page: IssueDetail): List<FeedItem> {
    val ids = page.comments.mapTo(mutableSetOf()) { it.id }
    val (replies, starts) = page.comments.partition { it.parentId != null && it.parentId in ids }
    val answers = replies.groupBy { it.parentId }
    val threads = starts.map { it.createdAt to FeedItem.Thread(it, answers[it.id].orEmpty()) }
    val events = page.activity.map { it.createdAt to FeedItem.Event(it) }
    // The version kept from before the first edit is what the issue was created with, at its creation.
    val edits = page.descriptionVersions.filter { it.createdAt > page.issue.createdAt }
        .map { it.updatedAt to FeedItem.Edited(it) }
    val rest = (events + edits + threads).sortedBy { it.first }.map { it.second }
    return listOf(FeedItem.Created(page.issue.creatorId, page.issue.createdAt)) + rest
}

/** What a version of the description did, to be read after the name of who wrote it. */
fun edited(version: DescriptionVersion): String = "edited the description · +${version.added} −${version.removed}"

/** What a recorded change did, to be read after the name of who did it. */
fun describe(change: Activity, today: Long = today()): String {
    val (field, from, to) = Triple(change.field, change.from, change.to)
    val what = when (field) {
        "state_id" -> "status"
        "project_id" -> "project"
        "cycle_id" -> "cycle"
        "parent_id" -> "parent"
        "due_date" -> "due date"
        "delegate_agent_id" -> "delegate"
        else -> field.replace('_', ' ')
    }
    fun said(value: String) = if (field ==
        "due_date"
    ) {
        value.toLongOrNull()?.let { formatDay(it, today) } ?: value
    } else {
        value
    }
    return when {
        field == "state_id" -> "moved from ${from ?: "none"} to ${to ?: "none"}"

        field == "assignee_id" -> when (to) {
            null -> "removed the assignee"
            change.actorName -> "self-assigned the issue"
            else -> "assigned the issue to $to"
        }

        field == "title" -> "renamed the issue to “$to”"

        field == "label_ids" -> if (to.isNullOrEmpty()) "removed the labels" else "set the labels to $to"

        to == null -> "removed the $what"

        from != null -> "changed $what from ${said(from)} to ${said(to)}"

        else -> "set $what to ${said(to)}"
    }
}
