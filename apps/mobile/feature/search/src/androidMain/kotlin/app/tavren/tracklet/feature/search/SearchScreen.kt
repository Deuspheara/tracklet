package app.tavren.tracklet.feature.search

import androidx.compose.foundation.background
import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.PaddingValues
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.WindowInsets
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.ime
import androidx.compose.foundation.layout.navigationBars
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.union
import androidx.compose.foundation.layout.windowInsetsPadding
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.lazy.items
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.foundation.text.KeyboardActions
import androidx.compose.foundation.text.KeyboardOptions
import androidx.compose.material3.Icon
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
import androidx.compose.ui.focus.FocusRequester
import androidx.compose.ui.focus.focusRequester
import androidx.compose.ui.graphics.vector.ImageVector
import androidx.compose.ui.platform.LocalDensity
import androidx.compose.ui.platform.LocalFocusManager
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.heading
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.text.input.ImeAction
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.dp
import androidx.lifecycle.compose.collectAsStateWithLifecycle
import app.tavren.tracklet.designsystem.CapsuleChoice
import app.tavren.tracklet.designsystem.CircleButton
import app.tavren.tracklet.designsystem.CoversScreen
import app.tavren.tracklet.designsystem.Loading
import app.tavren.tracklet.designsystem.Notice
import app.tavren.tracklet.designsystem.PlainField
import app.tavren.tracklet.designsystem.ProjectMark
import app.tavren.tracklet.designsystem.Screen
import app.tavren.tracklet.designsystem.ScreenAction
import app.tavren.tracklet.designsystem.ScreenActions
import app.tavren.tracklet.designsystem.ScreenHeader
import app.tavren.tracklet.designsystem.Space
import app.tavren.tracklet.designsystem.StatusGlyph
import app.tavren.tracklet.designsystem.Tracklet
import app.tavren.tracklet.designsystem.bottomClearance
import app.tavren.tracklet.designsystem.colorOf
import app.tavren.tracklet.designsystem.generated.TrackletIcons
import app.tavren.tracklet.designsystem.listTitleLines
import app.tavren.tracklet.model.Companions
import app.tavren.tracklet.model.Favorite
import app.tavren.tracklet.model.FavoriteKind
import app.tavren.tracklet.presentation.label
import app.tavren.tracklet.presentation.message
import org.koin.compose.viewmodel.koinViewModel

/** Issues by their identifier or their words; projects, views and teams by their names. */
@Composable
fun SearchScreen(onOpen: (Favorite) -> Unit, onCompose: () -> Unit, model: SearchViewModel = koinViewModel()) {
    val state by model.state.collectAsStateWithLifecycle()
    val focus = LocalFocusManager.current
    val field = remember { FocusRequester() }
    // The keyboard comes with the screen, once: not again on the way back from what was opened.
    var greeted by rememberSaveable { mutableStateOf(false) }
    LaunchedEffect(Unit) {
        if (!greeted) {
            greeted = true
            field.requestFocus()
        }
    }
    val typing = WindowInsets.ime.getBottom(LocalDensity.current) > 0
    // While typing, the field sits on the keyboard and the bar makes way.
    if (typing) CoversScreen()
    SearchContent(
        state,
        typing,
        SearchActions(
            type = model::type,
            look = model::look,
            open = {
                focus.clearFocus()
                onOpen(it)
            },
            close = {
                model.type("")
                focus.clearFocus()
            },
            done = { focus.clearFocus() },
            compose = onCompose
        ),
        Modifier.focusRequester(field)
    )
}

internal data class SearchActions(
    val type: (String) -> Unit = {},
    val look: (SearchType) -> Unit = {},
    val open: (Favorite) -> Unit = {},
    /** Empty the field and put the keyboard away. */
    val close: () -> Unit = {},
    val done: () -> Unit = {},
    val compose: () -> Unit = {}
)

@Composable
internal fun SearchContent(
    state: SearchState,
    typing: Boolean,
    actions: SearchActions,
    fieldModifier: Modifier = Modifier
) {
    Screen {
        Column(Modifier.fillMaxSize()) {
            ScreenHeader(stringResource(R.string.phone_search_title)) {
                ScreenActions(
                    primary = ScreenAction(
                        stringResource(R.string.phone_search_newIssue),
                        actions.compose,
                        TrackletIcons.Compose
                    )
                )
            }
            CapsuleChoice(SearchType.entries.map { it to it.label() }, selected = state.type, onSelect = actions.look)
            Box(Modifier.weight(1f)) { Results(state, actions.open) }
            val room = if (typing) {
                Modifier.windowInsetsPadding(WindowInsets.ime.union(WindowInsets.navigationBars))
            } else {
                Modifier.padding(bottom = bottomClearance())
            }
            Row(
                room.fillMaxWidth().padding(horizontal = Space.lg, vertical = Space.sm),
                horizontalArrangement = Arrangement.spacedBy(Space.sm),
                verticalAlignment = Alignment.CenterVertically
            ) {
                Field(state, actions, fieldModifier, Modifier.weight(1f))
                if (typing ||
                    state.words.isNotEmpty()
                ) {
                    CircleButton(TrackletIcons.Close, stringResource(R.string.phone_search_close), actions.close)
                }
            }
        }
    }
}

@Composable
private fun Results(state: SearchState, onOpen: (Favorite) -> Unit) {
    LazyColumn(Modifier.fillMaxSize(), contentPadding = PaddingValues(bottom = Space.sm)) {
        state.failure?.let { failure ->
            item(key = "failure") {
                Text(
                    stringResource(R.string.phone_search_offline, failure.message()),
                    style = Tracklet.type.caption,
                    color = Tracklet.colors.textTertiary,
                    modifier = Modifier.padding(horizontal = Space.screen, vertical = Space.sm)
                )
            }
        }
        if (state.hits.isEmpty()) {
            item(key = "empty") {
                Notice(
                    when {
                        state.words.isBlank() -> stringResource(R.string.phone_search_hint)
                        state.searching -> stringResource(R.string.phone_search_searching)
                        else -> stringResource(R.string.phone_search_none)
                    },
                    modifier = Modifier.fillParentMaxSize(),
                    loading = state.searching && state.words.isNotBlank()
                )
            }
        } else if (state.words.isBlank()) {
            item(key = "recent") {
                Text(
                    stringResource(R.string.phone_search_recent),
                    style = Tracklet.type.secondary,
                    color = Tracklet.colors.textTertiary,
                    modifier = Modifier
                        .padding(horizontal = Space.screen, vertical = Space.sm)
                        .semantics { heading() }
                )
            }
        }
        items(state.hits, key = { "${it.target.kind}-${it.target.id}" }) { hit ->
            Box(Modifier.animateItem()) { Line(hit) { onOpen(hit.target) } }
        }
    }
}

private fun FavoriteKind.glyph(): ImageVector = when (this) {
    FavoriteKind.Project -> TrackletIcons.Projects
    FavoriteKind.View -> TrackletIcons.Views
    FavoriteKind.Team -> TrackletIcons.Teams
    FavoriteKind.Issue -> TrackletIcons.MyIssues
}

@Composable
private fun Line(hit: Hit, onClick: () -> Unit) {
    Row(
        Modifier
            .fillMaxWidth()
            .clickable(role = Role.Button, onClick = onClick)
            .heightIn(min = Space.touch)
            .padding(horizontal = Space.screen, vertical = Space.sm),
        horizontalArrangement = Arrangement.spacedBy(Space.md),
        verticalAlignment = Alignment.CenterVertically
    ) {
        val status = hit.status
        if (status != null) {
            StatusGlyph(status.kind, status.name)
        } else if (hit.target.kind == FavoriteKind.Project) {
            ProjectMark(Companions.icon(hit.target.id), hit.color, size = 18.dp, name = hit.target.name)
        } else {
            Icon(
                hit.target.kind.glyph(),
                contentDescription = hit.target.kind.label(),
                tint = if (hit.color.isEmpty()) Tracklet.colors.textSecondary else colorOf(hit.color),
                modifier = Modifier.size(18.dp)
            )
        }
        Text(
            hit.target.name,
            style = Tracklet.type.body,
            color = Tracklet.colors.text,
            maxLines = listTitleLines(),
            overflow = TextOverflow.Ellipsis
        )
    }
}

@Composable
private fun Field(state: SearchState, actions: SearchActions, input: Modifier, modifier: Modifier) {
    Row(
        modifier
            .background(Tracklet.colors.controlActive, RoundedCornerShape(28.dp))
            .heightIn(min = 56.dp)
            .padding(horizontal = Space.lg),
        horizontalArrangement = Arrangement.spacedBy(Space.sm),
        verticalAlignment = Alignment.CenterVertically
    ) {
        Icon(
            TrackletIcons.Search,
            contentDescription = null,
            tint = Tracklet.colors.textTertiary,
            modifier = Modifier.size(20.dp)
        )
        PlainField(
            state.words,
            actions.type,
            stringResource(R.string.phone_search_field),
            style = Tracklet.type.body,
            keyboard = KeyboardOptions(autoCorrectEnabled = false, imeAction = ImeAction.Search),
            actions = KeyboardActions { actions.done() },
            singleLine = true,
            modifier = input.weight(1f)
        )
        if (state.searching) {
            Loading(stringResource(R.string.phone_search_searchingLabel), size = 24.dp)
        }
    }
}
