/** Dashboards on a wide window: the list of them, and a page of charts for each. */
package app.tavren.tracklet.feature.issues.dashboards

import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.ColumnScope
import androidx.compose.foundation.layout.IntrinsicSize
import androidx.compose.foundation.layout.PaddingValues
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxHeight
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.lazy.items
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.foundation.text.BasicTextField
import androidx.compose.foundation.verticalScroll
import androidx.compose.material3.Icon
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.graphics.SolidColor
import androidx.compose.ui.platform.LocalDensity
import androidx.compose.ui.semantics.heading
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import androidx.lifecycle.compose.collectAsStateWithLifecycle
import app.tavren.tracklet.designsystem.DesktopField
import app.tavren.tracklet.designsystem.ListLine
import app.tavren.tracklet.designsystem.LocalLook
import app.tavren.tracklet.designsystem.Look
import app.tavren.tracklet.designsystem.ModalCard
import app.tavren.tracklet.designsystem.Notice
import app.tavren.tracklet.designsystem.OnBack
import app.tavren.tracklet.designsystem.PageHeader
import app.tavren.tracklet.designsystem.PrimaryButton
import app.tavren.tracklet.designsystem.Refreshable
import app.tavren.tracklet.designsystem.Screen
import app.tavren.tracklet.designsystem.ScreenAction
import app.tavren.tracklet.designsystem.ScreenActions
import app.tavren.tracklet.designsystem.ScreenHeader
import app.tavren.tracklet.designsystem.Space
import app.tavren.tracklet.designsystem.Tracklet
import app.tavren.tracklet.designsystem.WordButton
import app.tavren.tracklet.designsystem.bottomClearance
import app.tavren.tracklet.designsystem.generated.TrackletIcons
import app.tavren.tracklet.designsystem.laptopRefresh
import app.tavren.tracklet.feature.issues.Narrow
import app.tavren.tracklet.feature.issues.list.Breakdown
import app.tavren.tracklet.feature.issues.list.ColumnChart
import app.tavren.tracklet.feature.issues.list.Trend
import app.tavren.tracklet.model.DashTile
import app.tavren.tracklet.model.Dashboard
import app.tavren.tracklet.model.Directory
import app.tavren.tracklet.model.TileEdit
import app.tavren.tracklet.model.TileKind
import app.tavren.tracklet.model.TileScope
import app.tavren.tracklet.presentation.SharedWords
import app.tavren.tracklet.presentation.label
import app.tavren.tracklet.presentation.message
import app.tavren.tracklet.presentation.title
import org.koin.compose.viewmodel.koinViewModel

/** What the dashboards' screens ask of their model. */
internal data class DashboardsActions(
    val show: (String?) -> Unit = {},
    val refresh: () -> Unit = {},
    val naming: (Naming?) -> Unit = {},
    val create: (String) -> Unit = {},
    val rename: (String) -> Unit = {},
    val delete: () -> Unit = {},
    val edit: (TileEdit) -> Unit = {}
)

/** The dashboards of the workspace. */
@Composable
fun DashboardsScreen(model: DashboardsViewModel = koinViewModel()) {
    val state by model.state.collectAsStateWithLifecycle()
    val actions = remember(model) {
        DashboardsActions(
            model::show,
            model::refresh,
            model::naming,
            model::create,
            model::rename,
            model::delete,
            model::edit
        )
    }
    DashboardsContent(state, actions)
}

@Composable
internal fun DashboardsContent(state: DashboardsState, actions: DashboardsActions) {
    val dashboard = state.opened
    Screen {
        if (dashboard != null) OnBack { actions.show(null) }
        Column(Modifier.fillMaxSize()) {
            if (dashboard == null) DashboardList(state, actions) else DashboardPage(state, dashboard, actions)
        }
    }
    state.naming?.let { asking ->
        val renaming = asking == Naming.Rename
        ModalCard(
            if (renaming) SharedWords.dashboardsRename else SharedWords.dashboardsNew,
            { actions.naming(null) },
            width = 440.dp
        ) {
            NameForm(
                initial = if (renaming) dashboard?.name.orEmpty() else "",
                action = if (renaming) SharedWords.dashboardsRenameAction else SharedWords.dashboardsMake,
                onDone = if (renaming) actions.rename else actions.create
            )
        }
    }
}

@Composable
private fun DashboardList(state: DashboardsState, actions: DashboardsActions) {
    ScreenHeader(SharedWords.navDashboards, TrackletIcons.Board) {
        ScreenActions(
            primary = ScreenAction(SharedWords.dashboardsNew, {
                actions.naming(Naming.New)
            }, TrackletIcons.Plus),
            menu = laptopRefresh(actions.refresh)
        )
    }
    val failure = state.failure
    when {
        state.dashboards.isEmpty() && state.loading -> Notice(SharedWords.dashboardsLoading, loading = true)

        state.dashboards.isEmpty() && failure != null -> Notice(failure.message()) {
            WordButton(SharedWords.listRetry, actions.refresh)
        }

        state.dashboards.isEmpty() -> Notice(SharedWords.dashboardsNone) {
            WordButton(SharedWords.dashboardsNew, { actions.naming(Naming.New) })
        }

        else -> Refreshable(false, actions.refresh, Modifier.fillMaxSize()) {
            LazyColumn(Modifier.fillMaxSize(), contentPadding = PaddingValues(bottom = bottomClearance())) {
                items(state.dashboards, key = { it.id }) { dashboard ->
                    val charts = SharedWords.dashboardsCharts(dashboard.tiles.size)
                    if (LocalLook.current == Look.Desktop) {
                        ListLine({ actions.show(dashboard.id) }) {
                            Icon(TrackletIcons.Board, null, Modifier.size(16.dp), tint = Tracklet.colors.textSecondary)
                            Text(
                                dashboard.name,
                                Modifier.weight(1f),
                                style = Tracklet.type.body,
                                color = Tracklet.colors.text,
                                maxLines = 1
                            )
                            val by = state.directory?.person(dashboard.creatorId)?.name
                            Text(
                                listOfNotNull(charts, by).joinToString(" · "),
                                style = Tracklet.type.caption,
                                color = Tracklet.colors.textSecondary
                            )
                        }
                    } else if (LocalDensity.current.fontScale > 1.3f) {
                        Column(
                            Modifier
                                .fillMaxWidth()
                                .clickable { actions.show(dashboard.id) }
                                .padding(horizontal = Space.screen, vertical = Space.md)
                                .semantics(mergeDescendants = true) {}
                        ) {
                            Text(dashboard.name, style = Tracklet.type.body, color = Tracklet.colors.text)
                            Text(charts, style = Tracklet.type.caption, color = Tracklet.colors.textSecondary)
                        }
                    } else {
                        Row(
                            Modifier
                                .fillMaxWidth()
                                .clickable { actions.show(dashboard.id) }
                                .padding(horizontal = Space.screen, vertical = Space.md)
                                .semantics(mergeDescendants = true) {},
                            horizontalArrangement = Arrangement.spacedBy(Space.md),
                            verticalAlignment = Alignment.CenterVertically
                        ) {
                            Text(
                                dashboard.name,
                                Modifier.weight(1f),
                                style = Tracklet.type.body,
                                color = Tracklet.colors.text,
                                maxLines = 1
                            )
                            Text(
                                charts,
                                style = Tracklet.type.caption,
                                color = Tracklet.colors.textSecondary
                            )
                        }
                    }
                }
            }
        }
    }
}

@Composable
private fun ColumnScope.DashboardPage(state: DashboardsState, dashboard: Dashboard, actions: DashboardsActions) {
    val delete = ScreenAction(SharedWords.dashboardsDelete, actions.delete, TrackletIcons.Trash)
        .takeIf { state.directory?.mayDelete(dashboard.creatorId) != false }
    val menu = listOfNotNull(
        ScreenAction(SharedWords.dashboardsRenameAction, { actions.naming(Naming.Rename) }, TrackletIcons.Compose),
        ScreenAction(SharedWords.pageRefresh, actions.refresh, TrackletIcons.Cycle),
        delete
    )
    val desktop = LocalLook.current == Look.Desktop
    val crumbs = if (desktop) "${SharedWords.navDashboards} › ${dashboard.name}" else dashboard.name
    PageHeader(crumbs, { actions.show(null) }, TrackletIcons.Board) {
        val add = ScreenAction(SharedWords.dashboardsAddChart, { actions.edit(TileEdit.Add) }, TrackletIcons.Plus)
        ScreenActions(primary = if (desktop) add else menu.first(), menu = menu)
    }
    if (dashboard.tiles.isEmpty()) {
        Notice(SharedWords.dashboardsNoCharts)
        return
    }
    val large = LocalDensity.current.fontScale > 1.3f
    Narrow(Modifier.fillMaxSize()) { narrow ->
        val across = if (narrow || large) 1 else 2
        Column(
            Modifier
                .fillMaxSize()
                .verticalScroll(rememberScrollState())
                .padding(start = Space.screen, end = Space.screen, bottom = bottomClearance()),
            verticalArrangement = Arrangement.spacedBy(Space.md)
        ) {
            if (desktop) {
                Text(
                    dashboard.name,
                    Modifier.padding(top = Space.lg).semantics { heading() },
                    style = Tracklet.type.title,
                    color = Tracklet.colors.text
                )
            }
            // Two charts to a row, as the desktop lays them out; one on a phone, or at large text.
            // A laptop does not hold a place for a chart it cannot draw: it says how many there are below.
            val undrawn = dashboard.tiles.indices.filter {
                desktop && state.figures.getOrNull(it) == TileFigures.Unreadable
            }
            (dashboard.tiles.indices - undrawn.toSet()).chunked(across).forEach { row ->
                Row(
                    Modifier.fillMaxWidth().height(IntrinsicSize.Max),
                    horizontalArrangement = Arrangement.spacedBy(Space.md)
                ) {
                    row.forEach { index ->
                        TileCard(
                            dashboard.tiles[index],
                            state.figures.getOrElse(index) { TileFigures.Loading },
                            Modifier.weight(1f).fillMaxHeight(),
                            state,
                            actions.edit
                        )
                    }
                    if (row.size < across) Column(Modifier.weight(1f)) {}
                }
            }
            if (undrawn.isNotEmpty()) {
                Text(
                    SharedWords.dashboardsCannotDrawYet(undrawn.size),
                    style = Tracklet.type.caption,
                    color = Tracklet.colors.textTertiary
                )
            }
        }
    }
}

/** What a tile is of, in words. */
internal fun DashTile.title(): String {
    val of = measure.title()
    return when (kind) {
        TileKind.Trend -> SharedWords.dashboardsOverTime(of)
        TileKind.Number -> of
        TileKind.Columns -> slice?.let { SharedWords.dashboardsTitleBy(of, it.label().lowercase()) } ?: of
    }
}

internal fun DashTile.scopeWords(directory: Directory?): String = when (val of = scope) {
    TileScope.All -> SharedWords.dashboardsAllIssues
    is TileScope.Team -> directory?.team(of.id)?.name ?: SharedWords.dashboardsATeam
    is TileScope.Project -> directory?.project(of.id)?.name ?: SharedWords.dashboardsAProject
    is TileScope.View -> SharedWords.dashboardsAView
}

@Composable
private fun TileCard(
    tile: DashTile,
    figures: TileFigures,
    modifier: Modifier,
    state: DashboardsState,
    onEdit: (TileEdit) -> Unit
) {
    val directory = state.directory
    Column(
        modifier
            .clip(RoundedCornerShape(Space.md))
            .border(1.dp, Tracklet.colors.borderStrong, RoundedCornerShape(Space.md))
            .background(Tracklet.colors.card)
            .padding(Space.md),
        verticalArrangement = Arrangement.spacedBy(Space.sm)
    ) {
        if (LocalLook.current == Look.Desktop) {
            Row(Modifier.fillMaxWidth(), verticalAlignment = Alignment.CenterVertically) {
                Text(tile.title(), Modifier.weight(1f), style = Tracklet.type.secondary, color = Tracklet.colors.text)
                ChartMenu(tile.at, onEdit)
            }
            ChartSettings(tile, state, onEdit)
        } else {
            Text(tile.title(), style = Tracklet.type.secondary, color = Tracklet.colors.text)
            Text(tile.scopeWords(directory), style = Tracklet.type.caption, color = Tracklet.colors.textTertiary)
        }
        when (figures) {
            TileFigures.Loading -> Text(
                SharedWords.pageLoading,
                style = Tracklet.type.caption,
                color = Tracklet.colors.textTertiary
            )

            TileFigures.Unreadable -> Text(
                SharedWords.dashboardsCannotDrawChart,
                style = Tracklet.type.caption,
                color = Tracklet.colors.textTertiary
            )

            is TileFigures.Failed -> Text(
                figures.failure.message(),
                style = Tracklet.type.caption,
                color = Tracklet.colors.textSecondary
            )

            is TileFigures.Ready -> when (tile.kind) {
                TileKind.Columns -> if (LocalLook.current == Look.Desktop) {
                    ColumnChart(tile.measure, figures.insights)
                } else {
                    Breakdown(tile.measure, figures.insights)
                }

                TileKind.Trend -> Trend(figures.insights)

                TileKind.Number -> Text(
                    figures.insights.issues.toString(),
                    // A laptop's number tile is read from across the room.
                    style = if (LocalLook.current == Look.Desktop) {
                        Tracklet.type.title.copy(fontSize = 48.sp, lineHeight = 56.sp)
                    } else {
                        Tracklet.type.title
                    },
                    color = Tracklet.colors.text
                )
            }
        }
    }
}

@Composable
private fun NameForm(initial: String, action: String, onDone: (String) -> Unit) {
    var name by remember { mutableStateOf(initial) }
    Column(Modifier.padding(Space.lg), verticalArrangement = Arrangement.spacedBy(Space.md)) {
        if (LocalLook.current == Look.Desktop) {
            DesktopField(name, { name = it }, SharedWords.browseName)
        } else {
            Box(
                Modifier
                    .fillMaxWidth()
                    .clip(RoundedCornerShape(Space.md))
                    .background(Tracklet.colors.input)
                    .padding(Space.md)
            ) {
                BasicTextField(
                    name,
                    { name = it },
                    Modifier.fillMaxWidth(),
                    singleLine = true,
                    textStyle = Tracklet.type.body.copy(color = Tracklet.colors.text),
                    cursorBrush = SolidColor(Tracklet.colors.accent),
                    decorationBox = { field ->
                        if (name.isEmpty()) {
                            Text(
                                SharedWords.browseName,
                                style = Tracklet.type.body,
                                color = Tracklet.colors.textTertiary
                            )
                        }
                        field()
                    }
                )
            }
        }
        PrimaryButton(action, { onDone(name) }, enabled = name.isNotBlank())
    }
}
