package app.tavren.tracklet.feature.issues.page

import app.tavren.tracklet.model.Activity
import app.tavren.tracklet.model.Comment
import app.tavren.tracklet.model.DescriptionVersion
import app.tavren.tracklet.model.IssueDetail
import app.tavren.tracklet.presentation.SharedWords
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
fun edited(version: DescriptionVersion): String = SharedWords.feedEdited(version.added, version.removed)

/** What an activity entry about linked code says, as the web app words it. */
private fun gitEvent(event: String?, link: String): String = when (event) {
    "merged" -> if (link.startsWith("commit ")) {
        SharedWords.feedReachedDefault(link)
    } else {
        SharedWords.feedMerged(link)
    }

    "closed" -> SharedWords.feedClosed(link)

    "reopened" -> SharedWords.feedReopened(link)

    "ready" -> SharedWords.feedReady(link)

    "draft" -> SharedWords.feedDraft(link)

    else -> SharedWords.feedLinked(link)
}

/** What a recorded change did, to be read after the name of who did it. */
fun describe(change: Activity, today: Long = today()): String {
    val (field, from, to) = Triple(change.field, change.from, change.to)
    val what = when (field) {
        "state_id" -> SharedWords.whatStatus
        "project_id" -> SharedWords.whatProject
        "cycle_id" -> SharedWords.whatCycle
        "parent_id" -> SharedWords.whatParent
        "due_date" -> SharedWords.whatDueDate
        "delegate_agent_id" -> SharedWords.whatDelegate
        "priority" -> SharedWords.whatPriority
        "estimate" -> SharedWords.whatEstimate
        "milestone_id" -> SharedWords.whatMilestone
        else -> field.replace('_', ' ')
    }
    fun said(value: String) = when (field) {
        "due_date" -> value.toLongOrNull()?.let { formatDay(it, today) } ?: value
        "priority" -> priorityNamed(value)
        else -> value
    }
    return when {
        // The server writes `github` for GitHub and `external` for every other forge: `from` is
        // what happened, `to` names the pull request, branch or commit.
        field == "github" || field == "external" -> gitEvent(from, to.orEmpty())

        field == "state_id" -> SharedWords.feedMoved(from ?: SharedWords.pageNone, to ?: SharedWords.pageNone)

        field == "assignee_id" -> when (to) {
            null -> SharedWords.feedRemovedAssignee
            change.actorName -> SharedWords.feedSelfAssigned
            else -> SharedWords.feedAssigned(to)
        }

        field == "title" -> SharedWords.feedRenamed(to.orEmpty())

        field == "label_ids" -> if (to.isNullOrEmpty()) SharedWords.feedRemovedLabels else SharedWords.feedLabels(to)

        to == null -> SharedWords.feedRemoved(what)

        from != null -> SharedWords.feedChanged(what, said(from), said(to))

        else -> SharedWords.feedSet(what, said(to))
    }
}

/** The server records a priority by its English name; one we do not know is shown as sent. */
private fun priorityNamed(sent: String): String = when (sent) {
    "No priority" -> SharedWords.priorityNone
    "Urgent" -> SharedWords.priorityUrgent
    "High" -> SharedWords.priorityHigh
    "Medium" -> SharedWords.priorityMedium
    "Low" -> SharedWords.priorityLow
    else -> sent
}
