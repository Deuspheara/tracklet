/** A wide window's way of seeing a list: its headings as the columns of a board, the cards in them. */
package app.tavren.tracklet.feature.issues.list

import androidx.compose.foundation.ExperimentalFoundationApi
import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.combinedClickable
import androidx.compose.foundation.gestures.awaitEachGesture
import androidx.compose.foundation.gestures.awaitFirstDown
import androidx.compose.foundation.horizontalScroll
import androidx.compose.foundation.interaction.MutableInteractionSource
import androidx.compose.foundation.interaction.collectIsHoveredAsState
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.PaddingValues
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxHeight
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.offset
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.lazy.LazyListState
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
import androidx.compose.runtime.rememberUpdatedState
import androidx.compose.runtime.saveable.rememberSaveable
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.alpha
import androidx.compose.ui.draw.clip
import androidx.compose.ui.draw.drawBehind
import androidx.compose.ui.geometry.CornerRadius
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.geometry.Rect
import androidx.compose.ui.geometry.Size
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.drawscope.clipRect
import androidx.compose.ui.hapticfeedback.HapticFeedbackType
import androidx.compose.ui.input.pointer.AwaitPointerEventScope
import androidx.compose.ui.input.pointer.PointerEventPass
import androidx.compose.ui.input.pointer.PointerIcon
import androidx.compose.ui.input.pointer.PointerInputChange
import androidx.compose.ui.input.pointer.PointerType
import androidx.compose.ui.input.pointer.isPrimaryPressed
import androidx.compose.ui.input.pointer.pointerHoverIcon
import androidx.compose.ui.input.pointer.pointerInput
import androidx.compose.ui.layout.boundsInWindow
import androidx.compose.ui.layout.onGloballyPositioned
import androidx.compose.ui.platform.LocalDensity
import androidx.compose.ui.platform.LocalHapticFeedback
import androidx.compose.ui.semantics.heading
import androidx.compose.ui.semantics.onLongClick
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.IntOffset
import androidx.compose.ui.unit.IntSize
import androidx.compose.ui.unit.dp
import app.tavren.tracklet.designsystem.Avatar
import app.tavren.tracklet.designsystem.ContextMenu
import app.tavren.tracklet.designsystem.DesktopButton
import app.tavren.tracklet.designsystem.DueDay
import app.tavren.tracklet.designsystem.GlyphButton
import app.tavren.tracklet.designsystem.LocalInputModality
import app.tavren.tracklet.designsystem.LocalLook
import app.tavren.tracklet.designsystem.Look
import app.tavren.tracklet.designsystem.MenuPart
import app.tavren.tracklet.designsystem.PriorityGlyph
import app.tavren.tracklet.designsystem.ProjectTag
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
import app.tavren.tracklet.presentation.CardMove
import app.tavren.tracklet.presentation.IssueRowState
import app.tavren.tracklet.presentation.SharedWords
import app.tavren.tracklet.presentation.boardColumns
import app.tavren.tracklet.presentation.boardLanes
import app.tavren.tracklet.presentation.message
import kotlinx.coroutines.withTimeoutOrNull

private val ColumnWidth = 296.dp
private val StripWidth = 48.dp
private val Gap = 10.dp
private val CardShape = RoundedCornerShape(8.dp)

/** Whether a list is drawn as a board: only in a wide window, which has the room for columns. */
@Composable
internal fun IssueListState.onBoard(): Boolean =
    choice.view.layout == ListLayout.Board && LocalLook.current != Look.Phone && sections.isNotEmpty()

/**
 * The board: a column for each heading of the list, side by side and scrolled across, and in
 * each the cards of its issues. With lanes, a band for each lane crosses all the columns. A column
 * is folded to a strip by its arrow, or hidden from its menu. A card is carried to another column
 * or another place in its own: by a mouse at once, by a finger after a long press.
 */
@Composable
internal fun IssueBoard(state: IssueListState, actions: IssueListActions, assignees: Boolean) {
    val columns = remember(state.columns, state.sections) {
        state.columns.ifEmpty { boardColumns(state.sections) }
    }
    val lanes = remember(columns, state.choice.view.lanes) { boardLanes(columns, state.choice.view.lanes) }
    // Remembered with the list it is of, and by the headings' keys, so that it survives a refresh.
    var folded by rememberSaveable(state.title) { mutableStateOf(listOf<String>()) }
    var hidden by rememberSaveable(state.title) { mutableStateOf(listOf<String>()) }
    var menu by remember { mutableStateOf<String?>(null) }
    val shown = columns.filter { it.key !in hidden }
    val across = rememberScrollState()
    val parts = remember(state, actions, assignees) { BoardParts(state, actions, assignees) }
    val carrying = remember { Carrying() }
    val density = LocalDensity.current
    var origin by remember { mutableStateOf(Offset.Zero) }
    Box(Modifier.fillMaxSize().onGloballyPositioned { origin = it.boundsInWindow().topLeft }) {
        Column(Modifier.fillMaxSize()) {
            MoreIssues(state, actions, hidden.size) { hidden = emptyList() }
            Column(Modifier.weight(1f).horizontalScroll(across).padding(horizontal = Space.md)) {
                Row(horizontalArrangement = Arrangement.spacedBy(Gap)) {
                    shown.forEach { column ->
                        Head(
                            column,
                            state.choice.view.grouping,
                            column.key in folded,
                            { folded = if (column.key in folded) folded - column.key else folded + column.key },
                            { menu = column.key },
                            actions.compose
                        )
                    }
                }
                if (lanes.isEmpty()) {
                    Row(Modifier.weight(1f), horizontalArrangement = Arrangement.spacedBy(Gap)) {
                        shown.forEach { column -> Cards(column, column.key in folded, parts, carrying, shown) }
                    }
                } else {
                    Lanes(lanes, shown, folded, parts)
                }
            }
        }
        carrying.card?.let { row ->
            val at = carrying.at - origin - carrying.grab
            Box(
                Modifier
                    .offset { IntOffset(at.x.toInt(), at.y.toInt()) }
                    .width(with(density) { carrying.size.width.toDp() })
                    .alpha(0.92f)
            ) { CardFace(row, parts.assignees, RowMarks(cursor = true)) }
        }
    }
    menu?.let { key ->
        columns.firstOrNull { it.key == key }?.let { column ->
            ColumnMenu(
                column,
                column.key in folded,
                onFold = { folded = if (key in folded) folded - key else folded + key },
                onHide = { hidden = hidden + key },
                onClose = { menu = null }
            )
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

/** A card being carried: which, where the pointer is in the window, and where it is over. */
private class Carrying {
    var card by mutableStateOf<IssueRowState?>(null)
    var at by mutableStateOf(Offset.Zero)
    var grab by mutableStateOf(Offset.Zero)
    var size by mutableStateOf(IntSize.Zero)

    /** The column the pointer is over and the place in it, counted without the card itself. */
    var over by mutableStateOf<Pair<String, Int>?>(null)

    /** Where each column and card is in the window, as last laid out. */
    val columns = mutableMapOf<String, Rect>()
    val cards = mutableMapOf<String, Rect>()

    fun target(columns: List<BoardColumn>): Pair<String, Int>? {
        val column = columns.firstOrNull { this.columns[it.key]?.let { box -> at.x in box.left..box.right } == true }
            ?: return null
        val others = column.rows.filter { it.id != card?.id }
        val framed = others.mapIndexedNotNull { index, row -> cards[row.id]?.let { index to it } }
        // Cards scrolled out of sight above the first one seen are before it.
        val before = framed.firstOrNull()?.first ?: others.size
        return column.key to before + framed.count { (_, box) -> box.center.y < at.y }
    }
}

/** Says that the board holds only what was loaded, and loads more; or says what went wrong. */
@Composable
private fun MoreIssues(state: IssueListState, actions: IssueListActions, hidden: Int, showHidden: () -> Unit) {
    val failure = state.failure
    if (!state.hasMore && failure == null && hidden == 0) return
    Row(
        Modifier.fillMaxWidth().padding(horizontal = Space.md),
        horizontalArrangement = Arrangement.spacedBy(Space.sm),
        verticalAlignment = Alignment.CenterVertically
    ) {
        if (failure != null) {
            Text(failure.message(), style = Tracklet.type.secondary, color = Tracklet.colors.danger)
            WordButton(SharedWords.listRetry, actions.refresh)
        } else if (state.hasMore) {
            Text(
                SharedWords.boardNotAll,
                style = Tracklet.type.secondary,
                color = Tracklet.colors.textTertiary
            )
            WordButton(
                if (state.loadingMore) SharedWords.boardLoading else SharedWords.boardLoadMore,
                actions.more,
                enabled = !state.loadingMore
            )
        }
        if (hidden >
            0
        ) {
            WordButton(SharedWords.boardHidden(hidden), showHidden)
        }
    }
}

/** What can be done to a column: fold it to a strip, or take it off the board. */
@Composable
private fun ColumnMenu(
    column: BoardColumn,
    folded: Boolean,
    onFold: () -> Unit,
    onHide: () -> Unit,
    onClose: () -> Unit
) {
    ContextMenu(
        column.name,
        listOf(
            MenuPart.Line(if (folded) SharedWords.boardOpenColumn else SharedWords.boardFoldColumn, {
                onFold().also { onClose() }
            }),
            MenuPart.Line(SharedWords.boardHideColumn, { onHide().also { onClose() } })
        ),
        onClose
    )
}

/** The top of a column: what its issues share, how many there are, and the arrows that fold it and open its menu. */
@Composable
private fun Head(
    column: BoardColumn,
    grouping: Grouping,
    folded: Boolean,
    fold: () -> Unit,
    menu: () -> Unit,
    add: () -> Unit
) {
    // A laptop's column is on a tinted ground, with small buttons in its head.
    val desktop = LocalLook.current == Look.Desktop
    val ground = if (desktop) {
        Modifier.background(Tracklet.colors.groupHeader, RoundedCornerShape(topStart = 8.dp, topEnd = 8.dp))
    } else {
        Modifier
    }
    val first = column.rows.firstOrNull()
    val count = column.rows.size
    if (folded) {
        Column(Modifier.width(StripWidth), horizontalAlignment = Alignment.CenterHorizontally) {
            GlyphButton(TrackletIcons.ChevronRight, SharedWords.boardShow(column.name, count), fold)
            Text(count.toString(), style = Tracklet.type.caption, color = Tracklet.colors.textTertiary)
        }
        return
    }
    Row(
        ground.width(ColumnWidth).heightIn(min = Space.touch).padding(start = Space.md),
        horizontalArrangement = Arrangement.spacedBy(Space.sm),
        verticalAlignment = Alignment.CenterVertically
    ) {
        when {
            first != null && grouping == Grouping.Status -> StatusGlyph(first.status, first.statusName)
            first != null && grouping == Grouping.Priority -> PriorityGlyph(first.priority)
            first?.assignee != null && grouping == Grouping.Assignee -> Avatar(first.assignee!!, size = 20.dp)
        }
        Row(
            Modifier.weight(1f),
            horizontalArrangement = Arrangement.spacedBy(Space.sm),
            verticalAlignment = Alignment.CenterVertically
        ) {
            Text(
                column.name,
                style = Tracklet.type.bodyStrong,
                color = Tracklet.colors.text,
                maxLines = 1,
                overflow = TextOverflow.Ellipsis,
                modifier = Modifier.weight(1f, fill = false).semantics { heading() }
            )
            Text(count.toString(), style = Tracklet.type.caption, color = Tracklet.colors.textTertiary)
        }
        if (desktop) {
            // Folding is in the menu.
            DesktopButton(add, glyph = TrackletIcons.Plus, name = SharedWords.listNewIn(column.name))
            DesktopButton(menu, glyph = TrackletIcons.More, name = SharedWords.boardColumnOptions(column.name))
        } else {
            GlyphButton(TrackletIcons.ChevronDown, SharedWords.boardFold(column.name), fold)
            GlyphButton(TrackletIcons.More, SharedWords.boardColumnOptions(column.name), menu)
        }
    }
}

/** The cards of one column, in a list of their own so that a long column scrolls by itself. */
@OptIn(ExperimentalFoundationApi::class)
@Composable
private fun Cards(column: BoardColumn, folded: Boolean, parts: BoardParts, carrying: Carrying, all: List<BoardColumn>) {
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
    val slot = carrying.over?.takeIf { it.first == column.key }?.second
    val beforeId = slot?.let { at -> column.rows.filter { it.id != carrying.card?.id }.getOrNull(at)?.id }
    val desktop = LocalLook.current == Look.Desktop
    val ground = Tracklet.colors.groupHeader
    LazyColumn(
        Modifier
            .width(ColumnWidth)
            .fillMaxHeight()
            .then(if (desktop) Modifier.columnGround(list, ground).padding(horizontal = Space.sm) else Modifier)
            .bringIntoViewRequester(reveal)
            .onGloballyPositioned { carrying.columns[column.key] = it.boundsInWindow() },
        state = list,
        verticalArrangement = Arrangement.spacedBy(Space.sm),
        contentPadding = PaddingValues(bottom = Space.xl)
    ) {
        column.rows.forEach { row ->
            if (slot != null && row.id == beforeId) item(key = "slot") { Slot() }
            item(key = row.id) { Card(row, parts, carrying, all) }
        }
        if (slot != null && beforeId == null) item(key = "slot") { Slot() }
    }
}

/** The tint under a column's cards, which ends where they do. */
private fun Modifier.columnGround(list: LazyListState, fill: Color): Modifier = drawBehind {
    val last = list.layoutInfo.visibleItemsInfo.lastOrNull()
    val end = ((last?.let { it.offset + it.size } ?: 0) + Space.sm.toPx()).coerceAtMost(size.height)
    val corner = 8.dp.toPx()
    // Rounded at the foot only: the head above rounds the top.
    clipRect(bottom = end) {
        drawRoundRect(fill, Offset(0f, -corner), Size(size.width, end + corner), CornerRadius(corner))
    }
}

/** Where the carried card will land. */
@Composable
private fun Slot() {
    Box(Modifier.fillMaxWidth().height(3.dp).background(Tracklet.colors.accent, RoundedCornerShape(2.dp)))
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
                        // Carrying is by columns: a lane's cards are read, not moved.
                        if (!shut) lane.cells[at].forEach { Card(it, parts, null, columns) }
                    }
                }
            }
        }
    }
}

/** One issue on the board, and what moves it: a press that slips is a carry, a long press a menu. */
@OptIn(ExperimentalFoundationApi::class)
@Composable
private fun Card(row: IssueRowState, parts: BoardParts, carrying: Carrying?, columns: List<BoardColumn>) {
    val state = parts.state
    val marks = RowMarks(selected = row.id in state.selection.selected, cursor = row.id == state.cursor)
    val interactions = remember { MutableInteractionSource() }
    val haptic = LocalHapticFeedback.current
    val menu = { parts.actions.show(ListOverlay.Actions(row.id)) }
    // The gesture below is started once: what it calls must be what is current when it does.
    val live by rememberUpdatedState(parts)
    val shownColumns by rememberUpdatedState(columns)
    var frame by remember { mutableStateOf(Rect.Zero) }
    val mine = carrying?.card?.id == row.id
    Box(
        Modifier
            .alpha(if (mine) 0.35f else 1f)
            .onGloballyPositioned {
                frame = it.boundsInWindow()
                carrying?.cards?.put(row.id, frame)
            }
            .pointerHoverIcon(PointerIcon.Hand)
            .rowMarks(marks, interactions, CardShape)
            .rowPointer(parts.pointer(row.id))
            .then(
                if (carrying == null) {
                    Modifier
                } else {
                    Modifier.carriable(
                        onCarry = { grab ->
                            carrying.card = row
                            carrying.grab = grab
                            carrying.size = IntSize(frame.width.toInt(), frame.height.toInt())
                            carrying.at = frame.topLeft + grab
                            carrying.over = carrying.target(shownColumns)
                            haptic.performHapticFeedback(HapticFeedbackType.LongPress)
                        },
                        onMove = { position ->
                            carrying.at = frame.topLeft + position
                            carrying.over = carrying.target(shownColumns)
                        },
                        onDrop = { carried ->
                            val over = carrying.over
                            carrying.card = null
                            carrying.over = null
                            if (carried && over != null) live.actions.move(CardMove(row.id, over.first, over.second))
                        },
                        onMenu = { live.actions.show(ListOverlay.Actions(row.id)) }
                    )
                }
            )
            .combinedClickable(
                interactionSource = interactions,
                indication = null,
                onClick = { parts.actions.open(row.id) },
                onLongClick = menu.takeIf { carrying == null },
                onLongClickLabel = SharedWords.rowActions
            )
            .semantics {
                onLongClick(SharedWords.rowActions) {
                    menu()
                    true
                }
            }
    ) {
        val hovered by interactions.collectIsHoveredAsState()
        val lit = hovered && LocalLook.current == Look.Desktop && !LocalInputModality.current.keyboard
        CardFace(row, parts.assignees, marks, lit)
    }
}

/** What a card says: who it is, what it says and where it stands. */
@Composable
private fun CardFace(row: IssueRowState, assignees: Boolean, marks: RowMarks, lit: Boolean = false) {
    Column(
        Modifier
            .fillMaxWidth()
            .clip(CardShape)
            .background(if (lit) Tracklet.colors.rowHover else Tracklet.colors.card, CardShape)
            .border(
                1.dp,
                when {
                    marks.cursor -> Tracklet.colors.borderFocus
                    lit -> Tracklet.colors.borderStrong
                    else -> Tracklet.colors.borderSubtle
                },
                CardShape
            )
            .heightIn(min = Space.touch)
            .padding(Space.md),
        verticalArrangement = Arrangement.spacedBy(Space.sm)
    ) {
        // A laptop's card has its priority beside its number, and its project and day at its foot.
        val desktop = LocalLook.current == Look.Desktop
        Row(verticalAlignment = Alignment.CenterVertically, horizontalArrangement = Arrangement.spacedBy(Space.sm)) {
            if (desktop) PriorityGlyph(row.priority)
            Text(
                row.identifier.ifEmpty { SharedWords.boardWaiting },
                style = Tracklet.type.caption,
                color = Tracklet.colors.textTertiary,
                modifier = Modifier.weight(1f)
            )
            if (assignees) row.assignee?.let { Avatar(it, size = 20.dp) }
        }
        Text(
            row.title,
            style = Tracklet.type.body,
            color = Tracklet.colors.text,
            maxLines = 3,
            overflow = TextOverflow.Ellipsis
        )
        Row(horizontalArrangement = Arrangement.spacedBy(Space.sm), verticalAlignment = Alignment.CenterVertically) {
            if (desktop) {
                ProjectTag(row)
                Spacer(Modifier.weight(1f))
                DueDay(row)
            } else {
                PriorityGlyph(row.priority)
                StatusGlyph(row.status, row.statusName, size = 16.dp)
            }
        }
    }
}

/**
 * Carry the card: a mouse's primary button once it has moved a few pixels, a finger after a long
 * press (which, lifted without moving, is the card's menu). The position given is in the card.
 */
private fun Modifier.carriable(
    onCarry: (Offset) -> Unit,
    onMove: (Offset) -> Unit,
    onDrop: (carried: Boolean) -> Unit,
    onMenu: () -> Unit
): Modifier = pointerInput(Unit) {
    awaitEachGesture {
        val down = awaitFirstDown(requireUnconsumed = false, pass = PointerEventPass.Initial)
        val touch = down.type == PointerType.Touch
        if (!touch && !currentEvent.buttons.isPrimaryPressed) return@awaitEachGesture
        val starts = if (touch) heldStill(down) else slipped(down)
        if (!starts) return@awaitEachGesture
        onCarry(down.position)
        val moved = follow(down, onMove)
        if (!moved && touch) onMenu()
        // A mouse that slipped has carried the card; a finger that did not move has opened its menu.
        onDrop(moved || !touch)
    }
}

/** Whether a finger stayed down and still for the long press: else it was a tap or a swipe. */
private suspend fun AwaitPointerEventScope.heldStill(down: PointerInputChange): Boolean {
    var lost = false
    withTimeoutOrNull(viewConfiguration.longPressTimeoutMillis) {
        while (!lost) {
            val change = awaitPointerEvent(PointerEventPass.Initial).changes.firstOrNull { it.id == down.id }
            lost =
                change == null || !change.pressed ||
                (change.position - down.position).getDistance() > viewConfiguration.touchSlop
        }
    }
    return !lost
}

/** Whether a mouse moved a few pixels with its button down: before that it is a click. */
private suspend fun AwaitPointerEventScope.slipped(down: PointerInputChange): Boolean {
    while (true) {
        val change = awaitPointerEvent(PointerEventPass.Initial).changes.firstOrNull { it.id == down.id }
        if (change == null || !change.pressed) return false
        if ((change.position - down.position).getDistance() > viewConfiguration.touchSlop) return true
    }
}

/** Follow the pointer until it is let go, using up what it does; whether it moved more than a slip. */
private suspend fun AwaitPointerEventScope.follow(down: PointerInputChange, onMove: (Offset) -> Unit): Boolean {
    var moved = false
    var held = true
    while (held) {
        val change = awaitPointerEvent(PointerEventPass.Initial).changes.firstOrNull { it.id == down.id }
        held = change?.pressed == true
        change?.consume()
        if (change != null && held) {
            moved = moved || (change.position - down.position).getDistance() > viewConfiguration.touchSlop
            onMove(change.position)
        }
    }
    return moved
}
