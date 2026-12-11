/** What narrows and lays out a laptop's table of projects: two menus and the chips of what is chosen. */
package app.tavren.tracklet.feature.browse

import androidx.compose.foundation.layout.ColumnScope
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.lazy.items
import androidx.compose.material3.Icon
import androidx.compose.runtime.Composable
import androidx.compose.ui.Modifier
import androidx.compose.ui.graphics.vector.ImageVector
import androidx.compose.ui.unit.dp
import app.tavren.tracklet.designsystem.ContextMenu
import app.tavren.tracklet.designsystem.Dot
import app.tavren.tracklet.designsystem.MenuPart
import app.tavren.tracklet.designsystem.Narrowing
import app.tavren.tracklet.designsystem.NarrowingBar
import app.tavren.tracklet.designsystem.PickerRow
import app.tavren.tracklet.designsystem.PopoverList
import app.tavren.tracklet.designsystem.PriorityGlyph
import app.tavren.tracklet.designsystem.StatusGlyph
import app.tavren.tracklet.designsystem.Tracklet
import app.tavren.tracklet.designsystem.generated.TrackletIcons
import app.tavren.tracklet.model.Label
import app.tavren.tracklet.model.Priority
import app.tavren.tracklet.model.ProjectStatus
import app.tavren.tracklet.presentation.SharedWords
import app.tavren.tracklet.presentation.glyph
import app.tavren.tracklet.presentation.label

private fun <T> toggled(values: Set<T>, value: T): Set<T> = if (value in values) values - value else values + value

/** Choices in a card at a line's side, those chosen ticked. */
private fun <T> choices(
    all: List<T>,
    chosen: (T) -> Boolean,
    name: (T) -> String,
    several: Boolean,
    pick: (T) -> Unit,
    mark: (@Composable (T) -> Unit)? = null
): @Composable ColumnScope.() -> Unit = {
    PopoverList {
        items(all.size) { index ->
            val one = all[index]
            val leading: @Composable () -> Unit = { mark?.invoke(one) }
            PickerRow(name(one), chosen(one), { pick(one) }, leading, checkbox = several)
        }
    }
}

@Composable
private fun Mark(image: ImageVector) {
    Icon(image, contentDescription = null, tint = Tracklet.colors.textTertiary, modifier = Modifier.size(18.dp))
}

@Composable
internal fun ProjectDisplayMenu(
    arrangement: ProjectArrangement,
    onChange: (ProjectArrangement) -> Unit,
    onClose: () -> Unit,
    showing: Int? = null
) {
    val parts = listOf(
        MenuPart.Line(
            SharedWords.viewGroupBy,
            leading = { Mark(TrackletIcons.Views) },
            detail = arrangement.grouping.title,
            sub = choices(
                ProjectGrouping.entries,
                { it == arrangement.grouping },
                { it.title },
                several = false,
                { onChange(arrangement.copy(grouping = it)) }
            )
        ),
        MenuPart.Line(
            SharedWords.viewOrderBy,
            leading = { Mark(TrackletIcons.Filter) },
            detail = arrangement.ordering.title,
            sub = choices(
                ProjectOrdering.entries,
                { it == arrangement.ordering },
                { it.title },
                several = false,
                { onChange(arrangement.copy(ordering = it)) }
            )
        )
    )
    ContextMenu(SharedWords.browseDisplayOptions, parts, onClose, showing)
}

@Composable
internal fun ProjectFilterMenu(
    arrangement: ProjectArrangement,
    labels: List<Label>,
    onChange: (ProjectArrangement) -> Unit,
    onClose: () -> Unit,
    showing: Int? = null
) {
    fun line(name: String, icon: ImageVector, chosen: Int, sub: @Composable ColumnScope.() -> Unit) = MenuPart.Line(
        name,
        leading = { Mark(icon) },
        detail = chosen.takeIf { it > 0 }?.toString(),
        sub = sub
    )
    val parts = buildList {
        add(MenuPart.Heading(SharedWords.viewFilters))
        add(
            line(
                SharedWords.propertyStatus,
                TrackletIcons.StatusProgress,
                arrangement.statuses.size,
                choices(
                    ProjectStatus.entries,
                    { it in arrangement.statuses },
                    { it.label() },
                    several = true,
                    { onChange(arrangement.copy(statuses = toggled(arrangement.statuses, it))) },
                    { StatusGlyph(it.glyph(), it.label()) }
                )
            )
        )
        add(
            line(
                SharedWords.propertyPriority,
                TrackletIcons.PriorityHigh,
                arrangement.priorities.size,
                choices(
                    Priority.entries,
                    { it in arrangement.priorities },
                    { it.label() },
                    several = true,
                    { onChange(arrangement.copy(priorities = toggled(arrangement.priorities, it))) },
                    { PriorityGlyph(it) }
                )
            )
        )
        if (labels.isNotEmpty()) {
            add(
                line(
                    SharedWords.browseLabel,
                    TrackletIcons.Label,
                    arrangement.labelIds.size,
                    choices(
                        labels,
                        { it.id in arrangement.labelIds },
                        { it.name },
                        several = true,
                        { onChange(arrangement.copy(labelIds = toggled(arrangement.labelIds, it.id))) },
                        { Dot(it.color) }
                    )
                )
            )
        }
        add(
            line(
                SharedWords.browseDependency,
                TrackletIcons.Projects,
                arrangement.dependencies.size,
                choices(
                    DependencyKind.entries,
                    { it in arrangement.dependencies },
                    { it.title },
                    several = true,
                    { onChange(arrangement.copy(dependencies = toggled(arrangement.dependencies, it))) }
                )
            )
        )
        if (arrangement.isFiltered) {
            add(MenuPart.Separator)
            add(
                MenuPart.Line(SharedWords.viewClearFilters, {
                    onChange(arrangement.unfiltered())
                }, { Mark(TrackletIcons.Close) })
            )
        }
    }
    ContextMenu(SharedWords.listFilter, parts, onClose, showing)
}

@Composable
internal fun ProjectFilterBar(
    arrangement: ProjectArrangement,
    labels: List<Label>,
    onOpen: () -> Unit,
    onChange: (ProjectArrangement) -> Unit
) {
    val chips = buildList {
        fun chip(field: String, values: List<String>, without: ProjectArrangement) {
            if (values.isNotEmpty()) add(Narrowing(field, values.joinToString()) { onChange(without) })
        }
        chip(
            SharedWords.propertyStatus,
            arrangement.statuses.sorted().map {
                it.label()
            },
            arrangement.copy(statuses = emptySet())
        )
        chip(
            SharedWords.propertyPriority,
            arrangement.priorities.sorted().map {
                it.label()
            },
            arrangement.copy(priorities = emptySet())
        )
        chip(
            SharedWords.browseLabel,
            arrangement.labelIds.map { id -> labels.firstOrNull { it.id == id }?.name ?: SharedWords.browseALabel },
            arrangement.copy(labelIds = emptySet())
        )
        chip(
            SharedWords.browseDependency,
            arrangement.dependencies.sorted().map { it.title },
            arrangement.copy(dependencies = emptySet())
        )
    }
    NarrowingBar(chips, onOpen) { onChange(arrangement.unfiltered()) }
}
