package app.tavren.tracklet.feature.inbox

import androidx.compose.foundation.background
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.PaddingValues
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.lazy.LazyListScope
import androidx.compose.foundation.lazy.LazyListState
import androidx.compose.foundation.lazy.items
import androidx.compose.foundation.lazy.rememberLazyListState
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.material3.HorizontalDivider
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.CompositionLocalProvider
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.runtime.snapshots.Snapshot
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.unit.dp
import androidx.lifecycle.Lifecycle
import androidx.lifecycle.compose.LifecycleEventEffect
import androidx.lifecycle.compose.collectAsStateWithLifecycle
import app.tavren.tracklet.designsystem.ActionMenu
import app.tavren.tracklet.designsystem.Chip
import app.tavren.tracklet.designsystem.CircleButton
import app.tavren.tracklet.designsystem.DesktopButton
import app.tavren.tracklet.designsystem.InputModality
import app.tavren.tracklet.designsystem.LocalInputModality
import app.tavren.tracklet.designsystem.LocalLook
import app.tavren.tracklet.designsystem.Look
import app.tavren.tracklet.designsystem.Notice
import app.tavren.tracklet.designsystem.Refreshable
import app.tavren.tracklet.designsystem.RowMarks
import app.tavren.tracklet.designsystem.RowPointer
import app.tavren.tracklet.designsystem.Screen
import app.tavren.tracklet.designsystem.ScreenAction
import app.tavren.tracklet.designsystem.ScreenActions
import app.tavren.tracklet.designsystem.ScreenHeader
import app.tavren.tracklet.designsystem.Space
import app.tavren.tracklet.designsystem.Tracklet
import app.tavren.tracklet.designsystem.WordButton
import app.tavren.tracklet.designsystem.bottomClearance
import app.tavren.tracklet.designsystem.commandKeys
import app.tavren.tracklet.designsystem.generated.TrackletIcons
import app.tavren.tracklet.designsystem.keyboardCommands
import app.tavren.tracklet.designsystem.keyboardHome
import app.tavren.tracklet.designsystem.pointerModality
import app.tavren.tracklet.designsystem.rememberKeySequencer
import app.tavren.tracklet.designsystem.rememberShortcutsHelper
import app.tavren.tracklet.model.InboxView
import app.tavren.tracklet.presentation.SharedWords
import app.tavren.tracklet.presentation.commands.Command
import app.tavren.tracklet.presentation.commands.Scope
import app.tavren.tracklet.presentation.message
import org.koin.compose.viewmodel.koinViewModel

/** Everything the inbox screen can ask for. */
internal data class InboxActions(
    val compose: () -> Unit = {},
    val refresh: () -> Unit = {},
    val choose: (InboxView) -> Unit = {},
    val filter: (Boolean) -> Unit = {},
    val readAll: () -> Unit = {},
    val open: (NoticeRow) -> Unit = {},
    /** Open, or with null close, what can be done with one notification. */
    val actOn: (NoticeRow?) -> Unit = {},
    val setRead: (NoticeRow, Boolean) -> Unit = { _, _ -> },
    val snooze: (NoticeRow, Long) -> Unit = { _, _ -> },
    val unsnooze: (NoticeRow) -> Unit = {},
    val archive: (NoticeRow) -> Unit = {},
    val turnOnPush: () -> Unit = {},
    val declinePush: () -> Unit = {},
    /** A key's command; the screen does what the inbox cannot. */
    val key: (Command) -> InboxKey = { InboxKey.Ignored },
    val point: (NoticeRow) -> Unit = {}
)

private fun InboxViewModel.actions(onOpen: (String) -> Unit, onCompose: () -> Unit) = InboxActions(
    compose = onCompose,
    refresh = ::refresh,
    choose = ::choose,
    filter = ::filter,
    readAll = ::readAll,
    open = { row ->
        opened(row)
        // One that is about no issue has nothing to show but what can be done with it.
        val issue = row.notice.issue
        if (issue != null) onOpen(issue.id) else actOn(row)
    },
    actOn = ::actOn,
    setRead = ::setRead,
    snooze = ::snooze,
    unsnooze = ::unsnooze,
    archive = ::archive,
    turnOnPush = ::turnOnPush,
    declinePush = ::declinePush,
    key = ::key,
    point = ::point
)

/** The commands the inbox answers from a keyboard. */
private val INBOX_SCOPES = listOf(Scope.Inbox, Scope.Rows, Scope.List, Scope.App, Scope.Global)

/** The inbox. `onOpen` shows the issue of a notification. */
@Composable
fun InboxScreen(onOpen: (issueId: String) -> Unit, onCompose: () -> Unit, model: InboxViewModel = koinViewModel()) {
    val state by model.state.collectAsStateWithLifecycle()
    LifecycleEventEffect(Lifecycle.Event.ON_RESUME) { model.shown() }
    InboxContent(state, remember(model, onOpen, onCompose) { model.actions(onOpen, onCompose) })
}

@Composable
internal fun InboxContent(state: InboxState, actions: InboxActions) {
    val modality = remember { InputModality() }
    val sequencer = rememberKeySequencer(keyboardCommands)
    val help = rememberShortcutsHelper()
    Box(
        Modifier
            .fillMaxSize()
            .commandKeys(sequencer, INBOX_SCOPES, modality) { command ->
                when (val asked = actions.key(command)) {
                    InboxKey.Done -> true
                    InboxKey.Ignored -> false
                    InboxKey.Compose -> true.also { actions.compose() }
                    InboxKey.Help -> true.also { help() }
                    is InboxKey.Open -> true.also { actions.open(asked.row) }
                }
            }
            .pointerModality(modality)
            .keyboardHome()
    ) {
        CompositionLocalProvider(LocalInputModality provides modality) {
            Listing(state, actions)
            state.acting?.let { ActionsCard(it, actions) }
            if (state.filtering) KindsCard(state.view, actions.choose) { actions.filter(false) }
        }
    }
}

@Composable
private fun Listing(state: InboxState, actions: InboxActions) {
    val list = rememberTopKeptState(state.rows.firstOrNull()?.notice?.id)
    // The cursor stays in sight as the keys move it.
    LaunchedEffect(state.cursor) {
        val cursor = state.cursor ?: return@LaunchedEffect
        if (list.layoutInfo.visibleItemsInfo.none { it.key == cursor }) {
            val index = state.rows.indexOfFirst { it.notice.id == cursor }
            if (index >= 0) list.animateScrollToItem(index + if (state.offersPush) 1 else 0)
        }
    }
    Screen {
        ScreenHeader(stringResource(R.string.phone_inbox_title), TrackletIcons.Inbox) {
            HeaderActions(state.view, actions)
        }
        Refreshable(state.refreshing, actions.refresh, Modifier.fillMaxSize()) {
            LazyColumn(
                Modifier.fillMaxSize(),
                list,
                PaddingValues(bottom = bottomClearance())
            ) {
                if (state.offersPush) item(key = "push") { PushOffer(actions) }
                if (state.rows.isEmpty() && state.filteredOut == 0) empty(state, actions.refresh)
                items(state.rows, key = { it.notice.id }) { row ->
                    // A row that arrives or leaves is seen to, and the others make way.
                    Box(Modifier.animateItem()) {
                        NoticeLine(
                            row,
                            onClick = { actions.open(row) },
                            onActions = { actions.actOn(row) },
                            onArchive = { actions.archive(row) },
                            marks = RowMarks(
                                selected = LocalLook.current == Look.Desktop && row.notice.id == state.open,
                                cursor = row.notice.id == state.cursor
                            ),
                            pointer = remember(row, actions) {
                                RowPointer(
                                    onMenu = { actions.actOn(row) },
                                    // The inbox selects nothing: a modified click opens, as any.
                                    onModifiedClick = { _, _ -> false },
                                    onFocus = { actions.point(row) }
                                )
                            }
                        )
                    }
                }
                if (state.filteredOut > 0) {
                    item(key = "filtered") {
                        FilteredOut(state.filteredOut) { actions.choose(state.view.copy(kinds = emptySet())) }
                    }
                }
                state.failure?.takeIf { state.rows.isNotEmpty() }?.let { failure ->
                    item(key = "failure") {
                        Text(
                            failure.message(),
                            style = Tracklet.type.secondary,
                            color = Tracklet.colors.danger,
                            modifier = Modifier.padding(Space.screen)
                        )
                    }
                }
            }
        }
    }
}

/**
 * A list that, read from its top, stays at its top when `first` changes. A lazy list otherwise
 * holds on to the row that was first, and one put back or newly arrived above it goes unseen.
 */
@Composable
private fun rememberTopKeptState(first: String?): LazyListState {
    val list = rememberLazyListState()
    remember(first) {
        Snapshot.withoutReadObservation {
            if (list.firstVisibleItemIndex == 0 && list.firstVisibleItemScrollOffset == 0) list.requestScrollToItem(0)
        }
    }
    return list
}

@Composable
private fun HeaderActions(view: InboxView, actions: InboxActions) {
    fun toggle(label: String, on: Boolean, to: InboxView, first: Boolean = false) =
        ScreenAction(label, { actions.choose(to) }, checked = on, startsGroup = first)
    Row(
        horizontalArrangement = Arrangement.spacedBy(Space.sm),
        verticalAlignment = Alignment.CenterVertically
    ) {
        // While some are left out, the way back to the filter is in sight.
        val desktop = LocalLook.current == Look.Desktop
        if (desktop) {
            DesktopButton(
                { actions.filter(true) },
                glyph = TrackletIcons.Filter,
                name = stringResource(
                    if (view.kinds.isEmpty()) R.string.phone_inbox_filter else R.string.phone_inbox_filterOn
                ),
                chosen = view.kinds.isNotEmpty()
            )
        } else if (view.kinds.isNotEmpty()) {
            CircleButton(TrackletIcons.Filter, stringResource(R.string.phone_inbox_filterOn), { actions.filter(true) })
        }
        val entries = listOfNotNull(
            // A laptop has Filter beside this menu.
            ScreenAction(stringResource(R.string.phone_inbox_filter), {
                actions.filter(true)
            }, TrackletIcons.Filter).takeUnless { desktop },
            toggle(
                stringResource(R.string.phone_inbox_showSnoozed),
                view.showSnoozed,
                view.copy(showSnoozed = !view.showSnoozed),
                first = true
            ),
            toggle(stringResource(R.string.phone_inbox_showRead), view.showRead, view.copy(showRead = !view.showRead)),
            toggle(
                stringResource(R.string.phone_inbox_unreadFirst),
                view.unreadFirst,
                view.copy(unreadFirst = !view.unreadFirst)
            ),
            ScreenAction(
                stringResource(R.string.phone_inbox_readAll),
                actions.readAll,
                TrackletIcons.Check,
                startsGroup = true
            ),
            ScreenAction(stringResource(R.string.phone_inbox_refresh), actions.refresh, TrackletIcons.Cycle)
        )
        // New issue is in a laptop's sidebar, so its head has only the menu.
        if (desktop) {
            MoreButton(entries)
        } else {
            ScreenActions(
                ScreenAction(stringResource(R.string.phone_inbox_newIssue), actions.compose, TrackletIcons.Compose),
                entries
            )
        }
    }
}

@Composable
private fun MoreButton(entries: List<ScreenAction>) {
    var open by remember { mutableStateOf(false) }
    Box {
        DesktopButton({
            open = true
        }, glyph = TrackletIcons.More, name = stringResource(R.string.phone_inbox_moreOptions))
        ActionMenu(entries, open) { open = false }
    }
}

/** Why there is nothing to see. */
private fun LazyListScope.empty(state: InboxState, onRetry: () -> Unit) {
    item(key = "empty") {
        val failure = state.failure
        Notice(
            when {
                state.loading -> stringResource(R.string.phone_inbox_loading)
                failure != null -> failure.message()
                state.view.showRead -> stringResource(R.string.phone_inbox_empty)
                else -> stringResource(R.string.phone_inbox_emptyUnread)
            },
            modifier = Modifier.fillParentMaxSize(),
            glyph = TrackletIcons.Inbox.takeIf { !state.loading && failure == null },
            loading = state.loading
        ) {
            if (failure != null) WordButton(stringResource(R.string.phone_inbox_retry), onRetry)
        }
    }
}

/** Offered where it is clear what they would be about. */
@Composable
private fun PushOffer(actions: InboxActions) {
    Column(
        Modifier
            .fillMaxWidth()
            .padding(horizontal = Space.lg, vertical = Space.sm)
            .background(Tracklet.colors.controlActive, RoundedCornerShape(14.dp))
            .padding(start = Space.lg, end = Space.sm, top = Space.md, bottom = Space.xs)
    ) {
        Text(
            stringResource(R.string.phone_inbox_pushOffer),
            style = Tracklet.type.secondary,
            color = Tracklet.colors.text,
            modifier = Modifier.padding(end = Space.sm)
        )
        Row(Modifier.fillMaxWidth(), horizontalArrangement = Arrangement.End) {
            WordButton(stringResource(R.string.phone_inbox_pushNotNow), actions.declinePush, quiet = true)
            WordButton(stringResource(R.string.phone_inbox_pushTurnOn), actions.turnOnPush)
        }
    }
}

@Composable
private fun FilteredOut(count: Int, onClear: () -> Unit) {
    Column(Modifier.fillMaxWidth(), horizontalAlignment = Alignment.CenterHorizontally) {
        HorizontalDivider(color = Tracklet.colors.borderSubtle)
        Text(
            SharedWords.noticeHidden(count),
            style = Tracklet.type.caption,
            color = Tracklet.colors.textTertiary,
            modifier = Modifier.padding(top = Space.md, bottom = Space.xs)
        )
        val clear = stringResource(R.string.phone_inbox_clearFilters)
        Chip(clear, onClear, label = clear)
    }
}
