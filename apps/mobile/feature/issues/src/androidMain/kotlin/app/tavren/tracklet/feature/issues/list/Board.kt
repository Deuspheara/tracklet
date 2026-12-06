/** A wide window's way of seeing a list: its headings as the columns of a board, the cards in them. */
package app.tavren.tracklet.feature.issues.list

import androidx.compose.foundation.ExperimentalFoundationApi
import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.combinedClickable
import androidx.compose.foundation.horizontalScroll
import androidx.compose.foundation.interaction.MutableInteractionSource
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.PaddingValues
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxHeight
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.lazy.items
import androidx.compose.foundation.lazy.rememberLazyListState
import androidx.compose.foundation.relocation.BringIntoViewRequester
import androidx.compose.foundation.relocation.bringIntoViewRequester
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.foundation.verticalScroll
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.saveable.rememberSaveable
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.semantics.heading
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.dp
import app.tavren.tracklet.designsystem.Avatar
import app.tavren.tracklet.designsystem.GlyphButton
import app.tavren.tracklet.designsystem.LocalLook
import app.tavren.tracklet.designsystem.Look
import app.tavren.tracklet.designsystem.PriorityGlyph
import app.tavren.tracklet.designsystem.RowMarks
import app.tavren.tracklet.designsystem.RowPointer
import app.tavren.tracklet.designsystem.Space
import app.tavren.tracklet.designsystem.StatusGlyph
import app.tavren.tracklet.designsystem.Tracklet
import app.tavren.tracklet.designsystem.WordButton
import app.tavren.tracklet.designsystem.generated.TrackletIcons
import app.tavren.tracklet.designsystem.rowMarks
import app.tavren.tracklet.designsystem.rowPointer
import app.tavren.tracklet.model.Grouping
import app.tavren.tracklet.model.ListLayout
import app.tavren.tracklet.presentation.BoardColumn
import app.tavren.tracklet.presentation.BoardLane
import app.tavren.tracklet.presentation.IssueRowState
import app.tavren.tracklet.presentation.boardColumns
import app.tavren.tracklet.presentation.boardLanes
import app.tavren.tracklet.presentation.message

private val ColumnWidth = 296.dp
private val StripWidth = 48.dp
private val Gap = 10.dp
private val CardShape = RoundedCornerShape(8.dp)

/** Whether a list is drawn as a board: only in a wide window, which has the room for columns. */
@Composable
internal fun IssueListState.onBoard(): Boolean =
    choice.view.layout == ListLayout.Board && LocalLook.current != Look.Phone &&
        sections.isNotEmpty()

/**
 * The board: a column for each heading of the list, side by side and scrolled across, and in
 * each the cards of its issues. With lanes, a band for each lane crosses all the columns. A column
 * is folded to a strip by its arrow.
 */
@Composable
internal fun IssueBoard(state: IssueListState, actions: IssueListActions, assignees: Boolean) {
    val columns = remember(state.sections) { boardColumns(state.sections) }
    val lanes = remember(columns, state.choice.view.lanes) { boardLanes(columns, state.choice.view.lanes) }
    // Remembered with the list it is of, and by the headings' keys, so that it survives a refresh.
    var folded by rememberSaveable(state.title) { mutableStateOf(listOf<String>()) }
    val fold = { key: String -> folded = if (key in folded) folded - key else folded + key }
    val across = rememberScrollState()
    val parts = BoardParts(state, actions, assignees)
    Column(Modifier.fillMaxSize()) {
        MoreIssues(state, actions)
        Column(Modifier.weight(1f).horizontalScroll(across).padding(horizontal = Space.md)) {
            Row(horizontalArrangement = Arrangement.spacedBy(Gap)) {
                columns.forEach { column -> Head(column, state.choice.view.grouping, column.key in folded, fold) }
            }
            if (lanes.isEmpty()) {
                Row(Modifier.weight(1f), horizontalArrangement = Arrangement.spacedBy(Gap)) {
                    columns.forEach { column -> Cards(column, column.key in folded, parts) }
                }
            } else {
                Lanes(lanes, columns, folded, parts)
            }
        }
    }
}

/** What the cards of a board need of the list they are in. */
private class BoardParts(val state: IssueListState, val actions: IssueListActions, val assignees: Boolean) {
    private val pointers = mutableMapOf<String, RowPointer>()

    fun pointer(id: String) = pointers.getOrPut(id) {
        RowPointer(
            onMenu = { actions.menu(id) },
            onModifiedClick = { shift, primary -> actions.click(id, shift, primary) },
            onFocus = { actions.point(id) }
        )
    }
}

/** Says that the board holds only what was loaded, and loads more; or says what went wrong. */
@Composable
private fun MoreIssues(state: IssueListState, actions: IssueListActions) {
    val failure = state.failure
    if (!state.hasMore && failure == null) return
    Row(
        Modifier.fillMaxWidth().padding(horizontal = Space.md),
        horizontalArrangement = Arrangement.spacedBy(Space.sm),
        verticalAlignment = Alignment.CenterVertically
    ) {
        if (failure != null) {
            Text(failure.message(), style = Tracklet.type.secondary, color = Tracklet.colors.danger)
            WordButton("Try again", actions.refresh)
        } else {
            Text(
                "Some issues are not loaded yet.",
                style = Tracklet.type.secondary,
                color = Tracklet.colors.textTertiary
            )
            WordButton(
                if (state.loadingMore) "Loading…" else "Load more issues",
                actions.more,
                enabled = !state.loadingMore
            )
        }
    }
}

/** The top of a column: what its issues share, how many there are, and the arrow that folds it. */
@Composable
private fun Head(column: BoardColumn, grouping: Grouping, folded: Boolean, fold: (String) -> Unit) {
    val first = column.rows.firstOrNull()
    val count = column.rows.size
    if (folded) {
        Column(Modifier.width(StripWidth), horizontalAlignment = Alignment.CenterHorizontally) {
            GlyphButton(TrackletIcons.ChevronRight, "Show ${column.name}, $count issues", { fold(column.key) })
            Text(count.toString(), style = Tracklet.type.caption, color = Tracklet.colors.textTertiary)
        }
        return
    }
    Row(
        Modifier.width(ColumnWidth).heightIn(min = Space.touch).padding(start = Space.md),
        horizontalArrangement = Arrangement.spacedBy(Space.sm),
        verticalAlignment = Alignment.CenterVertically
    ) {
        when {
            first != null && grouping == Grouping.Status -> StatusGlyph(first.status, first.statusName)
            first != null && grouping == Grouping.Priority -> PriorityGlyph(first.priority)
            first?.assignee != null && grouping == Grouping.Assignee -> Avatar(first.assignee!!, size = 20.dp)
        }
        Text(
            column.name,
            style = Tracklet.type.bodyStrong,
            color = Tracklet.colors.text,
            maxLines = 1,
            overflow = TextOverflow.Ellipsis,
            modifier = Modifier.weight(1f, fill = false).semantics { heading() }
        )
        Text(count.toString(), style = Tracklet.type.caption, color = Tracklet.colors.textTertiary)
        Box(Modifier.weight(1f))
        GlyphButton(TrackletIcons.ChevronDown, "Fold ${column.name}", { fold(column.key) })
    }
}

/** The cards of one column, in a list of their own so that a long column scrolls by itself. */
@OptIn(ExperimentalFoundationApi::class)
@Composable
private fun Cards(column: BoardColumn, folded: Boolean, parts: BoardParts) {
    if (folded) {
        Box(Modifier.width(StripWidth).fillMaxHeight())
        return
    }
    val list = rememberLazyListState()
    val here = column.rows.indexOfFirst { it.id == parts.state.cursor }
    val reveal = remember { BringIntoViewRequester() }
    // The cursor stays in sight as the keys move it: down the column, and across to this one.
    LaunchedEffect(parts.state.cursor) {
        if (here < 0) return@LaunchedEffect
        if (list.layoutInfo.visibleItemsInfo.none { it.index == here }) list.animateScrollToItem(here)
        reveal.bringIntoView()
    }
    LazyColumn(
        Modifier.width(ColumnWidth).fillMaxHeight().bringIntoViewRequester(reveal),
        state = list,
        verticalArrangement = Arrangement.spacedBy(Space.sm),
        contentPadding = PaddingValues(bottom = Space.xl)
    ) {
        items(column.rows, key = { it.id }) { row -> Card(row, parts) }
    }
}

/** The bands of a board with lanes: a heading, and the cards of each column in it. */
@Composable
private fun Lanes(lanes: List<BoardLane>, columns: List<BoardColumn>, folded: List<String>, parts: BoardParts) {
    Column(
        Modifier.fillMaxSize().verticalScroll(rememberScrollState()),
        verticalArrangement = Arrangement.spacedBy(Space.md)
    ) {
        lanes.forEach { lane ->
            Row(
                Modifier
                    .heightIn(min = Space.touch)
                    .background(Tracklet.colors.groupHeader, CardShape)
                    .padding(horizontal = Space.md),
                horizontalArrangement = Arrangement.spacedBy(Space.sm),
                verticalAlignment = Alignment.CenterVertically
            ) {
                Text(
                    lane.name,
                    style = Tracklet.type.bodyStrong,
                    color = Tracklet.colors.text,
                    modifier = Modifier.semantics { heading() }
                )
                Text(lane.count.toString(), style = Tracklet.type.caption, color = Tracklet.colors.textTertiary)
            }
            Row(horizontalArrangement = Arrangement.spacedBy(Gap)) {
                columns.forEachIndexed { at, column ->
                    val shut = column.key in folded
                    Column(
                        Modifier.width(if (shut) StripWidth else ColumnWidth),
                        verticalArrangement = Arrangement.spacedBy(Space.sm)
                    ) {
                        if (!shut) lane.cells[at].forEach { Card(it, parts) }
                    }
                }
            }
        }
    }
}

/** One issue on the board: who it is, what it says and where it stands. */
@OptIn(ExperimentalFoundationApi::class)
@Composable
private fun Card(row: IssueRowState, parts: BoardParts) {
    val state = parts.state
    val marks = RowMarks(selected = row.id in state.selection.selected, cursor = row.id == state.cursor)
    val interactions = remember { MutableInteractionSource() }
    Column(
        Modifier
            .fillMaxWidth()
            .clip(CardShape)
            .background(Tracklet.colors.card, CardShape)
            .border(1.dp, if (marks.cursor) Tracklet.colors.borderFocus else Tracklet.colors.borderSubtle, CardShape)
            .rowMarks(marks, interactions, CardShape)
            .rowPointer(parts.pointer(row.id))
            .combinedClickable(
                interactionSource = interactions,
                indication = null,
                onClick = { parts.actions.open(row.id) },
                onLongClick = { parts.actions.show(ListOverlay.Actions(row.id)) },
                onLongClickLabel = "Issue actions"
            )
            .heightIn(min = Space.touch)
            .padding(Space.md),
        verticalArrangement = Arrangement.spacedBy(Space.sm)
    ) {
        Row(verticalAlignment = Alignment.CenterVertically, horizontalArrangement = Arrangement.spacedBy(Space.sm)) {
            Text(
                row.identifier.ifEmpty { "Waiting to be sent" },
                style = Tracklet.type.caption,
                color = Tracklet.colors.textTertiary,
                modifier = Modifier.weight(1f)
            )
            if (parts.assignees) row.assignee?.let { Avatar(it, size = 20.dp) }
        }
        Text(
            row.title,
            style = Tracklet.type.body,
            color = Tracklet.colors.text,
            maxLines = 3,
            overflow = TextOverflow.Ellipsis
        )
        Row(horizontalArrangement = Arrangement.spacedBy(Space.sm), verticalAlignment = Alignment.CenterVertically) {
            PriorityGlyph(row.priority)
            StatusGlyph(row.status, row.statusName, size = 16.dp)
        }
    }
}
