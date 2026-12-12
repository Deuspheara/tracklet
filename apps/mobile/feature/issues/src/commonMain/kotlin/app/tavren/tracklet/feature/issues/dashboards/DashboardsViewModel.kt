package app.tavren.tracklet.feature.issues.dashboards

import androidx.lifecycle.ViewModel
import androidx.lifecycle.viewModelScope
import app.tavren.tracklet.data.Announcement
import app.tavren.tracklet.data.Announcements
import app.tavren.tracklet.data.BrowseRepository
import app.tavren.tracklet.data.DashboardsRepository
import app.tavren.tracklet.data.DirectoryRepository
import app.tavren.tracklet.data.InsightsRepository
import app.tavren.tracklet.model.DashTile
import app.tavren.tracklet.model.Dashboard
import app.tavren.tracklet.model.Directory
import app.tavren.tracklet.model.Failure
import app.tavren.tracklet.model.Insights
import app.tavren.tracklet.model.IssueQuery
import app.tavren.tracklet.model.SavedFilter
import app.tavren.tracklet.model.SavedView
import app.tavren.tracklet.model.TileEdit
import app.tavren.tracklet.model.TileKind
import app.tavren.tracklet.model.TileScope
import app.tavren.tracklet.model.TrackletException
import app.tavren.tracklet.presentation.SharedWords
import app.tavren.tracklet.presentation.now
import app.tavren.tracklet.presentation.said
import kotlinx.coroutines.Job
import kotlinx.coroutines.async
import kotlinx.coroutines.awaitAll
import kotlinx.coroutines.flow.MutableStateFlow
import kotlinx.coroutines.flow.StateFlow
import kotlinx.coroutines.flow.first
import kotlinx.coroutines.flow.update
import kotlinx.coroutines.launch
import kotlinx.coroutines.sync.Mutex
import kotlinx.coroutines.sync.withLock

/** What one tile of the open dashboard has got. */
sealed interface TileFigures {
    data object Loading : TileFigures

    /** The tile splits by something the apps cannot ask for yet, or counts a view that is gone. */
    data object Unreadable : TileFigures

    data class Failed(val failure: Failure) : TileFigures

    data class Ready(val insights: Insights) : TileFigures
}

/** Whose name is being asked for. */
enum class Naming { New, Rename }

data class DashboardsState(
    val dashboards: List<Dashboard> = emptyList(),
    /** Nothing has arrived yet. */
    val loading: Boolean = true,
    val failure: Failure? = null,
    val open: String? = null,
    /** The open dashboard's tiles, in order. */
    val figures: List<TileFigures> = emptyList(),
    /** A name is being asked for. */
    val naming: Naming? = null,
    /** Who made each one and what its charts are of, once the workspace's names are known. */
    val directory: Directory? = null,
    /** The saved views a chart can count. */
    val views: List<SavedView> = emptyList()
) {
    val opened: Dashboard? get() = dashboards.firstOrNull { it.id == open }
}

/** The dashboards of the workspace: their list, a page of charts for each, and their names. */
class DashboardsViewModel(
    private val dashboards: DashboardsRepository,
    private val insights: InsightsRepository,
    private val browse: BrowseRepository,
    private val announcements: Announcements,
    directory: DirectoryRepository
) : ViewModel() {
    private val shown = MutableStateFlow(DashboardsState())
    val state: StateFlow<DashboardsState> = shown
    private var drawing: Job? = null

    /** One change to the charts at a time: each starts from what the one before left. */
    private val editing = Mutex()

    init {
        viewModelScope.launch {
            directory.directory.collect { known -> shown.update { it.copy(directory = known) } }
        }
        refresh()
    }

    /** Ask for the dashboards, and the charts of the open one, again. */
    fun refresh() {
        shown.update { it.copy(failure = null) }
        viewModelScope.launch {
            try {
                val all = dashboards.dashboards()
                shown.update { now ->
                    now.copy(
                        dashboards = all,
                        loading = false,
                        open = now.open.takeIf { id ->
                            all.any { it.id == id }
                        }
                    )
                }
                shown.value.opened?.let(::draw)
            } catch (failed: TrackletException) {
                shown.update { it.copy(loading = false, failure = failed.failure) }
            }
        }
    }

    fun show(id: String?) {
        drawing?.cancel()
        shown.update { it.copy(open = id, naming = null, figures = emptyList()) }
        shown.value.opened?.let(::draw)
    }

    fun naming(asking: Naming?) = shown.update { it.copy(naming = asking) }

    /** Make a dashboard with the usual charts and open it. */
    fun create(name: String) {
        val words = name.trim().ifEmpty { return }
        shown.update { it.copy(naming = null) }
        change(SharedWords.dashboardsNotMade) {
            val id = dashboards.create(words, now())
            refreshThen(id)
        }
    }

    /** Rename the open dashboard. */
    fun rename(name: String) {
        val id = shown.value.open ?: return
        val words = name.trim().ifEmpty { return }
        shown.update { it.copy(naming = null) }
        change(SharedWords.dashboardsNotRenamed) {
            dashboards.rename(id, words)
            refreshThen(id)
        }
    }

    /** Change the charts of the open dashboard. */
    fun edit(edit: TileEdit) {
        val id = shown.value.open ?: return
        change(SharedWords.dashboardsChartNotChanged) {
            editing.withLock {
                dashboards.editTiles(id, edit)
                val all = dashboards.dashboards()
                shown.update { it.copy(dashboards = all) }
                if (shown.value.open == id) shown.value.opened?.let(::draw)
            }
        }
    }

    fun delete() {
        val id = shown.value.open ?: return
        show(null)
        change(SharedWords.dashboardsNotDeleted) {
            dashboards.delete(id)
            refreshThen(null)
        }
    }

    private suspend fun refreshThen(open: String?) {
        val all = dashboards.dashboards()
        shown.update { it.copy(dashboards = all, open = open) }
        shown.value.opened?.let(::draw)
    }

    private fun change(failed: String, request: suspend () -> Unit) {
        viewModelScope.launch {
            try {
                request()
            } catch (refused: TrackletException) {
                announcements.say(Announcement(refused.failure.said(failed)))
            }
        }
    }

    /** Ask for each chart of `dashboard`, all at once. */
    private fun draw(dashboard: Dashboard) {
        drawing?.cancel()
        shown.update { it.copy(figures = dashboard.tiles.map { TileFigures.Loading }) }
        drawing = viewModelScope.launch {
            val views = savedViews()
            shown.update { it.copy(views = views) }
            dashboard.tiles.mapIndexed { index, tile ->
                async {
                    val figures = figuresOf(tile, views.associate { it.id to SavedFilter(it.id, it.filter) })
                    shown.update { now ->
                        if (now.open != dashboard.id || index >= now.figures.size) {
                            now
                        } else {
                            now.copy(figures = now.figures.toMutableList().also { it[index] = figures })
                        }
                    }
                }
            }.awaitAll()
        }
    }

    /** The saved views, asked for when none have come yet: a tile can count one of them. */
    private suspend fun savedViews(): List<SavedView> {
        browse.views.first()?.let { return it }
        try {
            browse.refreshViews()
        } catch (_: TrackletException) {
            return emptyList()
        }
        return browse.views.first().orEmpty()
    }

    private suspend fun figuresOf(tile: DashTile, views: Map<String, SavedFilter>): TileFigures {
        val by = tile.slice ?: return TileFigures.Unreadable
        val query = when (val scope = tile.scope) {
            TileScope.All -> IssueQuery()
            is TileScope.Team -> IssueQuery(team = scope.id)
            is TileScope.Project -> IssueQuery(project = scope.id)
            is TileScope.View -> IssueQuery(saved = views[scope.id] ?: return TileFigures.Unreadable)
        }
        return try {
            // Over time counts what was made and finished; a number is the whole.
            val segment = tile.segment.takeIf { tile.kind == TileKind.Columns }
            TileFigures.Ready(insights.insights(query, tile.measure, by, segment))
        } catch (failed: TrackletException) {
            TileFigures.Failed(failed.failure)
        }
    }
}
