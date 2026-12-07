package app.tavren.tracklet.feature.browse

import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.PaddingValues
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.lazy.LazyListScope
import androidx.compose.foundation.lazy.items
import androidx.compose.material3.Icon
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.graphics.vector.ImageVector
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.semantics.heading
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.dp
import androidx.lifecycle.Lifecycle
import androidx.lifecycle.compose.LifecycleEventEffect
import androidx.lifecycle.compose.collectAsStateWithLifecycle
import app.tavren.tracklet.designsystem.Notice
import app.tavren.tracklet.designsystem.Refreshable
import app.tavren.tracklet.designsystem.Screen
import app.tavren.tracklet.designsystem.ScreenAction
import app.tavren.tracklet.designsystem.ScreenActions
import app.tavren.tracklet.designsystem.ScreenHeader
import app.tavren.tracklet.designsystem.Space
import app.tavren.tracklet.designsystem.Tracklet
import app.tavren.tracklet.designsystem.WordButton
import app.tavren.tracklet.designsystem.bottomClearance
import app.tavren.tracklet.designsystem.colorOf
import app.tavren.tracklet.designsystem.generated.TrackletIcons
import app.tavren.tracklet.designsystem.listTitleLines
import app.tavren.tracklet.model.Favorite
import app.tavren.tracklet.model.FavoriteKind
import app.tavren.tracklet.presentation.message
import org.koin.compose.viewmodel.koinViewModel
import org.koin.core.parameter.parametersOf

/** One of the switcher's lists. `onOpen` shows what a row is of. */
@Composable
fun BrowseScreen(
    section: BrowseSection,
    onOpen: (Favorite) -> Unit,
    onCompose: () -> Unit,
    /** What stands under the page's head, such as the ways to look at it. */
    bar: @Composable () -> Unit = {},
    model: BrowseViewModel = koinViewModel(key = section.name) { parametersOf(section) }
) {
    val state by model.state.collectAsStateWithLifecycle()
    LifecycleEventEffect(Lifecycle.Event.ON_RESUME) { model.shown() }
    BrowseContent(state, onOpen, onCompose, model::refresh, bar)
}

@Composable
internal fun BrowseContent(
    state: BrowseState,
    onOpen: (Favorite) -> Unit,
    onCompose: () -> Unit,
    onRefresh: () -> Unit,
    bar: @Composable () -> Unit = {}
) {
    Screen {
        ScreenHeader(state.section.name) {
            ScreenActions(
                primary = ScreenAction("New issue", onCompose, TrackletIcons.Compose),
                menu = listOf(ScreenAction("Refresh", onRefresh, TrackletIcons.Cycle))
            )
        }
        bar()
        Refreshable(state.refreshing, onRefresh, Modifier.fillMaxSize()) {
            LazyColumn(Modifier.fillMaxSize(), contentPadding = PaddingValues(bottom = bottomClearance())) {
                if (state.groups.isEmpty()) empty(state, onRefresh)
                state.groups.forEach { group -> group(group, onOpen) }
                state.failure?.takeIf { state.groups.isNotEmpty() }?.let { failure ->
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

private fun LazyListScope.empty(state: BrowseState, onRetry: () -> Unit) {
    item(key = "empty") {
        val failure = state.failure
        // Said at the top, where the first one will be.
        val atTop = state.section == BrowseSection.Favorites && !state.loading && failure == null
        Notice(
            when {
                state.loading -> "Loading…"
                failure != null -> failure.message()
                state.section == BrowseSection.Favorites -> "Your favorites will appear here."
                else -> "No ${state.section.name.lowercase()}"
            },
            modifier = if (atTop) Modifier.fillParentMaxWidth() else Modifier.fillParentMaxSize(),
            loading = state.loading
        ) {
            if (failure != null) WordButton("Try again", onRetry)
        }
    }
}

private fun LazyListScope.group(group: BrowseGroup, onOpen: (Favorite) -> Unit) {
    if (group.name.isNotEmpty()) {
        item(key = "group-${group.name}") {
            Text(
                group.name,
                style = Tracklet.type.secondary,
                color = Tracklet.colors.textTertiary,
                modifier = Modifier
                    .padding(start = Space.screen, top = Space.md, bottom = Space.sm)
                    .semantics { heading() }
            )
        }
    }
    items(group.rows, key = { "${it.target.kind}-${it.target.id}" }) { row ->
        Box(Modifier.animateItem()) { Line(row) { onOpen(row.target) } }
    }
}

private fun FavoriteKind.glyph(): ImageVector = when (this) {
    FavoriteKind.Project -> TrackletIcons.Projects
    FavoriteKind.View -> TrackletIcons.Views
    FavoriteKind.Team -> TrackletIcons.Teams
    FavoriteKind.Issue -> TrackletIcons.MyIssues
}

@Composable
private fun Line(row: BrowseRow, onClick: () -> Unit) {
    Row(
        Modifier
            .fillMaxWidth()
            .clickable(role = Role.Button, onClick = onClick)
            .heightIn(min = 52.dp)
            .padding(horizontal = Space.screen, vertical = Space.sm),
        horizontalArrangement = Arrangement.spacedBy(Space.md),
        verticalAlignment = Alignment.CenterVertically
    ) {
        Icon(
            row.target.kind.glyph(),
            // Its kind, for a list that holds several.
            contentDescription = row.target.kind.name,
            tint = if (row.color.isEmpty()) Tracklet.colors.textSecondary else colorOf(row.color),
            modifier = Modifier.size(20.dp)
        )
        Text(
            row.target.name,
            style = Tracklet.type.body,
            color = Tracklet.colors.text,
            maxLines = listTitleLines(),
            overflow = TextOverflow.Ellipsis,
            modifier = Modifier.weight(1f)
        )
        if (row.detail.isNotEmpty()) {
            Text(row.detail, style = Tracklet.type.secondary, color = Tracklet.colors.textTertiary, maxLines = 1)
        }
    }
}
