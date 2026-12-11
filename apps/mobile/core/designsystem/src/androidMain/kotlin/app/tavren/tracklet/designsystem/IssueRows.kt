/** Issues in a list, as every list of the app shows them. */
package app.tavren.tracklet.designsystem

import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.combinedClickable
import androidx.compose.foundation.interaction.MutableInteractionSource
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.layout.widthIn
import androidx.compose.foundation.lazy.LazyListScope
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.material3.Icon
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.remember
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.graphics.compositeOver
import androidx.compose.ui.input.pointer.PointerIcon
import androidx.compose.ui.input.pointer.pointerHoverIcon
import androidx.compose.ui.platform.LocalDensity
import androidx.compose.ui.semantics.heading
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.text.font.FontFamily
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.Dp
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import app.tavren.tracklet.designsystem.generated.TrackletIcons
import app.tavren.tracklet.model.Person
import app.tavren.tracklet.model.Priority
import app.tavren.tracklet.model.StateKind
import app.tavren.tracklet.presentation.IssueRowState
import app.tavren.tracklet.presentation.IssueSection
import app.tavren.tracklet.presentation.SECTION_KEY_PREFIX
import app.tavren.tracklet.presentation.SharedWords
import app.tavren.tracklet.presentation.formatDay
import app.tavren.tracklet.presentation.today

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
    pointer: ((id: String) -> RowPointer)? = null,
    /** The section a dragged row would drop into, drawn as a target. */
    dropOn: String? = null
) {
    sections.forEach { section ->
        stickyHeader(key = SECTION_KEY_PREFIX + section.key, contentType = "section") {
            SectionHeader(
                section.name,
                onAdd?.let { add -> { add(section.name) } },
                targeted = section.key == dropOn,
                // A heading of statuses wears its status.
                status = section.rows.firstOrNull()?.status.takeIf { section.stateIds.isNotEmpty() },
                count = section.rows.size
            )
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
fun SectionHeader(
    name: String,
    onAdd: (() -> Unit)? = null,
    targeted: Boolean = false,
    status: StateKind? = null,
    count: Int? = null
) {
    if (LocalLook.current == Look.Desktop) return SectionBand(name, onAdd, targeted, status, count)
    Row(
        Modifier
            .fillMaxWidth()
            .background(if (targeted) Tracklet.colors.rowSelected else Tracklet.colors.canvas)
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
            GlyphButton(TrackletIcons.Plus, SharedWords.listNewIn(name), onAdd, tint = Tracklet.colors.textTertiary)
        }
    }
}

/** A laptop's heading: a tinted band with the status, the name, how many, and the plus. */
@Composable
private fun SectionBand(name: String, onAdd: (() -> Unit)?, targeted: Boolean, status: StateKind?, count: Int?) {
    val colors = Tracklet.colors
    // Solid, as the heading stays over the rows that scroll under it.
    val fill = (if (targeted) colors.rowSelected else colors.rowHover).compositeOver(colors.canvas)
    Row(
        Modifier.fillMaxWidth().background(fill).heightIn(min = 36.dp).padding(start = 20.dp, end = Space.md),
        horizontalArrangement = Arrangement.spacedBy(Space.sm),
        verticalAlignment = Alignment.CenterVertically
    ) {
        if (status != null) StatusGlyph(status, name, size = 14.dp)
        Text(
            name,
            style = Tracklet.type.secondary.copy(fontWeight = FontWeight.Medium),
            color = colors.text,
            modifier = Modifier.semantics { heading() }
        )
        if (count != null) Text("$count", style = Tracklet.type.caption, color = colors.textTertiary)
        Spacer(Modifier.weight(1f))
        if (onAdd != null) DesktopButton(onAdd, glyph = TrackletIcons.Plus, name = SharedWords.listNewIn(name))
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
    // A tablet or a laptop is used with a pointer, and its rows are the dense ones.
    val look = LocalLook.current
    if (look != Look.Phone) {
        return DenseIssueRow(row, showAssignee, onClick, onActions, marks, pointer, look.denseRowHeight())
    }
    val line = with(LocalDensity.current) { Tracklet.type.body.lineHeight.toDp() }
    val interactions = remember { MutableInteractionSource() }
    Row(
        Modifier
            .fillMaxWidth()
            .rowMarks(marks, interactions)
            .rowPointer(pointer)
            .combinedClickable(
                interactionSource = interactions,
                indication = markedIndication(),
                onClick = onClick,
                onLongClick = onActions,
                onLongClickLabel = onActions?.let { SharedWords.rowActions }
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

/** A dense row's corners, as the large-screen design rounds them. */
private val DenseShape = RoundedCornerShape(8.dp)

/**
 * The issue row of an Android tablet (style v2, `prototypes/large-screens/index.html`): one line
 * of 44 (40 on a laptop) with priority, identifier, status, title and who has it, inset and rounded so that its
 * marks read as a pill.
 */
@Composable
private fun DenseIssueRow(
    row: IssueRowState,
    showAssignee: Boolean,
    onClick: () -> Unit,
    onActions: (() -> Unit)?,
    marks: RowMarks,
    pointer: RowPointer?,
    height: Dp
) {
    val interactions = remember { MutableInteractionSource() }
    val colors = Tracklet.colors
    Row(
        Modifier
            .fillMaxWidth()
            .padding(horizontal = DenseInset)
            .clip(DenseShape)
            .rowMarks(marks, interactions, DenseShape)
            .rowPointer(pointer)
            .pointerHoverIcon(PointerIcon.Hand)
            .combinedClickable(
                interactionSource = interactions,
                indication = markedIndication(),
                onClick = onClick,
                onLongClick = onActions,
                onLongClickLabel = onActions?.let { SharedWords.rowActions }
            )
            .heightIn(min = height)
            .padding(horizontal = 14.dp),
        horizontalArrangement = Arrangement.spacedBy(10.dp),
        verticalAlignment = Alignment.CenterVertically
    ) {
        PriorityGlyph(row.priority)
        // As wide as the text is large, or the number of an identifier is cut off.
        val identifierWidth = 52.dp * LocalDensity.current.fontScale.coerceAtLeast(1f)
        if (row.waiting) {
            Box(Modifier.width(identifierWidth)) { WaitingMark() }
        } else {
            Text(
                row.identifier,
                style = Tracklet.type.caption.copy(fontFamily = FontFamily.Monospace, fontSize = 12.sp),
                color = colors.textQuaternary,
                maxLines = 1,
                modifier = Modifier.width(identifierWidth)
            )
        }
        StatusGlyph(row.status, row.statusName, size = 16.dp)
        Text(
            row.title,
            style = Tracklet.type.secondary,
            color = colors.text,
            maxLines = 1,
            overflow = TextOverflow.Ellipsis,
            modifier = Modifier.weight(1f)
        )
        if (LocalLook.current == Look.Desktop) RowFacts(row)
        if (showAssignee) {
            row.assignee?.let { Avatar(it, size = 20.dp) }
        }
    }
}

/** What a laptop's row has room to say at its end: labels, the project and the due day. */
@Composable
private fun RowFacts(row: IssueRowState) {
    row.labels.take(ROW_LABELS).forEach { RowTag(it.name) { Dot(it.color) } }
    ProjectTag(row)
    DueDay(row)
}

/** The project and the due day, as a card of a board says them too. */
@Composable
fun ProjectTag(row: IssueRowState) {
    row.project?.let { project ->
        RowTag(project.name) {
            Icon(
                TrackletIcons.Projects,
                contentDescription = null,
                tint = colorOf(project.color),
                modifier = Modifier.size(12.dp)
            )
        }
    }
}

@Composable
fun DueDay(row: IssueRowState) {
    row.dueOn?.let {
        Text(formatDay(it, today()), style = Tracklet.type.caption, color = Tracklet.colors.textTertiary)
    }
}

private const val ROW_LABELS = 3

@Composable
private fun RowTag(name: String, mark: @Composable () -> Unit) {
    Row(
        Modifier
            .border(1.dp, Tracklet.colors.borderPanel, CircleShape)
            .padding(horizontal = Space.sm, vertical = 2.dp),
        horizontalArrangement = Arrangement.spacedBy(6.dp),
        verticalAlignment = Alignment.CenterVertically
    ) {
        mark()
        Text(
            name,
            style = Tracklet.type.caption,
            color = Tracklet.colors.textSecondary,
            maxLines = 1,
            overflow = TextOverflow.Ellipsis,
            modifier = Modifier.widthIn(max = 160.dp)
        )
    }
}

/** A dense row's height: the tablet's, then the laptop's (the desktop app's 40). */
fun Look.denseRowHeight(): Dp = if (this == Look.Desktop) 40.dp else 44.dp

/** How far a dense row stands in from the list's sides. */
val DenseInset = 6.dp

/** Says that something is still to be sent. */
@Composable
fun WaitingMark() {
    Text(SharedWords.listNotSent, style = Tracklet.type.caption, color = Tracklet.colors.textQuaternary)
}
