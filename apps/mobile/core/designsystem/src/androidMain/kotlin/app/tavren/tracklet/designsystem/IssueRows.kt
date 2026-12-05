/** Issues in a list, as every list of the app shows them. */
package app.tavren.tracklet.designsystem

import androidx.compose.foundation.LocalIndication
import androidx.compose.foundation.background
import androidx.compose.foundation.combinedClickable
import androidx.compose.foundation.interaction.MutableInteractionSource
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.lazy.LazyListScope
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.remember
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.platform.LocalDensity
import androidx.compose.ui.semantics.heading
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.text.style.TextOverflow
import app.tavren.tracklet.designsystem.generated.TrackletIcons
import app.tavren.tracklet.model.Person
import app.tavren.tracklet.model.Priority
import app.tavren.tracklet.model.StateKind
import app.tavren.tracklet.presentation.IssueRowState
import app.tavren.tracklet.presentation.IssueSection

/**
 * The sections as sticky headings and rows of a lazy list. `marks` and `pointer` are for a
 * keyboard and a mouse: without them the rows are a phone's.
 */
fun LazyListScope.issueSectionItems(
    sections: List<IssueSection>,
    showAssignee: Boolean,
    onOpen: (id: String) -> Unit,
    onAdd: ((section: String) -> Unit)? = null,
    onActions: ((id: String) -> Unit)? = null,
    marks: (id: String) -> RowMarks = { RowMarks() },
    pointer: ((id: String) -> RowPointer)? = null
) {
    sections.forEach { section ->
        stickyHeader(key = "section-${section.key}", contentType = "section") {
            SectionHeader(section.name, onAdd?.let { add -> { add(section.name) } })
        }
        items(section.rows.size, key = { section.rows[it].id }, contentType = { "issue" }) { index ->
            val row = section.rows[index]
            // A row that moves is seen to move.
            Box(Modifier.animateItem()) {
                IssueRow(
                    row,
                    showAssignee,
                    { onOpen(row.id) },
                    onActions?.let { act -> { act(row.id) } },
                    marks(row.id),
                    pointer?.invoke(row.id)
                )
            }
        }
    }
}

/** Where the row `id` is among the items [issueSectionItems] makes of `sections`, or -1. */
fun issueItemIndex(sections: List<IssueSection>, id: String): Int {
    var index = 0
    for (section in sections) {
        index++ // its heading
        val at = section.rows.indexOfFirst { it.id == id }
        if (at >= 0) return index + at
        index += section.rows.size
    }
    return -1
}

@Composable
fun SectionHeader(name: String, onAdd: (() -> Unit)? = null) {
    Row(
        Modifier
            .fillMaxWidth()
            .background(Tracklet.colors.canvas)
            .heightIn(min = Space.touch)
            .padding(start = Space.screen, end = Space.sm),
        horizontalArrangement = Arrangement.SpaceBetween,
        verticalAlignment = Alignment.CenterVertically
    ) {
        Text(
            name,
            style = Tracklet.type.secondary,
            color = Tracklet.colors.textTertiary,
            modifier = Modifier.semantics { heading() }
        )
        if (onAdd != null) {
            GlyphButton(TrackletIcons.Plus, "New issue in $name", onAdd, tint = Tracklet.colors.textTertiary)
        }
    }
}

/**
 * The issue row of a phone: priority and status beside the title's first line, the title over as
 * many lines as it may take, its identifier under it, and who has it.
 */
@Composable
fun IssueRow(
    row: IssueRowState,
    showAssignee: Boolean,
    onClick: () -> Unit,
    onActions: (() -> Unit)? = null,
    marks: RowMarks = RowMarks(),
    pointer: RowPointer? = null
) {
    val line = with(LocalDensity.current) { Tracklet.type.body.lineHeight.toDp() }
    val interactions = remember { MutableInteractionSource() }
    Row(
        Modifier
            .fillMaxWidth()
            .rowMarks(marks, interactions)
            .rowPointer(pointer)
            .combinedClickable(
                interactionSource = interactions,
                indication = LocalIndication.current,
                onClick = onClick,
                onLongClick = onActions,
                onLongClickLabel = onActions?.let { "Issue actions" }
            )
            .heightIn(min = Space.touch)
            .padding(horizontal = Space.screen, vertical = Space.md),
        horizontalArrangement = Arrangement.spacedBy(Space.md)
    ) {
        Box(Modifier.height(line), contentAlignment = Alignment.Center) { PriorityGlyph(row.priority) }
        Box(Modifier.height(line), contentAlignment = Alignment.Center) {
            StatusGlyph(row.status, row.statusName)
        }
        Column(Modifier.weight(1f), verticalArrangement = Arrangement.spacedBy(Space.xs)) {
            Text(
                row.title,
                style = Tracklet.type.body,
                color = Tracklet.colors.text,
                maxLines = listTitleLines(),
                overflow = TextOverflow.Ellipsis
            )
            // An issue the server has not numbered yet says so where its identifier will be.
            if (row.waiting) {
                WaitingMark()
            } else if (row.identifier.isNotEmpty()) {
                Text(row.identifier, style = Tracklet.type.caption, color = Tracklet.colors.textTertiary)
            }
        }
        if (showAssignee) {
            row.assignee?.let { Avatar(it) }
        }
    }
}

/** Says that something is still to be sent. */
@Composable
fun WaitingMark() {
    Text("Not sent", style = Tracklet.type.caption, color = Tracklet.colors.textQuaternary)
}
