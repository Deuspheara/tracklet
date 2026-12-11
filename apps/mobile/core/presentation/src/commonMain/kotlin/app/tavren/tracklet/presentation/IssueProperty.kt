package app.tavren.tracklet.presentation

import app.tavren.tracklet.model.Priority

/** A property of an issue that is chosen from a list. */
enum class IssueProperty {
    Status,
    Priority,
    Assignee,
    Agent,
    Labels,
    Project,
    Cycle,
    Milestone,
    Estimate,
    Due;

    val title: String
        get() = when (this) {
            Status -> SharedWords.propertyStatus
            Priority -> SharedWords.propertyPriority
            Assignee -> SharedWords.propertyAssignee
            Agent -> SharedWords.propertyAgent
            Labels -> SharedWords.propertyLabels
            Project -> SharedWords.propertyProject
            Cycle -> SharedWords.propertyCycle
            Milestone -> SharedWords.propertyMilestone
            Estimate -> SharedWords.propertyEstimate
            Due -> SharedWords.propertyDue
        }
}

fun Priority.label(): String = when (this) {
    Priority.None -> SharedWords.priorityNone
    Priority.Urgent -> SharedWords.priorityUrgent
    Priority.High -> SharedWords.priorityHigh
    Priority.Medium -> SharedWords.priorityMedium
    Priority.Low -> SharedWords.priorityLow
}
