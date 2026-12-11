/** How the choices and kinds of lists, projects and notifications are called. */
package app.tavren.tracklet.presentation

import app.tavren.tracklet.model.Completed
import app.tavren.tracklet.model.FavoriteKind
import app.tavren.tracklet.model.Grouping
import app.tavren.tracklet.model.Health
import app.tavren.tracklet.model.NoticeKind
import app.tavren.tracklet.model.Ordering
import app.tavren.tracklet.model.ProjectStatus
import app.tavren.tracklet.model.StateKind

fun Completed.label(): String = when (this) {
    Completed.All -> "All"
    Completed.Week -> "Past week"
    Completed.Month -> "Past month"
    Completed.None -> "None"
}

fun Ordering.label(): String = when (this) {
    Ordering.Updated -> "Last updated"
    Ordering.Created -> "Newest"
    Ordering.Due -> "Due date"
    else -> name
}

fun Grouping.label(): String = if (this == Grouping.None) "No grouping" else name

fun StateKind.label(): String = if (this == StateKind.Started) "In progress" else name

/** The properties a list changes without opening the issue. */
val quickProperties = listOf(
    IssueProperty.Status,
    IssueProperty.Priority,
    IssueProperty.Assignee,
    IssueProperty.Labels,
    IssueProperty.Project,
    IssueProperty.Due
)

fun NoticeKind.label(): String = when (this) {
    NoticeKind.Assigned -> SharedWords.kindAssigned
    NoticeKind.Mentioned -> SharedWords.kindMentioned
    NoticeKind.Status -> SharedWords.kindStatus
    NoticeKind.Comment -> SharedWords.kindComment
    NoticeKind.Reminder -> SharedWords.kindReminder
    NoticeKind.Reaction -> SharedWords.kindReaction
    NoticeKind.Document -> SharedWords.kindDocument
    NoticeKind.Other -> SharedWords.kindOther
}

/** What one thing that can be opened is, in a word. */
fun FavoriteKind.label(): String = when (this) {
    FavoriteKind.Project -> SharedWords.foundProject
    FavoriteKind.View -> SharedWords.foundView
    FavoriteKind.Team -> SharedWords.foundTeam
    FavoriteKind.Issue -> SharedWords.foundIssue
}

fun ProjectStatus.label(): String = when (this) {
    ProjectStatus.Backlog -> SharedWords.statusBacklog
    ProjectStatus.Planned -> SharedWords.statusPlanned
    ProjectStatus.InProgress -> SharedWords.statusInProgress
    ProjectStatus.Completed -> SharedWords.statusCompleted
    ProjectStatus.Canceled -> SharedWords.statusCanceled
}

/** The status glyph that stands for how far a project is. */
fun ProjectStatus.glyph(): StateKind = when (this) {
    ProjectStatus.Backlog -> StateKind.Backlog
    ProjectStatus.Planned -> StateKind.Todo
    ProjectStatus.InProgress -> StateKind.Started
    ProjectStatus.Completed -> StateKind.Done
    ProjectStatus.Canceled -> StateKind.Canceled
}

fun Health.label(): String = when (this) {
    Health.OnTrack -> SharedWords.healthOnTrack
    Health.AtRisk -> SharedWords.healthAtRisk
    Health.OffTrack -> SharedWords.healthOffTrack
}
