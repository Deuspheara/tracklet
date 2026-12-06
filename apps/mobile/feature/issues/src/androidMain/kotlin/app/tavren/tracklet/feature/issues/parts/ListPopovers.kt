/** What narrows and lays out a list, on a wide window: popovers under its buttons and a bar of chips. */
package app.tavren.tracklet.feature.issues.parts

import androidx.compose.foundation.background
import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.ColumnScope
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.widthIn
import androidx.compose.foundation.lazy.items
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.material3.Icon
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.role
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.dp
import app.tavren.tracklet.designsystem.ContextMenu
import app.tavren.tracklet.designsystem.Dot
import app.tavren.tracklet.designsystem.LocalLook
import app.tavren.tracklet.designsystem.Look
import app.tavren.tracklet.designsystem.MenuPart
import app.tavren.tracklet.designsystem.PickerRow
import app.tavren.tracklet.designsystem.PickerSearch
import app.tavren.tracklet.designsystem.PopoverList
import app.tavren.tracklet.designsystem.PopoverSearch
import app.tavren.tracklet.designsystem.PriorityGlyph
import app.tavren.tracklet.designsystem.Space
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
        MenuPart.Line("Save as view…", onKeep, {
            Glyph(TrackletIcons.Views)
        })
    )

    ViewKeeping.Edit -> listOf(MenuPart.Separator, MenuPart.Line("Edit view…", onKeep, { Glyph(TrackletIcons.Views) }))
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
                "Layout",
                leading = { Glyph(TrackletIcons.Projects) },
                detail = view.layout.name,
                sub = choices(ListLayout.entries, view.layout, { it.name }) { onChange(view.copy(layout = it)) }
            )
        )
        add(
            MenuPart.Line(
                "Group by",
                leading = { Glyph(TrackletIcons.Views) },
                detail = view.grouping.label(),
                sub = choices(Grouping.entries, view.grouping, { it.label() }) { onChange(view.copy(grouping = it)) }
            )
        )
        if (view.layout == ListLayout.Board) {
            val lanes = listOf(Grouping.None) + Grouping.entries.filter { it.makesLanes }
            add(
                MenuPart.Line(
                    "Lanes",
                    leading = { Glyph(TrackletIcons.Views) },
                    detail = if (view.lanes == Grouping.None) "None" else view.lanes.name,
                    sub = choices(lanes, view.lanes, { if (it == Grouping.None) "None" else it.name }) {
                        onChange(view.copy(lanes = it))
                    }
                )
            )
        }
        add(
            MenuPart.Line(
                "Order by",
                leading = { Glyph(TrackletIcons.Filter) },
                detail = view.ordering.label(),
                sub = choices(Ordering.entries, view.ordering, { it.label() }) { onChange(view.copy(ordering = it)) }
            )
        )
        add(
            MenuPart.Line(
                "Completed issues",
                leading = { Glyph(TrackletIcons.Check) },
                detail = view.completed.label(),
                sub = choices(Completed.entries, view.completed, { it.label() }) { onChange(view.copy(completed = it)) }
            )
        )
        add(
            MenuPart.Line(
                "Show sub-issues",
                { onChange(view.copy(subIssues = !view.subIssues)) },
                checkbox = view.subIssues
            )
        )
        if (view.copy(layout = ListLayout.List) != ListView()) {
            add(MenuPart.Separator)
            add(
                MenuPart.Line(
                    "Reset display",
                    { onChange(ListView(layout = view.layout)) },
                    { Glyph(TrackletIcons.Close) }
                )
            )
        }
        addAll(keeping(keeping) { onKeep() })
    }
    ContextMenu("Display options", parts, onClose, showing)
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
        add(FilterField("Status", filter.statuses.size, TrackletIcons.StatusProgress) { Statuses(filter, onChange) })
        add(
            FilterField("Priority", filter.priorities.size, TrackletIcons.PriorityHigh) {
                Priorities(filter, onChange)
            }
        )
        if (directory?.labels?.isNotEmpty() == true) {
            add(
                FilterField("Labels", filter.labelIds.size, TrackletIcons.Label) {
                    Labels(filter, directory, onChange)
                }
            )
        }
        if (directory?.projects?.isNotEmpty() == true) {
            add(
                FilterField("Project", filter.projectIds.size, TrackletIcons.Projects) {
                    Projects(filter, directory, onChange)
                }
            )
        }
    }.filter { it.name.contains(words.trim(), ignoreCase = true) }
    val parts = buildList {
        add(MenuPart.Heading("Filters"))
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
            add(MenuPart.Line("Clear filters", { onChange(IssueFilter()) }, { Glyph(TrackletIcons.Close) }))
        }
        addAll(keeping(keeping) { onKeep() })
    }
    ContextMenu("Filter", parts, onClose, showing, PickerSearch(words, { words = it }, "Filter by…"))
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
private fun ColumnScope.Labels(filter: IssueFilter, directory: Directory, onChange: (IssueFilter) -> Unit) {
    var words by remember { mutableStateOf("") }
    val style = popoverStyle(LocalLook.current)
    val labels = directory.labels.sortedBy { it.name.lowercase() }.filter { it.name.contains(words.trim(), true) }
    PopoverSearch(PickerSearch(words, { words = it }, "Labels…"), style)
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
    PopoverSearch(PickerSearch(words, { words = it }, "Projects…"), style)
    PopoverList {
        items(projects.size, key = { "project-${projects[it].id}" }) { index ->
            val project = projects[index]
            PickerRow(
                project.name,
                project.id in filter.projectIds,
                { onChange(filter.copy(projectIds = toggled(filter.projectIds, project.id))) },
                { Dot(project.color) },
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
                Chip(
                    "Status",
                    filter.statuses.sorted().joinToString {
                        it.label()
                    }
                ) { onChange(filter.copy(statuses = emptySet())) }
            )
        }
        if (filter.priorities.isNotEmpty()) {
            add(
                Chip(
                    "Priority",
                    filter.priorities.sorted().joinToString {
                        it.label()
                    }
                ) { onChange(filter.copy(priorities = emptySet())) }
            )
        }
        if (filter.labelIds.isNotEmpty()) {
            val names = filter.labelIds.map { id -> directory?.labels?.firstOrNull { it.id == id }?.name ?: "A label" }
            add(Chip("Labels", names.joinToString()) { onChange(filter.copy(labelIds = emptySet())) })
        }
        if (filter.projectIds.isNotEmpty()) {
            val names = filter.projectIds.map { id ->
                directory?.projects?.firstOrNull { it.id == id }?.name
                    ?: "A project"
            }
            add(Chip("Project", names.joinToString()) { onChange(filter.copy(projectIds = emptySet())) })
        }
    }
    if (chips.isEmpty()) return
    Row(
        Modifier.fillMaxWidth().padding(horizontal = Space.md),
        horizontalArrangement = Arrangement.spacedBy(Space.sm),
        verticalAlignment = Alignment.CenterVertically
    ) {
        chips.forEach { FilterChip(it, onOpen) }
        app.tavren.tracklet.designsystem.WordButton("Clear", { onChange(IssueFilter()) }, quiet = true)
    }
}

private class Chip(val field: String, val values: String, val remove: () -> Unit)

@Composable
private fun FilterChip(chip: Chip, onOpen: () -> Unit) {
    val colors = Tracklet.colors
    val shape = RoundedCornerShape(22.dp)
    Row(
        Modifier.widthIn(max = 320.dp).background(colors.controlActive, shape),
        verticalAlignment = Alignment.CenterVertically
    ) {
        Box(
            Modifier
                .weight(1f, fill = false)
                .heightIn(min = 44.dp)
                .clickable(role = Role.Button, onClick = onOpen)
                .padding(start = Space.md, end = Space.xs),
            contentAlignment = Alignment.CenterStart
        ) {
            Text(
                "${chip.field} is ${chip.values}",
                style = Tracklet.type.caption,
                color = colors.text,
                maxLines = 1,
                overflow = TextOverflow.Ellipsis
            )
        }
        Box(
            Modifier
                .size(44.dp)
                .clickable(role = Role.Button, onClick = chip.remove)
                .semantics { contentDescription = "Remove the ${chip.field} filter" },
            contentAlignment = Alignment.Center
        ) {
            Icon(
                TrackletIcons.Close,
                contentDescription = null,
                tint = colors.textTertiary,
                modifier = Modifier.size(14.dp)
            )
        }
    }
}
