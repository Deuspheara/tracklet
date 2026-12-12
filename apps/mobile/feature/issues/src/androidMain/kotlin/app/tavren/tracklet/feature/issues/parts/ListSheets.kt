/** The cards over a list: how it is laid out, what narrows it, and what to do to one issue. */
package app.tavren.tracklet.feature.issues.parts

import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.lazy.LazyListScope
import androidx.compose.material3.Icon
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.ui.Modifier
import androidx.compose.ui.semantics.heading
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.unit.dp
import app.tavren.tracklet.designsystem.Avatar
import app.tavren.tracklet.designsystem.Dot
import app.tavren.tracklet.designsystem.PickerCard
import app.tavren.tracklet.designsystem.PickerRow
import app.tavren.tracklet.designsystem.PriorityGlyph
import app.tavren.tracklet.designsystem.ProjectMark
import app.tavren.tracklet.designsystem.Space
import app.tavren.tracklet.designsystem.StatusGlyph
import app.tavren.tracklet.designsystem.Tracklet
import app.tavren.tracklet.designsystem.generated.TrackletIcons
import app.tavren.tracklet.model.Completed
import app.tavren.tracklet.model.Directory
import app.tavren.tracklet.model.Grouping
import app.tavren.tracklet.model.IssueFilter
import app.tavren.tracklet.model.ListView
import app.tavren.tracklet.model.Ordering
import app.tavren.tracklet.model.Priority
import app.tavren.tracklet.model.StateKind
import app.tavren.tracklet.presentation.IssueProperty
import app.tavren.tracklet.presentation.SharedWords
import app.tavren.tracklet.presentation.label
import app.tavren.tracklet.presentation.quickProperties

/** The heading of a group of choices within a card. */
private fun LazyListScope.part(name: String) = item(key = "part-$name") {
    Text(
        name,
        style = Tracklet.type.caption,
        color = Tracklet.colors.textTertiary,
        modifier = Modifier
            .padding(start = Space.md, top = Space.md, bottom = Space.xs)
            .semantics { heading() }
    )
}

@Composable
internal fun DisplayCard(view: ListView, onChange: (ListView) -> Unit, onClose: () -> Unit) {
    PickerCard(SharedWords.listDisplayOptions, onClose) {
        part(SharedWords.viewGrouping)
        items(Grouping.entries.size, key = { "group-$it" }) { index ->
            val grouping = Grouping.entries[index]
            PickerRow(grouping.label(), grouping == view.grouping, { onChange(view.copy(grouping = grouping)) })
        }
        part(SharedWords.viewOrdering)
        items(Ordering.entries.size, key = { "order-$it" }) { index ->
            val ordering = Ordering.entries[index]
            PickerRow(ordering.label(), ordering == view.ordering, { onChange(view.copy(ordering = ordering)) })
        }
        part(SharedWords.viewCompletedIssues)
        items(Completed.entries.size, key = { "completed-$it" }) { index ->
            val completed = Completed.entries[index]
            PickerRow(completed.label(), completed == view.completed, { onChange(view.copy(completed = completed)) })
        }
        part(SharedWords.viewSubIssues)
        item(key = "sub-issues") {
            PickerRow(SharedWords.viewShowSub, view.subIssues, { onChange(view.copy(subIssues = !view.subIssues)) })
        }
    }
}

/** `values` with `value` in it if it was not, and out of it if it was. */
private fun <T> toggled(values: Set<T>, value: T): Set<T> = if (value in values) values - value else values + value

@Composable
internal fun FilterCard(
    filter: IssueFilter,
    directory: Directory?,
    onChange: (IssueFilter) -> Unit,
    onClose: () -> Unit
) {
    PickerCard(SharedWords.listFilter, onClose) {
        if (!filter.isEmpty) {
            item(key = "clear") { PickerRow(SharedWords.viewClearFilters, false, { onChange(IssueFilter()) }) }
        }
        part(SharedWords.propertyStatus)
        items(StateKind.entries.size, key = { "status-$it" }) { index ->
            val kind = StateKind.entries[index]
            PickerRow(
                kind.label(),
                kind in filter.statuses,
                { onChange(filter.copy(statuses = toggled(filter.statuses, kind))) },
                { StatusGlyph(kind, kind.label()) }
            )
        }
        part(SharedWords.propertyPriority)
        items(Priority.entries.size, key = { "priority-$it" }) { index ->
            val priority = Priority.entries[index]
            PickerRow(
                priority.label(),
                priority in filter.priorities,
                { onChange(filter.copy(priorities = toggled(filter.priorities, priority))) },
                { PriorityGlyph(priority) }
            )
        }
        assignees(filter, directory, onChange)
        labels(filter, directory, onChange)
        projects(filter, directory, onChange)
    }
}

private fun LazyListScope.assignees(filter: IssueFilter, directory: Directory?, onChange: (IssueFilter) -> Unit) {
    val people = directory?.members(filter.assigneeIds).orEmpty().sortedBy { it.name.lowercase() }
    if (people.isEmpty()) return
    fun toggle(id: String) = onChange(filter.copy(assigneeIds = toggled(filter.assigneeIds, id)))
    part(SharedWords.propertyAssignee)
    item(key = "assignee-none") {
        val none = IssueFilter.UNASSIGNED
        PickerRow(SharedWords.propertyNoAssignee, none in filter.assigneeIds, { toggle(none) }, {
            Icon(TrackletIcons.Person, null, Modifier.size(18.dp), Tracklet.colors.textTertiary)
        })
    }
    items(people.size, key = { "assignee-${people[it].id}" }) { index ->
        val person = people[index]
        PickerRow(person.name, person.id in filter.assigneeIds, { toggle(person.id) }, { Avatar(person, size = 18.dp) })
    }
}

private fun LazyListScope.labels(filter: IssueFilter, directory: Directory?, onChange: (IssueFilter) -> Unit) {
    val labels = directory?.labels.orEmpty().sortedBy { it.name.lowercase() }
    if (labels.isEmpty()) return
    part(SharedWords.propertyLabels)
    items(labels.size, key = { "label-${labels[it].id}" }) { index ->
        val label = labels[index]
        PickerRow(
            label.name,
            label.id in filter.labelIds,
            { onChange(filter.copy(labelIds = toggled(filter.labelIds, label.id))) },
            { Dot(label.color) }
        )
    }
}

private fun LazyListScope.projects(filter: IssueFilter, directory: Directory?, onChange: (IssueFilter) -> Unit) {
    val projects = directory?.projects.orEmpty()
    if (projects.isEmpty()) return
    part(SharedWords.navProjects)
    items(projects.size, key = { "project-${projects[it].id}" }) { index ->
        val project = projects[index]
        PickerRow(
            project.name,
            project.id in filter.projectIds,
            { onChange(filter.copy(projectIds = toggled(filter.projectIds, project.id))) },
            { ProjectMark(project.icon, project.color, size = 16.dp) }
        )
    }
}

@Composable
internal fun ActionsCard(title: String, onOpen: () -> Unit, onChange: (IssueProperty) -> Unit, onClose: () -> Unit) {
    PickerCard(title, onClose) {
        item(key = "open") { PickerRow(SharedWords.rowOpen, false, onOpen) }
        items(quickProperties.size, key = { quickProperties[it].name }) { index ->
            val property = quickProperties[index]
            PickerRow(SharedWords.propertyChange(property.title.lowercase()), false, { onChange(property) })
        }
    }
}
