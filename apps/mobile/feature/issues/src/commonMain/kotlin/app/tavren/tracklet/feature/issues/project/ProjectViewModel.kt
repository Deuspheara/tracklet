package app.tavren.tracklet.feature.issues.project

import androidx.lifecycle.ViewModel
import androidx.lifecycle.viewModelScope
import app.tavren.tracklet.data.Announcement
import app.tavren.tracklet.data.Announcements
import app.tavren.tracklet.feature.issues.list.ListSources
import app.tavren.tracklet.model.Companions
import app.tavren.tracklet.model.Directory
import app.tavren.tracklet.model.Failure
import app.tavren.tracklet.model.Favorite
import app.tavren.tracklet.model.FavoriteKind
import app.tavren.tracklet.model.ProjectInfo
import app.tavren.tracklet.model.ProjectUpdate
import app.tavren.tracklet.model.TrackletException
import kotlinx.coroutines.flow.MutableStateFlow
import kotlinx.coroutines.flow.SharingStarted
import kotlinx.coroutines.flow.combine
import kotlinx.coroutines.flow.first
import kotlinx.coroutines.flow.mapNotNull
import kotlinx.coroutines.flow.stateIn
import kotlinx.coroutines.flow.update
import kotlinx.coroutines.launch

enum class ProjectTab { Overview, Updates, Issues }

data class ProjectState(
    val name: String = "",
    /** `#rrggbb`, or empty. */
    val color: String = "",
    /** Null until the projects were received. */
    val project: ProjectInfo? = null,
    val updates: List<ProjectUpdate>? = null,
    val directory: Directory? = null,
    val tab: ProjectTab = ProjectTab.Overview,
    val favorite: Boolean = false,
    /** It has a place of its own in the bar. */
    val pinned: Boolean = false,
    /** The projects were received, and this one is not among them. */
    val missing: Boolean = false,
    val refreshing: Boolean = false,
    val failure: Failure? = null,
    /** The icon and colour choice is open. */
    val choosing: Boolean = false,
    val id: String = "",
    /** A Phosphor name from [Companions.icons]. */
    val icon: String = ""
)

/** What the person is doing with the page. */
private data class Doing(
    val tab: ProjectTab = ProjectTab.Overview,
    val refreshing: Boolean = false,
    val failure: Failure? = null,
    val choosing: Boolean = false
)

/** What the person keeps of the project. */
private data class Kept(val favorite: Boolean, val pinned: Boolean)

class ProjectViewModel(
    private val id: String,
    private val from: ListSources,
    private val announcements: Announcements
) : ViewModel() {
    private val doing = MutableStateFlow(Doing())

    private val kept = combine(from.browse.favorites, from.browse.pinned) { favorites, pinned ->
        Kept(favorites.any { it.kind == FavoriteKind.Project && it.id == id }, pinned == id)
    }

    val state = combine(
        from.browse.projects,
        from.browse.updates(id),
        from.directory.directory,
        kept,
        doing
    ) { projects, updates, directory, kept, doing ->
        val project = projects?.firstOrNull { it.id == id }
        // The directory knows what a project is called before the projects arrive.
        val known = directory?.projects?.firstOrNull { it.id == id }
        ProjectState(
            id = id,
            name = project?.name ?: known?.name.orEmpty(),
            color = project?.color ?: known?.color.orEmpty(),
            icon = known?.icon ?: Companions.icon(id),
            project = project,
            updates = updates,
            directory = directory,
            tab = doing.tab,
            favorite = kept.favorite,
            pinned = kept.pinned,
            missing = projects != null && project == null,
            refreshing = doing.refreshing,
            failure = doing.failure,
            choosing = doing.choosing
        )
    }.stateIn(viewModelScope, SharingStarted.WhileSubscribed(5_000), ProjectState())

    init {
        // A project opened is offered again by search.
        viewModelScope.launch {
            val name = from.directory.directory
                .mapNotNull { known -> known?.projects?.firstOrNull { it.id == id }?.name }
                .first()
            from.browse.viewed(Favorite(FavoriteKind.Project, id, name))
        }
    }

    fun show(tab: ProjectTab) = doing.update { it.copy(tab = tab) }

    /** The page is in front: ask again if what is kept has aged. */
    fun shown() = ask(force = false)

    fun refresh() {
        doing.update { it.copy(refreshing = true) }
        ask(force = true)
    }

    fun choosing(open: Boolean) = doing.update { it.copy(choosing = open) }

    /** The project's icon; null goes back to the default one. */
    fun icon(icon: String?) = change { from.directory.setProjectIcon(id, icon) }

    /** The project's colour, as `#rrggbb`. */
    fun color(color: String) = change { from.directory.setProjectColor(id, color) }

    private fun change(write: suspend () -> Unit) {
        viewModelScope.launch {
            val failure = try {
                write()
                null
            } catch (failed: TrackletException) {
                failed.failure
            }
            doing.update { it.copy(failure = failure) }
        }
    }

    fun toggleFavorite() {
        viewModelScope.launch {
            from.browse.toggleFavorite(Favorite(FavoriteKind.Project, id, state.value.name))
        }
    }

    fun togglePin() {
        val pinned = state.value.pinned
        viewModelScope.launch {
            from.browse.pin(id.takeIf { !pinned })
            announce(if (pinned) "Removed from the tab bar" else "Pinned to the tab bar")
        }
    }

    /** Where the web shows this project. */
    fun webAddress(): String? = from.session.workspaceSlug?.let { "${from.session.server}/app/$it/project/$id" }

    fun announce(words: String) = announcements.say(Announcement(words))

    private fun ask(force: Boolean) {
        viewModelScope.launch {
            val failure = try {
                from.browse.refreshProjects(force)
                from.browse.refreshUpdates(id, force)
                null
            } catch (failed: TrackletException) {
                failed.failure
            }
            doing.update { it.copy(refreshing = false, failure = failure) }
        }
    }
}
