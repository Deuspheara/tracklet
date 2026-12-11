package app.tavren.tracklet.feature.browse

import androidx.compose.foundation.background
import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.PaddingValues
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.lazy.LazyListScope
import androidx.compose.foundation.lazy.items
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.material3.Icon
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableIntStateOf
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.saveable.rememberSaveable
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.graphics.vector.ImageVector
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.semantics.heading
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.Dp
import androidx.compose.ui.unit.dp
import androidx.lifecycle.Lifecycle
import androidx.lifecycle.compose.LifecycleEventEffect
import androidx.lifecycle.compose.collectAsStateWithLifecycle
import app.tavren.tracklet.designsystem.Avatar
import app.tavren.tracklet.designsystem.CapsuleChoice
import app.tavren.tracklet.designsystem.DesktopBar
import app.tavren.tracklet.designsystem.DesktopButton
import app.tavren.tracklet.designsystem.ListBand
import app.tavren.tracklet.designsystem.ListHead
import app.tavren.tracklet.designsystem.ListLine
import app.tavren.tracklet.designsystem.LocalLook
import app.tavren.tracklet.designsystem.Look
import app.tavren.tracklet.designsystem.Meter
import app.tavren.tracklet.designsystem.Notice
import app.tavren.tracklet.designsystem.ProjectMark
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
import app.tavren.tracklet.model.Companions
import app.tavren.tracklet.model.Favorite
import app.tavren.tracklet.model.FavoriteKind
import app.tavren.tracklet.model.Health
import app.tavren.tracklet.model.ProjectStatus
import app.tavren.tracklet.presentation.SharedWords
import app.tavren.tracklet.presentation.formatDay
import app.tavren.tracklet.presentation.label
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
    var making by rememberSaveable { mutableStateOf(false) }
    val makes = section == BrowseSection.Projects || section == BrowseSection.Views
    BrowseContent(
        state,
        onOpen,
        onCompose,
        model::refresh,
        bar,
        model::arrange,
        model::filtering,
        onNew = { making = true }.takeIf { makes }
    )
    if (making && section == BrowseSection.Projects) {
        NewProjectDialog(state.directory, model::create, { making = false })
    }
    if (making && section == BrowseSection.Views) {
        NewViewDialog(state.directory, model::create) { making = false }
    }
}

@Composable
internal fun BrowseContent(
    state: BrowseState,
    onOpen: (Favorite) -> Unit,
    onCompose: () -> Unit,
    onRefresh: () -> Unit,
    bar: @Composable () -> Unit = {},
    onArrange: (ProjectArrangement) -> Unit = {},
    onFiltering: () -> Unit = {},
    /** Makes a project or a view, where the list is of those; a laptop offers it. */
    onNew: (() -> Unit)? = null
) {
    val table = LocalLook.current == Look.Desktop
    var chosen by rememberSaveable { mutableIntStateOf(0) }
    val tabs = if (table) state.section.tabs() else emptyList()
    val arranges = table && state.section == BrowseSection.Projects
    val listed = if (arranges) state.arranged else state.groups
    val groups = if (tabs.isEmpty()) listed else listed.only(tabs[chosen].second)
    var menu by remember { mutableStateOf<ProjectMenu?>(null) }
    val filter = {
        onFiltering()
        menu = ProjectMenu.Filter
    }
    // The menus cover the whole page, so they stand over it.
    Box(Modifier.fillMaxSize()) {
        Screen {
            ScreenHeader(state.section.title, state.section.glyph()) {
                val refresh = ScreenAction(SharedWords.listRefresh, onRefresh, TrackletIcons.Cycle)
                // A laptop's sidebar already makes issues.
                if (table && onNew != null) {
                    val what = if (state.section ==
                        BrowseSection.Projects
                    ) {
                        SharedWords.browseNewProject
                    } else {
                        SharedWords.browseNewView
                    }
                    ScreenActions(
                        primary = ScreenAction(what, onNew, TrackletIcons.Plus, short = SharedWords.browseNew),
                        menu = listOf(refresh)
                    )
                } else if (table) {
                    ScreenActions(primary = refresh)
                } else {
                    ScreenActions(
                        primary = ScreenAction(SharedWords.navNewIssue, onCompose, TrackletIcons.Compose),
                        menu = listOf(refresh)
                    )
                }
            }
            if (tabs.isEmpty()) {
                bar()
            } else {
                DesktopBar {
                    CapsuleChoice(tabs.mapIndexed { index, tab -> index to tab.first }, chosen) { chosen = it }
                    bar()
                    if (arranges) {
                        Spacer(Modifier.weight(1f))
                        DesktopButton(filter, label = SharedWords.listFilter, glyph = TrackletIcons.Filter)
                        DesktopButton({
                            menu = ProjectMenu.Display
                        }, label = SharedWords.browseDisplay, glyph = TrackletIcons.List)
                    }
                }
            }
            if (arranges) ProjectFilterBar(state.arrangement, state.labels, filter, onArrange)
            Refreshable(state.refreshing, onRefresh, Modifier.fillMaxSize()) {
                LazyColumn(Modifier.fillMaxSize(), contentPadding = PaddingValues(bottom = bottomClearance())) {
                    if (state.groups.isEmpty()) empty(state, onRefresh)
                    if (state.groups.isNotEmpty() && groups.isEmpty()) {
                        item(key = "none") {
                            val filtered = arranges && state.arrangement.isFiltered
                            Notice(
                                if (filtered) SharedWords.browseNoMatch else SharedWords.browseNothing,
                                modifier = Modifier.fillParentMaxSize()
                            )
                        }
                    }
                    if (table && state.section == BrowseSection.Projects && groups.isNotEmpty()) {
                        item(key = "heads") {
                            ListHead(
                                SharedWords.browseName,
                                SharedWords.browseHealth to 96.dp,
                                SharedWords.browseLeadShort to 28.dp,
                                SharedWords.browseTarget to 96.dp,
                                SharedWords.browseProgress to 128.dp
                            )
                        }
                    }
                    groups.forEachIndexed { index, group -> group(index, group, table, onOpen) }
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
        val close = { menu = null }
        when (menu.takeIf { arranges }) {
            ProjectMenu.Filter -> ProjectFilterMenu(state.arrangement, state.labels, onArrange, close)
            ProjectMenu.Display -> ProjectDisplayMenu(state.arrangement, onArrange, close)
            null -> Unit
        }
    }
}

private enum class ProjectMenu { Filter, Display }

private fun BrowseSection.glyph(): ImageVector = when (this) {
    BrowseSection.Projects -> TrackletIcons.Projects
    BrowseSection.Views -> TrackletIcons.Views
    BrowseSection.Teams -> TrackletIcons.Teams
    BrowseSection.Favorites -> TrackletIcons.Star
}

/** The ways a laptop narrows a list, by name; the first keeps everything. */
private fun BrowseSection.tabs(): List<Pair<String, (BrowseRow) -> Boolean>> = when (this) {
    BrowseSection.Projects -> listOf(
        SharedWords.browseAll to { _ -> true },
        SharedWords.browseActive to { row -> row.project?.status?.let { it !in Over } == true },
        SharedWords.browseDone to { row -> row.project?.status == ProjectStatus.Completed }
    )

    BrowseSection.Views -> listOf(
        SharedWords.browseAll to { _ -> true },
        SharedWords.browsePersonal to { row -> row.personal },
        SharedWords.browseShared to { row -> !row.personal }
    )

    else -> emptyList()
}

private val Over = setOf(ProjectStatus.Completed, ProjectStatus.Canceled)

private fun List<BrowseGroup>.only(keep: (BrowseRow) -> Boolean): List<BrowseGroup> =
    map { it.copy(rows = it.rows.filter(keep)) }.filter { it.rows.isNotEmpty() }

private fun LazyListScope.empty(state: BrowseState, onRetry: () -> Unit) {
    item(key = "empty") {
        val failure = state.failure
        // Said at the top, where the first one will be.
        val atTop = state.section == BrowseSection.Favorites && !state.loading && failure == null
        Notice(
            when {
                state.loading -> SharedWords.pageLoading
                failure != null -> failure.message()
                state.section == BrowseSection.Favorites -> SharedWords.browseFavoritesHere
                else -> state.section.emptyWords
            },
            modifier = if (atTop) Modifier.fillParentMaxWidth() else Modifier.fillParentMaxSize(),
            loading = state.loading
        ) {
            if (failure != null) WordButton(SharedWords.listRetry, onRetry)
        }
    }
}

private fun LazyListScope.group(index: Int, group: BrowseGroup, table: Boolean, onOpen: (Favorite) -> Unit) {
    if (group.name.isNotEmpty()) {
        item(key = "group-$index") {
            if (table) {
                ListBand(group.name, group.rows.size)
            } else {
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
    }
    items(group.rows, key = { "$index-${it.target.kind}-${it.target.id}" }) { row ->
        Box(Modifier.animateItem()) { Line(row) { onOpen(row.target) } }
    }
}

private fun FavoriteKind.glyph(): ImageVector = when (this) {
    FavoriteKind.Project -> TrackletIcons.Projects
    FavoriteKind.View -> TrackletIcons.Views
    FavoriteKind.Team -> TrackletIcons.Teams
    FavoriteKind.Issue -> TrackletIcons.MyIssues
}

/** A project's own icon, and for the rest the glyph of their kind, which a list that holds several names. */
@Composable
private fun KindMark(row: BrowseRow, size: Dp) {
    if (row.target.kind == FavoriteKind.Project) {
        ProjectMark(
            row.icon.ifEmpty {
                Companions.icon(row.target.id)
            },
            row.color,
            size = size,
            name = SharedWords.foundProject
        )
        return
    }
    Icon(
        row.target.kind.glyph(),
        contentDescription = row.target.kind.name,
        tint = if (row.color.isEmpty()) Tracklet.colors.textSecondary else colorOf(row.color),
        modifier = Modifier.size(size)
    )
}

@Composable
private fun Line(row: BrowseRow, onClick: () -> Unit) {
    if (LocalLook.current == Look.Desktop) {
        Columns(row, onClick)
        return
    }
    Row(
        Modifier
            .fillMaxWidth()
            .clickable(role = Role.Button, onClick = onClick)
            .heightIn(min = 52.dp)
            .padding(horizontal = Space.screen, vertical = Space.sm),
        horizontalArrangement = Arrangement.spacedBy(Space.md),
        verticalAlignment = Alignment.CenterVertically
    ) {
        KindMark(row, 20.dp)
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

/** A laptop's row: a project with its columns, anything else with its word at the end. */
@Composable
private fun Columns(row: BrowseRow, onClick: () -> Unit) {
    ListLine(onClick) {
        KindMark(row, 16.dp)
        Text(
            row.target.name,
            Modifier.weight(1f),
            style = Tracklet.type.body,
            color = Tracklet.colors.text,
            maxLines = 1,
            overflow = TextOverflow.Ellipsis
        )
        val project = row.project
        if (project == null) {
            Text(row.detail, style = Tracklet.type.secondary, color = Tracklet.colors.textTertiary, maxLines = 1)
            row.lead?.let { Avatar(it, size = 20.dp) }
            return@ListLine
        }
        HealthFact(project.health)
        Box(Modifier.width(28.dp)) { row.lead?.let { Avatar(it, size = 20.dp) } }
        Fact(project.targetOn?.let { formatDay(it) }.orEmpty(), 96.dp)
        val share = if (project.issues == 0) 0f else project.done.toFloat() / project.issues
        Meter(share, Modifier.width(80.dp).height(6.dp))
        Fact("${(share * 100).toInt()}%", 36.dp)
    }
}

/** A dot in the health's colour before its words. */
@Composable
private fun HealthFact(health: Health?) {
    Row(
        Modifier.width(96.dp),
        horizontalArrangement = Arrangement.spacedBy(Space.sm),
        verticalAlignment = Alignment.CenterVertically
    ) {
        if (health != null) {
            val colour = when (health) {
                Health.OnTrack -> Tracklet.colors.ok
                Health.AtRisk -> Tracklet.colors.warn
                Health.OffTrack -> Tracklet.colors.danger
            }
            Box(Modifier.size(8.dp).background(colour, CircleShape))
        }
        Text(
            health?.label() ?: SharedWords.browseNoUpdate,
            style = Tracklet.type.caption,
            color = Tracklet.colors.textSecondary,
            maxLines = 1
        )
    }
}

@Composable
private fun Fact(words: String, width: Dp) {
    Text(
        words,
        Modifier.width(width),
        style = Tracklet.type.caption,
        color = Tracklet.colors.textSecondary,
        maxLines = 1
    )
}
