package app.tavren.tracklet.feature.issues.list

import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.PaddingValues
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.lazy.rememberLazyListState
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.derivedStateOf
import androidx.compose.runtime.getValue
import androidx.compose.runtime.key
import androidx.compose.runtime.remember
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import app.tavren.tracklet.designsystem.Loading
import app.tavren.tracklet.designsystem.Notice
import app.tavren.tracklet.designsystem.PropertyPicker
import app.tavren.tracklet.designsystem.Refreshable
import app.tavren.tracklet.designsystem.Space
import app.tavren.tracklet.designsystem.Tracklet
import app.tavren.tracklet.designsystem.WordButton
import app.tavren.tracklet.designsystem.bottomClearance
import app.tavren.tracklet.designsystem.issueSectionItems
import app.tavren.tracklet.feature.issues.parts.ActionsCard
import app.tavren.tracklet.feature.issues.parts.DisplayCard
import app.tavren.tracklet.feature.issues.parts.FilterCard
import app.tavren.tracklet.model.IssueEdit
import app.tavren.tracklet.model.IssueFilter
import app.tavren.tracklet.model.ListChoice
import app.tavren.tracklet.model.MyIssuesFilter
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
    val favorite: () -> Unit = {}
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
    favorite = ::toggleFavorite
)

/**
 * The issues of a list under whatever heads its screen. `assignees` for one where they differ.
 * The cards of [IssueListOverlay] are drawn over the whole screen.
 */
@Composable
internal fun IssueListBody(state: IssueListState, actions: IssueListActions, assignees: Boolean = true) {
    Narrowed(state, actions)
    // Each list, and each way of seeing it, keeps its own scroll position.
    key(state.title, state.filter, state.choice) { Rows(state, actions, assignees) }
}

/** Says that not everything is listed, and takes the filters off. */
@Composable
private fun Narrowed(state: IssueListState, actions: IssueListActions) {
    val parts = if (state.narrows) state.choice.filter.parts else 0
    if (parts == 0) return
    Row(
        Modifier.fillMaxWidth().padding(horizontal = Space.sm),
        horizontalArrangement = Arrangement.SpaceBetween,
        verticalAlignment = Alignment.CenterVertically
    ) {
        WordButton(
            if (parts == 1) "Filtered by 1 property" else "Filtered by $parts properties",
            { actions.show(ListOverlay.Filter) },
            quiet = true
        )
        WordButton("Clear", { actions.see(state.choice.copy(filter = IssueFilter())) })
    }
}

/** The card lying over a list, if one does. */
@Composable
internal fun IssueListOverlay(state: IssueListState, actions: IssueListActions) {
    when (val over = state.overlay) {
        null -> Unit

        ListOverlay.Display -> DisplayCard(
            state.choice.view,
            { actions.see(state.choice.copy(view = it)) },
            actions.close
        )

        ListOverlay.Filter -> FilterCard(
            state.choice.filter,
            state.directory,
            { actions.see(state.choice.copy(filter = it)) },
            actions.close
        )

        is ListOverlay.Actions -> state.acting?.let { issue ->
            ActionsCard(
                issue.identifier.ifEmpty { issue.title },
                onOpen = {
                    actions.close()
                    actions.open(issue.id)
                },
                onChange = { actions.show(ListOverlay.Property(issue.id, it)) },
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
    Refreshable(state.refreshing, actions.refresh, Modifier.fillMaxSize()) {
        LazyColumn(
            Modifier.fillMaxSize(),
            state = list,
            contentPadding = PaddingValues(bottom = bottomClearance())
        ) {
            if (state.sections.isEmpty()) {
                // Still inside the list, so that it can be pulled.
                item(key = "empty") {
                    val failure = state.failure
                    Notice(
                        when {
                            state.missing -> "This view is no longer here"
                            state.loading -> "Loading issues…"
                            failure != null -> failure.message()
                            state.narrows && !state.choice.filter.isEmpty -> "No issues match these filters"
                            else -> "No issues"
                        },
                        modifier = Modifier.fillParentMaxSize(),
                        loading = state.loading && !state.missing
                    ) {
                        if (failure != null) WordButton("Try again", actions.refresh)
                    }
                }
                return@LazyColumn
            }
            issueSectionItems(
                state.sections,
                showAssignee = assignees,
                onOpen = actions.open,
                onAdd = { actions.compose() },
                onActions = { actions.show(ListOverlay.Actions(it)) }
            )
            state.failure?.let { failure ->
                item(key = "failure") {
                    Row(Modifier.padding(horizontal = Space.screen), verticalAlignment = Alignment.CenterVertically) {
                        Text(failure.message(), style = Tracklet.type.secondary, color = Tracklet.colors.danger)
                        WordButton("Try again", actions.refresh)
                    }
                }
            }
            if (state.loadingMore) {
                item(key = "more") {
                    Row(Modifier.fillMaxWidth().padding(Space.lg), horizontalArrangement = Arrangement.Center) {
                        Loading("Loading more issues")
                    }
                }
            }
        }
    }
}
