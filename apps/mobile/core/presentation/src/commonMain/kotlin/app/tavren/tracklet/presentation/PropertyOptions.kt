/** The choices of each property of an issue, as the issue page and the new issue sheet offer them. */
package app.tavren.tracklet.presentation

import app.tavren.tracklet.model.Directory
import app.tavren.tracklet.model.Issue
import app.tavren.tracklet.model.IssueEdit
import app.tavren.tracklet.model.Milestone
import app.tavren.tracklet.model.Person
import app.tavren.tracklet.model.Priority
import app.tavren.tracklet.model.StateKind

/** What stands for an option beside its name. */
sealed interface OptionMark {
    data class Status(val kind: StateKind, val name: String) : OptionMark

    data class Urgency(val priority: Priority) : OptionMark

    data class Who(val person: Person) : OptionMark

    /** A label's colour. */
    data class Colour(val color: String) : OptionMark

    /** The property's own glyph, in `color` when the option has one. "No …" is one such. */
    data class Of(val property: IssueProperty, val color: String? = null) : OptionMark
}

data class PropertyOption(
    val key: String,
    val title: String,
    val selected: Boolean,
    val mark: OptionMark,
    /** What choosing it does; null for the one that asks for a date. */
    val edit: IssueEdit?,
    val detail: String? = null
)

/** The options can be many: words typed narrow them. */
val IssueProperty.searched: Boolean
    get() = this == IssueProperty.Assignee || this == IssueProperty.Agent ||
        this == IssueProperty.Labels || this == IssueProperty.Project

/** Several may be chosen: the choices stay until they are closed. */
val IssueProperty.several: Boolean get() = this == IssueProperty.Labels

/**
 * The options of `property` for `issue`, in order, narrowed by `words` where the property is
 * searched. `milestones` are those of the issue's project.
 */
fun propertyOptions(
    property: IssueProperty,
    issue: Issue,
    directory: Directory,
    words: String = "",
    milestones: List<Milestone> = emptyList(),
    today: Long = today()
): List<PropertyOption> = when (property) {
    IssueProperty.Status -> statuses(issue, directory)
    IssueProperty.Priority -> priorities(issue)
    IssueProperty.Assignee, IssueProperty.Agent -> people(property, issue, directory, words)
    IssueProperty.Labels -> labels(issue, directory, words)
    IssueProperty.Project -> projects(issue, directory, words)
    IssueProperty.Cycle -> cycles(issue, directory, today)
    IssueProperty.Milestone -> milestoneChoices(issue, milestones)
    IssueProperty.Estimate -> estimates(issue, directory)
    IssueProperty.Due -> days(issue, today)
}

private fun matches(name: String, words: String) = words.isBlank() || name.contains(words.trim(), ignoreCase = true)

/** "No …" of `property`. */
private fun none(property: IssueProperty, title: String, selected: Boolean, edit: IssueEdit) =
    PropertyOption("none", title, selected, OptionMark.Of(property), edit)

private fun statuses(issue: Issue, directory: Directory) = directory.team(issue.teamId)?.states.orEmpty().map {
    PropertyOption(it.id, it.name, it.id == issue.stateId, OptionMark.Status(it.kind, it.name), IssueEdit.State(it.id))
}

private fun priorities(issue: Issue) = Priority.entries.map {
    PropertyOption(it.name, it.label(), it == issue.priority, OptionMark.Urgency(it), IssueEdit.SetPriority(it))
}

private fun people(property: IssueProperty, issue: Issue, directory: Directory, words: String): List<PropertyOption> {
    val agents = property == IssueProperty.Agent
    val current = if (agents) issue.delegateId else issue.assigneeId
    fun edit(id: String?) = if (agents) IssueEdit.Delegate(id) else IssueEdit.Assignee(id)
    val title = if (agents) SharedWords.propertyNoAgent else SharedWords.propertyNoAssignee
    val nobody = none(property, title, current == null, edit(null)).takeIf { words.isBlank() }
    val found = directory.members(listOf(current))
        .filter { it.isAgent == agents && matches(it.name, words) }
        // Yourself first, then the team's own people.
        .sortedWith(
            compareBy<Person> { it.id != directory.myId }
                .thenBy { it.id !in directory.team(issue.teamId)?.memberIds.orEmpty() }
                .thenBy { it.name.lowercase() }
        )
        .map { PropertyOption(it.id, it.name, it.id == current, OptionMark.Who(it), edit(it.id)) }
    return listOfNotNull(nobody) + found
}

private fun labels(issue: Issue, directory: Directory, words: String) = directory.labels
    .filter { (it.teamId == null || it.teamId == issue.teamId) && matches(it.name, words) }
    .sortedBy { it.name.lowercase() }
    .map {
        val on = it.id in issue.labelIds
        val then = if (on) issue.labelIds - it.id else issue.labelIds + it.id
        PropertyOption(it.id, it.name, on, OptionMark.Colour(it.color), IssueEdit.Labels(then))
    }

private fun projects(issue: Issue, directory: Directory, words: String): List<PropertyOption> {
    val property = IssueProperty.Project
    val nowhere = none(property, SharedWords.propertyNoProject, issue.projectId == null, IssueEdit.InProject(null))
    return listOfNotNull(nowhere.takeIf { words.isBlank() }) +
        directory.projects.filter { matches(it.name, words) }.map {
            PropertyOption(
                it.id,
                it.name,
                it.id == issue.projectId,
                OptionMark.Of(property, it.color),
                IssueEdit.InProject(it.id)
            )
        }
}

/** The running cycle and those to come; a past one is only listed while chosen. */
private fun cycles(issue: Issue, directory: Directory, today: Long): List<PropertyOption> {
    val property = IssueProperty.Cycle
    val offered = directory.cycles
        .filter { it.teamId == issue.teamId && (it.endsOn >= today || it.id == issue.cycleId) }
        .sortedBy { it.startsOn }
        .map {
            PropertyOption(
                it.id,
                it.title,
                it.id == issue.cycleId,
                OptionMark.Of(property),
                IssueEdit.InCycle(it.id),
                detail = "${formatDay(it.startsOn, today)} – ${formatDay(it.endsOn, today)}"
            )
        }
    return listOf(none(property, SharedWords.propertyNoCycle, issue.cycleId == null, IssueEdit.InCycle(null))) + offered
}

private fun milestoneChoices(issue: Issue, milestones: List<Milestone>): List<PropertyOption> {
    val property = IssueProperty.Milestone
    val nothing = none(property, SharedWords.propertyNoMilestone, issue.milestoneId == null, IssueEdit.Milestone(null))
    return listOf(nothing) + milestones.map {
        PropertyOption(
            it.id,
            it.name,
            it.id == issue.milestoneId,
            OptionMark.Of(property),
            IssueEdit.Milestone(it.id)
        )
    }
}

private fun estimates(issue: Issue, directory: Directory): List<PropertyOption> {
    val property = IssueProperty.Estimate
    val scale = directory.team(issue.teamId)?.estimateScale ?: 0
    val nothing = none(property, SharedWords.propertyNoEstimate, issue.estimate == null, IssueEdit.Estimate(null))
    return listOf(nothing) + estimateChoices(scale).map {
        PropertyOption(
            it.toString(),
            estimateLabel(it, scale),
            it == issue.estimate,
            OptionMark.Of(property),
            IssueEdit.Estimate(it)
        )
    }
}

private fun days(issue: Issue, today: Long): List<PropertyOption> {
    val property = IssueProperty.Due
    val usual = dueChoices(today).map { (name, day) ->
        PropertyOption(
            name,
            name,
            issue.dueOn == day,
            OptionMark.Of(property),
            IssueEdit.Due(day),
            detail = formatDay(day, today)
        )
    }
    return listOf(none(property, SharedWords.propertyNoDueDate, issue.dueOn == null, IssueEdit.Due(null))) + usual +
        PropertyOption("calendar", SharedWords.propertyPickDate, false, OptionMark.Of(property), null)
}
