/**
 * What the phone shows: the server's last answers with the changes still waiting to be sent laid
 * over them. Nothing here is written back, so a refused change disappears by itself.
 */
package app.tavren.tracklet.data

import app.tavren.tracklet.database.CachedList
import app.tavren.tracklet.model.Change
import app.tavren.tracklet.model.Completed
import app.tavren.tracklet.model.Directory
import app.tavren.tracklet.model.Issue
import app.tavren.tracklet.model.IssueFilter
import app.tavren.tracklet.model.IssueGroup
import app.tavren.tracklet.model.IssueQuery
import app.tavren.tracklet.model.NewIssue
import app.tavren.tracklet.model.PendingChange
import app.tavren.tracklet.model.StateKind
import app.tavren.tracklet.model.applyTo

/** A list as a screen shows it. */
data class IssueList(
    val issues: List<Issue> = emptyList(),
    val groups: List<IssueGroup> = emptyList(),
    val total: Int = 0,
    val hasMore: Boolean = false,
    /** An answer was received at some time: an empty list is really empty. */
    val loaded: Boolean = false,
    /** Ids of issues with changes still waiting to be sent. */
    val waiting: Set<String> = emptySet()
)

/** The issue a draft will be, as far as the phone can tell. */
internal fun NewIssue.asIssue(me: String, at: Long, directory: Directory?): Issue = Issue(
    id = id,
    identifier = "",
    title = title,
    teamId = teamId,
    stateId = stateId ?: directory?.team(teamId)?.startingState?.id.orEmpty(),
    priority = priority,
    assigneeId = assigneeId,
    delegateId = delegateId,
    creatorId = me,
    labelIds = labelIds,
    projectId = projectId,
    estimate = estimate,
    dueOn = dueOn,
    parentId = parentId,
    createdAt = at,
    updatedAt = at
)

/** Whether the server would list `issue` for this question, as far as its own fields say. */
private fun IssueQuery.admits(issue: Issue, directory: Directory?): Boolean {
    // What a saved view lists is the server's to say: its filter is not read here.
    if (saved != null) return true
    return (assignee == null || issue.assigneeId == assignee) &&
        (creator == null || issue.creatorId == creator) &&
        (team == null || issue.teamId == team) &&
        (project == null || issue.projectId == project) &&
        (cycle == null || issue.cycleId == cycle) &&
        (view.subIssues || issue.parentId == null) &&
        (view.completed != Completed.None || directory?.state(issue.stateId)?.kind !in finished) &&
        filter.admits(issue, directory)
}

private val finished = setOf(StateKind.Done, StateKind.Canceled)

private fun IssueFilter.admits(issue: Issue, directory: Directory?): Boolean {
    // A status the phone does not know yet is not held against the issue.
    val kind = directory?.state(issue.stateId)?.kind
    return (statuses.isEmpty() || kind == null || kind in statuses) &&
        (priorities.isEmpty() || issue.priority in priorities) &&
        (labelIds.isEmpty() || issue.labelIds.any { it in labelIds }) &&
        (projectIds.isEmpty() || issue.projectId in projectIds) &&
        (assigneeIds.isEmpty() || (issue.assigneeId ?: IssueFilter.UNASSIGNED) in assigneeIds)
}

internal fun overlaid(
    kept: CachedList?,
    query: IssueQuery,
    pending: List<PendingChange>,
    me: String,
    directory: Directory?
): IssueList {
    val rows = LinkedHashMap<String, Issue>()
    val waiting = mutableSetOf<String>()
    // Newest first, above what the server listed.
    pending.asReversed().forEach { waitingChange ->
        val draft = (waitingChange.change as? Change.CreateIssue)?.draft ?: return@forEach
        val issue = draft.asIssue(me, waitingChange.at, directory)
        if (query.text == null && query.saved == null && query.admits(issue, directory)) {
            rows[issue.id] = issue
            waiting += issue.id
        }
    }
    kept?.issues?.forEach { if (it.id !in rows) rows[it.id] = it }
    pending.forEach { waitingChange ->
        when (val change = waitingChange.change) {
            is Change.EditIssue -> rows[change.issueId]?.let {
                rows[change.issueId] = change.edit.applyTo(it)
                waiting += change.issueId
            }

            // Put away or deleted: no longer listed.
            is Change.ArchiveIssue -> if (change.archived) rows.remove(change.issueId)

            is Change.TrashIssue -> if (change.trashed) rows.remove(change.issueId)

            else -> Unit
        }
    }
    val shown = rows.values.filter { query.admits(it, directory) }
    return IssueList(
        issues = shown,
        groups = kept?.groups.orEmpty(),
        total = kept?.total ?: shown.size,
        hasMore = kept?.nextCursor != null,
        loaded = kept != null,
        waiting = waiting
    )
}
