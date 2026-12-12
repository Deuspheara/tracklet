/** What narrows and lays out a list, on a wide window: popovers under its buttons and a bar of chips. */
package app.tavren.tracklet.feature.issues.parts

import androidx.compose.foundation.layout.ColumnScope
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.lazy.items
import androidx.compose.material3.Icon
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Modifier
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.unit.dp
import app.tavren.tracklet.designsystem.Avatar
import app.tavren.tracklet.designsystem.ContextMenu
import app.tavren.tracklet.designsystem.Dot
import app.tavren.tracklet.designsystem.LocalLook
import app.tavren.tracklet.designsystem.MenuPart
import app.tavren.tracklet.designsystem.Narrowing
import app.tavren.tracklet.designsystem.NarrowingBar
import app.tavren.tracklet.designsystem.PickerRow
import app.tavren.tracklet.designsystem.PickerSearch
import app.tavren.tracklet.designsystem.PopoverList
import app.tavren.tracklet.designsystem.PopoverSearch
import app.tavren.tracklet.designsystem.PriorityGlyph
import app.tavren.tracklet.designsystem.ProjectMark
import app.tavren.tracklet.designsystem.StatusGlyph
import app.tavren.tracklet.designsystem.Tracklet
import app.tavren.tracklet.designsystem.generated.TrackletIcons
import app.tavren.tracklet.designsystem.popoverStyle
import app.tavren.tracklet.model.Completed
import app.tavren.tracklet.model.Directory
import app.tavren.tracklet.model.Grouping
import app.tavren.tracklet.model.IssueFilter
import app.tavren.tracklet.model.ListLayout
import app.tavren.tracklet.model.ListView
import app.tavren.tracklet.model.Ordering
import app.tavren.tracklet.model.Priority
import app.tavren.tracklet.model.StateKind
import app.tavren.tracklet.presentation.SharedWords
import app.tavren.tracklet.presentation.choice
import app.tavren.tracklet.presentation.label
import app.tavren.tracklet.presentation.makesLanes

/** What a list's popovers may offer of keeping it as a view. */
internal enum class ViewKeeping { None, Save, Edit }

private fun <T> toggled(values: Set<T>, value: T): Set<T> = if (value in values) values - value else values + value

/** The choices of one setting, one of them ticked. */
private fun <T> choices(
    all: List<T>,
    current: T,
    name: (T) -> String,
    pick: (T) -> Unit
): @Composable ColumnScope.() -> Unit = {
    PopoverList {
        items(all.size, key = { name(all[it]) }) { index ->
            val one = all[index]
            PickerRow(name(one), one == current, { pick(one) })
        }
    }
}

private fun keeping(keeping: ViewKeeping, onKeep: () -> Unit): List<MenuPart> = when (keeping) {
    ViewKeeping.None -> emptyList()

    ViewKeeping.Save -> listOf(
        MenuPart.Separator,
        MenuPart.Line(SharedWords.viewSaveAs, onKeep, {
            Glyph(TrackletIcons.Views)
        })
    )

    ViewKeeping.Edit -> listOf(
        MenuPart.Separator,
        MenuPart.Line(SharedWords.viewEditDots, onKeep, {
            Glyph(TrackletIcons.Views)
        })
    )
}

@Composable
private fun Glyph(image: androidx.compose.ui.graphics.vector.ImageVector) {
    Icon(image, contentDescription = null, tint = Tracklet.colors.textTertiary, modifier = Modifier.size(18.dp))
}

/** How the list is laid out: each setting a line, with its choices in a card at its side. */
@Composable
internal fun DisplayMenu(
    view: ListView,
    onChange: (ListView) -> Unit,
    keeping: ViewKeeping,
    onKeep: () -> Unit,
    onClose: () -> Unit,
    showing: Int? = null
) {
    val parts = buildList {
        add(
            MenuPart.Line(
                SharedWords.viewLayout,
                leading = { Glyph(TrackletIcons.Projects) },
                detail = view.layout.label(),
                sub = choices(ListLayout.entries, view.layout, { it.label() }) { onChange(view.copy(layout = it)) }
            )
        )
        add(
            MenuPart.Line(
                SharedWords.viewGroupBy,
                leading = { Glyph(TrackletIcons.Views) },
                detail = view.grouping.label(),
                sub = choices(Grouping.entries, view.grouping, { it.label() }) { onChange(view.copy(grouping = it)) }
            )
        )
        if (view.layout == ListLayout.Board) {
            val lanes = listOf(Grouping.None) + Grouping.entries.filter { it.makesLanes }
            add(
                MenuPart.Line(
                    SharedWords.viewLanes,
                    leading = { Glyph(TrackletIcons.Views) },
                    detail = view.lanes.choice(),
                    sub = choices(lanes, view.lanes, { it.choice() }) {
                        onChange(view.copy(lanes = it))
                    }
                )
            )
        }
        add(
            MenuPart.Line(
                SharedWords.viewOrderBy,
                leading = { Glyph(TrackletIcons.Filter) },
                detail = view.ordering.label(),
                sub = choices(Ordering.entries, view.ordering, { it.label() }) { onChange(view.copy(ordering = it)) }
            )
        )
        add(
            MenuPart.Line(
                SharedWords.viewCompletedIssues,
                leading = { Glyph(TrackletIcons.Check) },
                detail = view.completed.label(),
                sub = choices(Completed.entries, view.completed, { it.label() }) { onChange(view.copy(completed = it)) }
            )
        )
        add(
            MenuPart.Line(
                SharedWords.viewShowSub,
                { onChange(view.copy(subIssues = !view.subIssues)) },
                checkbox = view.subIssues
            )
        )
        if (view.copy(layout = ListLayout.List) != ListView()) {
            add(MenuPart.Separator)
            add(
                MenuPart.Line(
                    SharedWords.viewReset,
                    { onChange(ListView(layout = view.layout)) },
                    { Glyph(TrackletIcons.Close) }
                )
            )
        }
        addAll(keeping(keeping) { onKeep() })
    }
    ContextMenu(SharedWords.listDisplayOptions, parts, onClose, showing)
}

/** What narrows the list: the fields to filter by, each with its values in a card at its side. */
@Composable
internal fun FilterMenu(
    filter: IssueFilter,
    directory: Directory?,
    onChange: (IssueFilter) -> Unit,
    keeping: ViewKeeping,
    onKeep: () -> Unit,
    onClose: () -> Unit,
    showing: Int? = null
) {
    var words by remember { mutableStateOf("") }
    val fields = buildList {
        add(
            FilterField(SharedWords.propertyStatus, filter.statuses.size, TrackletIcons.StatusProgress) {
                Statuses(filter, onChange)
            }
        )
        add(
            FilterField(SharedWords.propertyPriority, filter.priorities.size, TrackletIcons.PriorityHigh) {
                Priorities(filter, onChange)
            }
        )
        if (directory?.members(filter.assigneeIds)?.isNotEmpty() == true) {
            add(
                FilterField(SharedWords.propertyAssignee, filter.assigneeIds.size, TrackletIcons.Person) {
                    Assignees(filter, directory, onChange)
                }
            )
        }
        if (directory?.labels?.isNotEmpty() == true) {
            add(
                FilterField(SharedWords.propertyLabels, filter.labelIds.size, TrackletIcons.Label) {
                    Labels(filter, directory, onChange)
                }
            )
        }
        if (directory?.projects?.isNotEmpty() == true) {
            add(
                FilterField(SharedWords.propertyProject, filter.projectIds.size, TrackletIcons.Projects) {
                    Projects(filter, directory, onChange)
                }
            )
        }
    }.filter { it.name.contains(words.trim(), ignoreCase = true) }
    val parts = buildList {
        add(MenuPart.Heading(SharedWords.viewFilters))
        fields.forEach { field ->
            add(
                MenuPart.Line(
                    field.name,
                    leading = { Glyph(field.icon) },
                    detail = field.chosen.takeIf { it > 0 }?.toString(),
                    sub = field.choices
                )
            )
        }
        if (!filter.isEmpty) {
            add(MenuPart.Separator)
            add(
                MenuPart.Line(SharedWords.viewClearFilters, {
                    onChange(IssueFilter())
                }, { Glyph(TrackletIcons.Close) })
            )
        }
        addAll(keeping(keeping) { onKeep() })
    }
    ContextMenu(
        SharedWords.listFilter,
        parts,
        onClose,
        showing,
        PickerSearch(words, {
            words = it
        }, SharedWords.viewFilterBy)
    )
}

private class FilterField(
    val name: String,
    val chosen: Int,
    val icon: androidx.compose.ui.graphics.vector.ImageVector,
    val choices: @Composable ColumnScope.() -> Unit
)

@Composable
private fun ColumnScope.Statuses(filter: IssueFilter, onChange: (IssueFilter) -> Unit) {
    PopoverList {
        items(StateKind.entries.size, key = { "status-$it" }) { index ->
            val kind = StateKind.entries[index]
            PickerRow(
                kind.label(),
                kind in filter.statuses,
                { onChange(filter.copy(statuses = toggled(filter.statuses, kind))) },
                { StatusGlyph(kind, kind.label()) },
                checkbox = true
            )
        }
    }
}

@Composable
private fun ColumnScope.Priorities(filter: IssueFilter, onChange: (IssueFilter) -> Unit) {
    PopoverList {
        items(Priority.entries.size, key = { "priority-$it" }) { index ->
            val priority = Priority.entries[index]
            PickerRow(
                priority.label(),
                priority in filter.priorities,
                { onChange(filter.copy(priorities = toggled(filter.priorities, priority))) },
                { PriorityGlyph(priority) },
                checkbox = true
            )
        }
    }
}

@Composable
private fun ColumnScope.Assignees(filter: IssueFilter, directory: Directory, onChange: (IssueFilter) -> Unit) {
    var words by remember { mutableStateOf("") }
    val style = popoverStyle(LocalLook.current)
    val people = directory.members(filter.assigneeIds).sortedBy {
        it.name.lowercase()
    }.filter { it.name.contains(words.trim(), true) }
    val nobody = SharedWords.propertyNoAssignee.contains(words.trim(), true)
    fun toggle(id: String) = onChange(filter.copy(assigneeIds = toggled(filter.assigneeIds, id)))
    PopoverSearch(PickerSearch(words, { words = it }, SharedWords.viewAssignees), style)
    PopoverList {
        if (nobody) {
            item(key = "assignee-none") {
                val none = IssueFilter.UNASSIGNED
                PickerRow(
                    SharedWords.propertyNoAssignee,
                    none in filter.assigneeIds,
                    { toggle(none) },
                    { Glyph(TrackletIcons.Person) },
                    checkbox = true
                )
            }
        }
        items(people.size, key = { "assignee-${people[it].id}" }) { index ->
            val person = people[index]
            PickerRow(
                person.name,
                person.id in filter.assigneeIds,
                { toggle(person.id) },
                { Avatar(person, size = 18.dp) },
                checkbox = true
            )
        }
    }
}

@Composable
private fun ColumnScope.Labels(filter: IssueFilter, directory: Directory, onChange: (IssueFilter) -> Unit) {
    var words by remember { mutableStateOf("") }
    val style = popoverStyle(LocalLook.current)
    val labels = directory.labels.sortedBy { it.name.lowercase() }.filter { it.name.contains(words.trim(), true) }
    PopoverSearch(PickerSearch(words, { words = it }, SharedWords.viewLabelsSearch), style)
    PopoverList {
        items(labels.size, key = { "label-${labels[it].id}" }) { index ->
            val label = labels[index]
            PickerRow(
                label.name,
                label.id in filter.labelIds,
                { onChange(filter.copy(labelIds = toggled(filter.labelIds, label.id))) },
                { Dot(label.color) },
                checkbox = true
            )
        }
    }
}

@Composable
private fun ColumnScope.Projects(filter: IssueFilter, directory: Directory, onChange: (IssueFilter) -> Unit) {
    var words by remember { mutableStateOf("") }
    val style = popoverStyle(LocalLook.current)
    val projects = directory.projects.filter { it.name.contains(words.trim(), true) }
    PopoverSearch(PickerSearch(words, { words = it }, SharedWords.viewProjectsSearch), style)
    PopoverList {
        items(projects.size, key = { "project-${projects[it].id}" }) { index ->
            val project = projects[index]
            PickerRow(
                project.name,
                project.id in filter.projectIds,
                { onChange(filter.copy(projectIds = toggled(filter.projectIds, project.id))) },
                { ProjectMark(project.icon, project.color, size = 16.dp) },
                checkbox = true
            )
        }
    }
}

/**
 * The filters in force as chips under the header, as the desktop shows them: each says what it is
 * set to, opens the filter menu when pressed, and has a cross that takes it off. The word at the
 * end clears them all.
 */
@Composable
internal fun FilterBar(
    filter: IssueFilter,
    directory: Directory?,
    onOpen: () -> Unit,
    onChange: (IssueFilter) -> Unit
) {
    val chips = buildList {
        if (filter.statuses.isNotEmpty()) {
            add(
                Narrowing(
                    SharedWords.propertyStatus,
                    filter.statuses.sorted().joinToString {
                        it.label()
                    }
                ) { onChange(filter.copy(statuses = emptySet())) }
            )
        }
        if (filter.priorities.isNotEmpty()) {
            add(
                Narrowing(
                    SharedWords.propertyPriority,
                    filter.priorities.sorted().joinToString {
                        it.label()
                    }
                ) { onChange(filter.copy(priorities = emptySet())) }
            )
        }
        if (filter.assigneeIds.isNotEmpty()) {
            val names = filter.assigneeIds.map { id ->
                if (id ==
                    IssueFilter.UNASSIGNED
                ) {
                    SharedWords.propertyNoAssignee
                } else {
                    directory?.person(id)?.name
                        ?: SharedWords.noticeSomeone
                }
            }
            add(
                Narrowing(SharedWords.propertyAssignee, names.joinToString()) {
                    onChange(filter.copy(assigneeIds = emptySet()))
                }
            )
        }
        if (filter.labelIds.isNotEmpty()) {
            val names = filter.labelIds.map { id -> directory?.labels?.firstOrNull { it.id == id }?.name ?: "A label" }
            add(
                Narrowing(SharedWords.propertyLabels, names.joinToString()) {
                    onChange(filter.copy(labelIds = emptySet()))
                }
            )
        }
        if (filter.projectIds.isNotEmpty()) {
            val names = filter.projectIds.map { id ->
                directory?.projects?.firstOrNull { it.id == id }?.name
                    ?: "A project"
            }
            add(
                Narrowing(SharedWords.propertyProject, names.joinToString()) {
                    onChange(filter.copy(projectIds = emptySet()))
                }
            )
        }
    }
    NarrowingBar(chips, onOpen) { onChange(IssueFilter()) }
}
