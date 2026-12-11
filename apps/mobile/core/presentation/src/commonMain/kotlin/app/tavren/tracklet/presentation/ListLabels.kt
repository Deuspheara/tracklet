/** How the choices and kinds of lists, projects and notifications are called. */
package app.tavren.tracklet.presentation

import app.tavren.tracklet.model.Completed
import app.tavren.tracklet.model.FavoriteKind
import app.tavren.tracklet.model.Grouping
import app.tavren.tracklet.model.Health
import app.tavren.tracklet.model.ImportColumn
import app.tavren.tracklet.model.InsightMeasure
import app.tavren.tracklet.model.ListLayout
import app.tavren.tracklet.model.MyIssuesFilter
import app.tavren.tracklet.model.NoticeKind
import app.tavren.tracklet.model.Ordering
import app.tavren.tracklet.model.ProjectStatus
import app.tavren.tracklet.model.StateKind
import app.tavren.tracklet.model.TileKind

fun Completed.label(): String = when (this) {
    Completed.All -> SharedWords.chooseAll
    Completed.Week -> SharedWords.choosePastWeek
    Completed.Month -> SharedWords.choosePastMonth
    Completed.None -> SharedWords.chooseNone
}

fun Ordering.label(): String = when (this) {
    Ordering.Priority -> SharedWords.propertyPriority
    Ordering.Updated -> SharedWords.chooseLastUpdated
    Ordering.Created -> SharedWords.chooseNewest
    Ordering.Due -> SharedWords.propertyDue
    Ordering.Title -> SharedWords.chooseTitle
    Ordering.Manual -> SharedWords.chooseManual
}

fun Grouping.label(): String = when (this) {
    Grouping.Status -> SharedWords.propertyStatus
    Grouping.Priority -> SharedWords.propertyPriority
    Grouping.Project -> SharedWords.propertyProject
    Grouping.Assignee -> SharedWords.propertyAssignee
    Grouping.Cycle -> SharedWords.propertyCycle
    Grouping.Team -> SharedWords.chooseTeam
    Grouping.None -> SharedWords.chooseNoGrouping
}

/** What a split or lanes can be, where [Grouping.None] is a choice among them. */
fun Grouping?.choice(): String = if (this == null || this == Grouping.None) SharedWords.chooseNone else label()

fun StateKind.label(): String = when (this) {
    StateKind.Backlog -> SharedWords.statusBacklog
    StateKind.Todo -> SharedWords.chooseTodo
    StateKind.Started -> SharedWords.chooseInProgress
    StateKind.Done -> SharedWords.chooseDone
    StateKind.Canceled -> SharedWords.statusCanceled
}

fun ListLayout.label(): String = when (this) {
    ListLayout.List -> SharedWords.chooseList
    ListLayout.Board -> SharedWords.chooseBoard
}

fun MyIssuesFilter.label(): String = when (this) {
    MyIssuesFilter.Assigned -> SharedWords.chooseAssigned
    MyIssuesFilter.Created -> SharedWords.chooseCreated
    MyIssuesFilter.Subscribed -> SharedWords.chooseSubscribed
}

fun InsightMeasure.title(): String = when (this) {
    InsightMeasure.Count -> SharedWords.insightsIssueCount
    InsightMeasure.Estimate -> SharedWords.insightsEstimate
    InsightMeasure.LeadTime -> SharedWords.insightsLeadTime
    InsightMeasure.CycleTime -> SharedWords.insightsCycleTime
}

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

fun TileKind.label(): String = when (this) {
    TileKind.Columns -> SharedWords.dashboardsKindColumns
    TileKind.Trend -> SharedWords.dashboardsKindTrend
    TileKind.Number -> SharedWords.dashboardsKindNumber
}

fun ImportColumn.label(): String = when (this) {
    ImportColumn.Title -> SharedWords.chooseTitle
    ImportColumn.Description -> SharedWords.importDescription
    ImportColumn.Status -> SharedWords.propertyStatus
    ImportColumn.Priority -> SharedWords.propertyPriority
    ImportColumn.Estimate -> SharedWords.propertyEstimate
    ImportColumn.Assignee -> SharedWords.propertyAssignee
    ImportColumn.Labels -> SharedWords.propertyLabels
    ImportColumn.Project -> SharedWords.propertyProject
    ImportColumn.DueDate -> SharedWords.propertyDue
}
