package app.tavren.tracklet.feature.issues.timeline

import androidx.lifecycle.ViewModel
import androidx.lifecycle.viewModelScope
import app.tavren.tracklet.data.Announcement
import app.tavren.tracklet.data.Announcements
import app.tavren.tracklet.data.BrowseRepository
import app.tavren.tracklet.data.DirectoryRepository
import app.tavren.tracklet.data.TimelineRepository
import app.tavren.tracklet.model.Directory
import app.tavren.tracklet.model.Failure
import app.tavren.tracklet.model.Milestone
import app.tavren.tracklet.model.ProjectInfo
import app.tavren.tracklet.model.TrackletException
import app.tavren.tracklet.presentation.SharedWords
import app.tavren.tracklet.presentation.TimelineRows
import app.tavren.tracklet.presentation.TimelineZoom
import app.tavren.tracklet.presentation.WallClock
import app.tavren.tracklet.presentation.said
import app.tavren.tracklet.presentation.timelineRows
import kotlinx.coroutines.flow.MutableStateFlow
import kotlinx.coroutines.flow.SharingStarted
import kotlinx.coroutines.flow.combine
import kotlinx.coroutines.flow.stateIn
import kotlinx.coroutines.flow.update
import kotlinx.coroutines.launch

data class TimelineState(
    val rows: TimelineRows = TimelineRows(emptyList(), emptyList()),
    val zoom: TimelineZoom = TimelineZoom.Month,
    /** The day it is, counted since 1970-01-01. */
    val today: Long = 0,
    /** The project whose properties are shown. */
    val selected: String? = null,
    val directory: Directory? = null,
    val milestones: List<Milestone> = emptyList(),
    /** Nothing has arrived yet. */
    val loading: Boolean = true,
    val failure: Failure? = null
) {
    val project: ProjectInfo? get() = (rows.dated + rows.undated).firstOrNull { it.id == selected }
}

private data class Asking(
    val zoom: TimelineZoom = TimelineZoom.Month,
    val selected: String? = null,
    val failure: Failure? = null,
    val milestones: List<Milestone> = emptyList()
)

/** The projects on a calendar: bars to move and resize, and the properties of the one chosen. */
class TimelineViewModel(
    private val browse: BrowseRepository,
    directory: DirectoryRepository,
    private val timeline: TimelineRepository,
    private val announcements: Announcements,
    private val clock: WallClock = WallClock()
) : ViewModel() {
    private val asking = MutableStateFlow(Asking())

    val state = combine(browse.projects, directory.directory, asking) { projects, names, asked ->
        TimelineState(
            rows = timelineRows(projects.orEmpty()),
            zoom = asked.zoom,
            today = clock.today(),
            selected = asked.selected,
            directory = names,
            milestones = asked.milestones,
            loading = projects == null && asked.failure == null,
            failure = asked.failure.takeIf { projects == null }
        )
    }.stateIn(viewModelScope, SharingStarted.WhileSubscribed(STOP_DELAY), TimelineState(today = clock.today()))

    init {
        refresh()
    }

    fun refresh() {
        asking.update { it.copy(failure = null) }
        viewModelScope.launch {
            try {
                browse.refreshProjects(force = true)
            } catch (failed: TrackletException) {
                asking.update { it.copy(failure = failed.failure) }
            }
        }
        viewModelScope.launch {
            try {
                val found = timeline.milestones()
                asking.update { it.copy(milestones = found) }
            } catch (_: TrackletException) {
                // The bars are of use without the markers.
            }
        }
    }

    fun zoom(to: TimelineZoom) = asking.update { it.copy(zoom = to) }

    fun select(id: String?) = asking.update { it.copy(selected = id) }

    /** Move a project's bar to `start`..`target`. */
    fun setDates(id: String, start: Long, target: Long) {
        viewModelScope.launch {
            try {
                timeline.setDates(id, start, target)
            } catch (refused: TrackletException) {
                announcements.say(Announcement(refused.failure.said(SharedWords.timelineNotChanged)))
            }
        }
    }

    private companion object {
        const val STOP_DELAY = 5_000L
    }
}
