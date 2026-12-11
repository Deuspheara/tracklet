package app.tavren.tracklet.feature.issues.list

import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.PaddingValues
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxHeight
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.lazy.rememberLazyListState
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.CompositionLocalProvider
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.derivedStateOf
import androidx.compose.runtime.getValue
import androidx.compose.runtime.key
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import app.tavren.tracklet.designsystem.InputModality
import app.tavren.tracklet.designsystem.Loading
import app.tavren.tracklet.designsystem.LocalInputModality
import app.tavren.tracklet.designsystem.LocalLook
import app.tavren.tracklet.designsystem.Look
import app.tavren.tracklet.designsystem.Notice
import app.tavren.tracklet.designsystem.PropertyPicker
import app.tavren.tracklet.designsystem.Refreshable
import app.tavren.tracklet.designsystem.RowMarks
import app.tavren.tracklet.designsystem.RowPointer
import app.tavren.tracklet.designsystem.ScreenAction
import app.tavren.tracklet.designsystem.Space
import app.tavren.tracklet.designsystem.Tracklet
import app.tavren.tracklet.designsystem.WordButton
import app.tavren.tracklet.designsystem.bottomClearance
import app.tavren.tracklet.designsystem.commandKeys
import app.tavren.tracklet.designsystem.generated.TrackletIcons
import app.tavren.tracklet.designsystem.issueItemIndex
import app.tavren.tracklet.designsystem.issueSectionItems
import app.tavren.tracklet.designsystem.keyboardCommands
import app.tavren.tracklet.designsystem.keyboardHome
import app.tavren.tracklet.designsystem.pointerModality
import app.tavren.tracklet.designsystem.rememberKeySequencer
import app.tavren.tracklet.designsystem.rememberShortcutsHelper
import app.tavren.tracklet.feature.issues.parts.ActionsCard
import app.tavren.tracklet.feature.issues.parts.DisplayCard
import app.tavren.tracklet.feature.issues.parts.DisplayMenu
import app.tavren.tracklet.feature.issues.parts.FilterBar
import app.tavren.tracklet.feature.issues.parts.FilterCard
import app.tavren.tracklet.feature.issues.parts.FilterMenu
import app.tavren.tracklet.feature.issues.parts.RowContextMenu
import app.tavren.tracklet.feature.issues.parts.RowMenuActions
import app.tavren.tracklet.feature.issues.parts.ViewCard
import app.tavren.tracklet.feature.issues.parts.ViewKeeping
import app.tavren.tracklet.model.IssueEdit
import app.tavren.tracklet.model.IssueFilter
import app.tavren.tracklet.model.ListChoice
import app.tavren.tracklet.model.MyIssuesFilter
import app.tavren.tracklet.model.ViewScope
import app.tavren.tracklet.presentation.CardMove
import app.tavren.tracklet.presentation.IssueProperty
import app.tavren.tracklet.presentation.SharedWords
import app.tavren.tracklet.presentation.commands.Command
import app.tavren.tracklet.presentation.commands.Scope
import app.tavren.tracklet.presentation.menu.IssueAction
import app.tavren.tracklet.presentation.message

/** How many rows from the end the next page is asked for. */
private const val PREFETCH = 20

/** What a list of issues can ask for. */
internal data class IssueListActions(
    val choose: (MyIssuesFilter) -> Unit = {},
    val open: (id: String) -> Unit = {},
    val refresh: () -> Unit = {},
    val more: () -> Unit = {},
    val compose: () -> Unit = {},
    val show: (ListOverlay) -> Unit = {},
    val close: () -> Unit = {},
    val see: (ListChoice) -> Unit = {},
    val edit: (IssueEdit) -> Unit = {},
    val favorite: () -> Unit = {},
    /** A key's command; the screen does what the list cannot. */
    val key: (Command) -> ListKey = { ListKey.Ignored },
    /** A click with Shift or Control: true when it selected. */
    val click: (id: String, shift: Boolean, primary: Boolean) -> Boolean = { _, _, _ -> false },
    val point: (id: String) -> Unit = {},
    /** A row's menu, from the secondary button. */
    val menu: (id: String) -> Unit = {},
    /** One property of every selected issue, from the bulk bar. */
    val pick: (IssueProperty) -> Unit = {},
    val clearSelection: () -> Unit = {},
    /** An entry of a row's menu. */
    val perform: (IssueAction, String) -> Unit = { _, _ -> },
    /** The words Copy puts on the clipboard. */
    val clipboard: (IssueAction, String) -> String? = { _, _ -> null },
    /** Keep the list as a view, or change the view it is of. */
    val saveView: (String, ViewScope) -> Unit = { _, _ -> },
    val deleteView: () -> Unit = {},
    /** A card of the board put in a column, at a place in it. */
    val move: (CardMove) -> Unit = {},
    /** A row of the list dropped on a group. */
    val drop: (id: String, group: String) -> Unit = { _, _ -> },
    /** A row of the list dropped on another with Alt: it becomes a sub-issue of it. */
    val adopt: (id: String, parent: String) -> Unit = { _, _ -> },
    /** Show the figures about the list beside it, or hide them. */
    val toggleInsights: () -> Unit = {}
)

internal fun IssueListViewModel.actions(open: (id: String) -> Unit, compose: () -> Unit) = IssueListActions(
    choose = ::choose,
    open = open,
    refresh = ::refresh,
    more = ::loadMore,
    compose = compose,
    show = ::open,
    close = ::close,
    see = ::see,
    edit = ::edit,
    favorite = ::toggleFavorite,
    key = ::key,
    click = ::click,
    point = ::point,
    menu = ::menu,
    pick = ::pickForSelection,
    clearSelection = ::clearSelection,
    perform = ::perform,
    clipboard = ::clipboard,
    saveView = ::saveView,
    deleteView = ::deleteView,
    move = ::moveCard,
    drop = ::dropOnGroup,
    adopt = ::adopt,
    toggleInsights = ::toggleInsights
)

/** The commands a list answers from a keyboard. */
private val LIST_SCOPES = listOf(Scope.Rows, Scope.ListRows, Scope.AllRows, Scope.List, Scope.App, Scope.Global)

/** A board's: the arrows go between its columns, and ranges of rows are a list's. */
private val BOARD_SCOPES = listOf(Scope.Rows, Scope.AllRows, Scope.Board, Scope.List, Scope.App, Scope.Global)

/**
 * A list's screen with a keyboard and a mouse: its keys, where they arrive, and the modality its
 * rows read. Without a keyboard or a mouse it changes nothing.
 */
@Composable
internal fun ListInput(actions: IssueListActions, board: Boolean = false, content: @Composable () -> Unit) {
    val modality = remember { InputModality() }
    val sequencer = rememberKeySequencer(keyboardCommands)
    val help = rememberShortcutsHelper()
    Box(
        Modifier
            .fillMaxSize()
            .commandKeys(sequencer, if (board) BOARD_SCOPES else LIST_SCOPES, modality) { command ->
                when (val asked = actions.key(command)) {
                    ListKey.Done -> true
                    ListKey.Ignored -> false
                    ListKey.Compose -> true.also { actions.compose() }
                    ListKey.Help -> true.also { help() }
                    is ListKey.Open -> true.also { actions.open(asked.issueId) }
                }
            }
            .pointerModality(modality)
            .keyboardHome()
    ) {
        CompositionLocalProvider(LocalInputModality provides modality) { content() }
    }
}

/**
 * The issues of a list under whatever heads its screen. `assignees` for one where they differ.
 * The cards of [IssueListOverlay] are drawn over the whole screen.
 */
@Composable
internal fun IssueListBody(state: IssueListState, actions: IssueListActions, assignees: Boolean = true) {
    Row(Modifier.fillMaxSize()) {
        Column(Modifier.weight(1f).fillMaxHeight()) {
            Narrowed(state, actions)
            // Each list, and each way of seeing it, keeps its own scroll position.
            key(state.title, state.filter, state.choice) {
                if (state.onBoard()) IssueBoard(state, actions, assignees) else Rows(state, actions, assignees)
            }
        }
        // The figures are of every issue the list holds, which a phone has no room to show beside it.
        if (state.insights && LocalLook.current != Look.Phone) InsightsPanel(state.asks)
    }
}

/** What a wide window's menu offers of the figures beside the list. */
internal fun IssueListState.insightsAction(actions: IssueListActions) = ScreenAction(
    if (insights) SharedWords.listHideInsights else SharedWords.listShowInsights,
    actions.toggleInsights,
    TrackletIcons.Estimate
)

/** Says that not everything is listed, and takes the filters off. */
@Composable
private fun Narrowed(state: IssueListState, actions: IssueListActions) {
    val parts = if (state.narrows) state.choice.filter.parts else 0
    if (parts == 0) return
    if (LocalLook.current != Look.Phone) {
        FilterBar(
            state.choice.filter,
            state.directory,
            { actions.show(ListOverlay.Filter) },
            { actions.see(state.choice.copy(filter = it)) }
        )
        return
    }
    Row(
        Modifier.fillMaxWidth().padding(horizontal = Space.sm),
        horizontalArrangement = Arrangement.SpaceBetween,
        verticalAlignment = Alignment.CenterVertically
    ) {
        WordButton(
            SharedWords.listFilteredBy(parts),
            { actions.show(ListOverlay.Filter) },
            quiet = true
        )
        WordButton(SharedWords.listClear, { actions.see(state.choice.copy(filter = IssueFilter())) })
    }
}

private fun pointerOf(id: String, actions: IssueListActions) = RowPointer(
    onMenu = { actions.menu(id) },
    onModifiedClick = { shift, primary -> actions.click(id, shift, primary) },
    onFocus = { actions.point(id) }
)

/** The card lying over a list, if one does. */
@Composable
internal fun IssueListOverlay(state: IssueListState, actions: IssueListActions) {
    when (val over = state.overlay) {
        null -> Unit

        ListOverlay.Display -> if (LocalLook.current == Look.Phone) {
            DisplayCard(
                state.choice.view,
                { actions.see(state.choice.copy(view = it)) },
                actions.close
            )
        } else {
            DisplayMenu(
                state.choice.view,
                { actions.see(state.choice.copy(view = it)) },
                state.keeping(),
                { actions.show(ListOverlay.SaveView) },
                actions.close
            )
        }

        ListOverlay.Filter -> if (LocalLook.current == Look.Phone) {
            FilterCard(
                state.choice.filter,
                state.directory,
                { actions.see(state.choice.copy(filter = it)) },
                actions.close
            )
        } else {
            FilterMenu(
                state.choice.filter,
                state.directory,
                { actions.see(state.choice.copy(filter = it)) },
                state.keeping(),
                { actions.show(ListOverlay.SaveView) },
                actions.close
            )
        }

        ListOverlay.SaveView -> ViewCard(
            state.savedView,
            state.team,
            actions.saveView,
            actions.deleteView,
            actions.close
        )

        is ListOverlay.Actions -> state.acting?.let { issue ->
            val many = over.targets.size
            val title = if (many > 1) SharedWords.insightsIssues(many) else issue.identifier.ifEmpty { issue.title }
            if (LocalLook.current == Look.Phone) {
                ActionsCard(
                    title,
                    onOpen = {
                        actions.close()
                        actions.open(issue.id)
                    },
                    onChange = { actions.show(ListOverlay.Property(issue.id, it, over.targets)) },
                    onClose = actions.close
                )
            } else {
                RowContextMenu(
                    title,
                    over.issueId,
                    issue,
                    state,
                    state.directory,
                    RowMenuActions(actions.close, actions.open, actions.edit, actions.perform, actions.clipboard)
                )
            }
        }

        is ListOverlay.Peek -> state.acting?.let { issue ->
            PeekCard(
                issue,
                state.directory,
                onOpen = {
                    actions.close()
                    actions.open(issue.id)
                },
                onClose = actions.close
            )
        }

        is ListOverlay.Property -> {
            val issue = state.acting
            val directory = state.directory
            if (issue != null && directory != null) {
                PropertyPicker(over.property, issue, directory, actions.edit, actions.close)
            }
        }
    }
}

@Composable
private fun Rows(state: IssueListState, actions: IssueListActions, assignees: Boolean) {
    val list = rememberLazyListState()
    val nearEnd by remember {
        derivedStateOf {
            val info = list.layoutInfo
            val shown = info.visibleItemsInfo.lastOrNull()?.index ?: 0
            shown >= info.totalItemsCount - PREFETCH
        }
    }
    LaunchedEffect(nearEnd, state.hasMore, state.sections) {
        if (nearEnd && state.hasMore && state.failure == null) actions.more()
    }
    // The cursor stays in sight as the keys move it.
    LaunchedEffect(state.cursor) {
        val cursor = state.cursor ?: return@LaunchedEffect
        if (list.layoutInfo.visibleItemsInfo.none { it.key == cursor }) {
            val index = issueItemIndex(state.sections, cursor)
            if (index >= 0) list.animateScrollToItem(index)
        }
    }
    // One per row, so that a row's pointer input is not started anew at each change.
    val pointers = remember(actions) { mutableMapOf<String, RowPointer>() }
    var dropOn by remember { mutableStateOf<String?>(null) }
    val wide = LocalLook.current != Look.Phone
    Refreshable(state.refreshing, actions.refresh, Modifier.fillMaxSize()) {
        LazyColumn(
            Modifier.fillMaxSize().then(
                if (wide) {
                    Modifier.dragToGroup(list, state.sections, { dropOn = it }) { id, group, onto, alt ->
                        if (alt && onto != null) actions.adopt(id, onto) else actions.drop(id, group)
                    }
                } else {
                    Modifier
                }
            ),
            state = list,
            contentPadding = PaddingValues(bottom = bottomClearance())
        ) {
            if (state.sections.isEmpty()) {
                // Still inside the list, so that it can be pulled.
                item(key = "empty") {
                    val failure = state.failure
                    Notice(
                        when {
                            state.missing -> SharedWords.listGone
                            state.loading -> SharedWords.listLoading
                            failure != null -> failure.message()
                            state.narrows && !state.choice.filter.isEmpty -> SharedWords.listNoMatch
                            else -> SharedWords.listEmpty
                        },
                        modifier = Modifier.fillParentMaxSize(),
                        loading = state.loading && !state.missing
                    ) {
                        if (failure != null) WordButton(SharedWords.listRetry, actions.refresh)
                    }
                }
                return@LazyColumn
            }
            issueSectionItems(
                state.sections,
                showAssignee = assignees,
                onOpen = actions.open,
                onAdd = { actions.compose() },
                onActions = { actions.show(ListOverlay.Actions(it)) },
                marks = { id -> RowMarks(selected = id in state.selection.selected, cursor = id == state.cursor) },
                pointer = { id -> pointers.getOrPut(id) { pointerOf(id, actions) } },
                dropOn = dropOn
            )
            state.failure?.let { failure ->
                item(key = "failure") {
                    Row(Modifier.padding(horizontal = Space.screen), verticalAlignment = Alignment.CenterVertically) {
                        Text(failure.message(), style = Tracklet.type.secondary, color = Tracklet.colors.danger)
                        WordButton(SharedWords.listRetry, actions.refresh)
                    }
                }
            }
            if (state.loadingMore) {
                item(key = "more") {
                    Row(Modifier.fillMaxWidth().padding(Space.lg), horizontalArrangement = Arrangement.Center) {
                        Loading(SharedWords.listLoadingMore)
                    }
                }
            }
        }
    }
}

/** What the list's popovers offer of keeping it as a view: a list of one's own saved, or a view's own. */
private fun IssueListState.keeping(): ViewKeeping = when {
    savedView != null -> if (canEditView) ViewKeeping.Edit else ViewKeeping.None
    else -> ViewKeeping.Save
}
