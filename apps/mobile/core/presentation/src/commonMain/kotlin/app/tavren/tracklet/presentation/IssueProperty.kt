package app.tavren.tracklet.presentation

import app.tavren.tracklet.model.Priority

/** A property of an issue that is chosen from a list. */
enum class IssueProperty(val title: String) {
    Status("Status"),
    Priority("Priority"),
    Assignee("Assignee"),
    Agent("Agent"),
    Labels("Labels"),
    Project("Project"),
    Cycle("Cycle"),
    Milestone("Milestone"),
    Estimate("Estimate"),
    Due("Due date")
}

fun Priority.label(): String = if (this == Priority.None) "No priority" else name
