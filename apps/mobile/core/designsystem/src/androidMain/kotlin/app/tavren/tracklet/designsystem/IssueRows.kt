/** Issues in a list, as every list of the app shows them. */
package app.tavren.tracklet.designsystem

import androidx.compose.foundation.background
import androidx.compose.foundation.combinedClickable
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.lazy.LazyListScope
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.semantics.heading
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.text.style.TextOverflow
import app.tavren.tracklet.designsystem.generated.TrackletIcons
import app.tavren.tracklet.model.Person
import app.tavren.tracklet.model.Priority
import app.tavren.tracklet.model.StateKind
import app.tavren.tracklet.presentation.IssueRowState
import app.tavren.tracklet.presentation.IssueSection

/** The sections as sticky headings and rows of a lazy list. */
fun LazyListScope.issueSectionItems(
    sections: List<IssueSection>,
    showAssignee: Boolean,
    onOpen: (id: String) -> Unit,
    onAdd: ((section: String) -> Unit)? = null,
    onActions: ((id: String) -> Unit)? = null
) {
    sections.forEach { section ->
        stickyHeader(key = "section-${section.key}", contentType = "section") {
            SectionHeader(section.name, onAdd?.let { add -> { add(section.name) } })
        }
        items(section.rows.size, key = { section.rows[it].id }, contentType = { "issue" }) { index ->
            val row = section.rows[index]
            // A row that moves is seen to move.
            Box(Modifier.animateItem()) {
                IssueRow(row, showAssignee, { onOpen(row.id) }, onActions?.let { act -> { act(row.id) } })
            }
        }
    }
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

/** Priority, status, "ID: title" on one line, and who has it: the issue row of a phone. */
@Composable
fun IssueRow(row: IssueRowState, showAssignee: Boolean, onClick: () -> Unit, onActions: (() -> Unit)? = null) {
    Row(
        Modifier
            .fillMaxWidth()
            .combinedClickable(
                onClick = onClick,
                onLongClick = onActions,
                onLongClickLabel = onActions?.let { "Issue actions" }
            )
            .heightIn(min = Space.touch)
            .padding(horizontal = Space.screen, vertical = Space.sm),
        horizontalArrangement = Arrangement.spacedBy(Space.md),
        verticalAlignment = Alignment.CenterVertically
    ) {
        PriorityGlyph(row.priority)
        StatusGlyph(row.status, row.statusName)
        Text(
            if (row.identifier.isEmpty()) row.title else "${row.identifier}: ${row.title}",
            style = Tracklet.type.body,
            color = Tracklet.colors.text,
            maxLines = listTitleLines(),
            overflow = TextOverflow.Ellipsis,
            modifier = Modifier.weight(1f)
        )
        if (row.waiting) WaitingMark()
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
