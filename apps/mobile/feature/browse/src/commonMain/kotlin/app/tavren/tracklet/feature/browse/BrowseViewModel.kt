package app.tavren.tracklet.feature.browse

import androidx.lifecycle.ViewModel
import androidx.lifecycle.viewModelScope
import app.tavren.tracklet.data.Announcement
import app.tavren.tracklet.data.Announcements
import app.tavren.tracklet.data.BrowseRepository
import app.tavren.tracklet.data.DirectoryRepository
import app.tavren.tracklet.model.Companions
import app.tavren.tracklet.model.Directory
import app.tavren.tracklet.model.Failure
import app.tavren.tracklet.model.Favorite
import app.tavren.tracklet.model.FavoriteKind
import app.tavren.tracklet.model.Label
import app.tavren.tracklet.model.NewProject
import app.tavren.tracklet.model.Person
import app.tavren.tracklet.model.ProjectDependency
import app.tavren.tracklet.model.ProjectInfo
import app.tavren.tracklet.model.SavedView
import app.tavren.tracklet.model.TrackletException
import app.tavren.tracklet.model.ViewDraft
import app.tavren.tracklet.presentation.SharedWords
import app.tavren.tracklet.presentation.said
import kotlinx.coroutines.flow.MutableStateFlow
import kotlinx.coroutines.flow.SharingStarted
import kotlinx.coroutines.flow.combine
import kotlinx.coroutines.flow.flowOf
import kotlinx.coroutines.flow.stateIn
import kotlinx.coroutines.flow.update
import kotlinx.coroutines.launch

/** The lists the switcher leads to. */
enum class BrowseSection {
    Favorites,
    Projects,
    Views,
    Teams;

    val title: String
        get() = when (this) {
            Favorites -> SharedWords.navFavorites
            Projects -> SharedWords.navProjects
            Views -> SharedWords.navViews
            Teams -> SharedWords.navTeams
        }

    /** What a list with nothing in it says. */
    val emptyWords: String
        get() = when (this) {
            Favorites -> SharedWords.browseNoFavorites
            Projects -> SharedWords.browseNoProjects
            Views -> SharedWords.browseNoViews
            Teams -> SharedWords.browseNoTeams
        }
}

/** Something that can be opened. */
data class BrowseRow(
    /** What opening it, or keeping it at hand, is about. */
    val target: Favorite,
    /** A word on it, at the end of its row. */
    val detail: String = "",
    /** `#rrggbb`, or empty. */
    val color: String = "",
    /** For a project, what a table's columns say of it, and who leads it. */
    val project: ProjectInfo? = null,
    val lead: Person? = null,
    /** A view only its owner sees. */
    val personal: Boolean = false,
    /** A project's icon, a Phosphor name; empty for anything else. */
    val icon: String = ""
)

/** Rows under one heading; a list without headings is one group without a name. */
data class BrowseGroup(val name: String, val rows: List<BrowseRow>)

data class BrowseState(
    val section: BrowseSection,
    val groups: List<BrowseGroup> = emptyList(),
    /** Nothing is kept and nothing has arrived yet. */
    val loading: Boolean = true,
    val refreshing: Boolean = false,
    val failure: Failure? = null,
    /** The names a new project or view is chosen from. */
    val directory: Directory? = null,
    /** For projects, how a laptop's table is narrowed and laid out. */
    val arrangement: ProjectArrangement = ProjectArrangement(),
    /** The groups so arranged. Narrower screens have no way to change it and show `groups`. */
    val arranged: List<BrowseGroup> = groups,
    /** The labels projects can be narrowed by. */
    val labels: List<Label> = emptyList()
)

private data class Asking(val refreshing: Boolean = false, val failure: Failure? = null)

/** What is known when a list is made; null until it was received. */
private data class Known(
    val directory: Directory?,
    val projects: List<ProjectInfo>?,
    val views: List<SavedView>?,
    val favorites: List<Favorite>,
    val dependencies: List<ProjectDependency> = emptyList()
)

private fun Known.projectGroups(arrangement: ProjectArrangement): List<BrowseGroup> {
    val picked = arrangement.pick(projects.orEmpty(), dependencies)
    return arrangement.headed(picked, labels()).map { (name, under) ->
        BrowseGroup(name, under.map { row(it) })
    }
}

private fun Known.row(project: ProjectInfo) = BrowseRow(
    Favorite(FavoriteKind.Project, project.id, project.name),
    detail = if (project.issues > 0) "${project.done}/${project.issues}" else "",
    color = project.color,
    icon = directory?.project(project.id)?.icon ?: Companions.icon(project.id),
    project = project,
    lead = directory?.person(project.leadId)
)

/** The workspace's own labels: a project carries none of a team's. */
private fun Known.labels() = directory?.labels.orEmpty().filter { it.teamId == null }.sortedBy { it.name.lowercase() }

private fun Known.viewRows(): List<BrowseRow> = views.orEmpty().map { view ->
    val whose = when {
        !view.shared -> SharedWords.browseOnlyMine
        view.teamId != null -> directory?.team(view.teamId)?.key.orEmpty()
        else -> SharedWords.navWorkspace
    }
    BrowseRow(
        Favorite(FavoriteKind.View, view.id, view.name),
        detail = whose,
        lead = directory?.person(view.ownerId),
        personal = !view.shared
    )
}

private fun Known.teamRows(): List<BrowseRow> = directory?.teams.orEmpty()
    .sortedBy { it.name.lowercase() }
    .map { BrowseRow(Favorite(FavoriteKind.Team, it.id, it.name), detail = it.key, color = it.color.orEmpty()) }

/** What is kept at hand under the names things have now, falling back on what they had. */
private fun Known.favoriteRows(): List<BrowseRow> = favorites.map { favorite ->
    val project = directory?.projects?.firstOrNull { it.id == favorite.id }
    val team = directory?.team(favorite.id)
    val name = when (favorite.kind) {
        FavoriteKind.Project -> project?.name
        FavoriteKind.Team -> team?.name
        FavoriteKind.View -> views?.firstOrNull { it.id == favorite.id }?.name
        FavoriteKind.Issue -> null
    }
    val color = project?.color ?: team?.color
    BrowseRow(
        favorite.copy(name = name ?: favorite.name),
        color = color.orEmpty(),
        icon = if (favorite.kind == FavoriteKind.Project) project?.icon ?: Companions.icon(favorite.id) else ""
    )
}

private fun present(section: BrowseSection, known: Known, asked: Asking, arrangement: ProjectArrangement): BrowseState {
    val groups = when (section) {
        BrowseSection.Projects -> known.projectGroups(ProjectArrangement())
        BrowseSection.Views -> listOf(BrowseGroup("", known.viewRows()))
        BrowseSection.Teams -> listOf(BrowseGroup("", known.teamRows()))
        BrowseSection.Favorites -> listOf(BrowseGroup("", known.favoriteRows()))
    }.filter { it.rows.isNotEmpty() }
    val received = when (section) {
        BrowseSection.Projects -> known.projects != null

        BrowseSection.Views -> known.views != null

        BrowseSection.Teams -> known.directory != null

        // Shown as soon as any is known: none yet reads the same as none at all.
        BrowseSection.Favorites -> true
    }
    return BrowseState(
        section = section,
        groups = groups,
        loading = !received && asked.failure == null,
        refreshing = asked.refreshing,
        failure = asked.failure,
        directory = known.directory,
        arrangement = arrangement,
        arranged = if (section == BrowseSection.Projects) known.projectGroups(arrangement) else groups,
        labels = known.labels()
    )
}

class BrowseViewModel(
    private val section: BrowseSection,
    private val browse: BrowseRepository,
    private val directory: DirectoryRepository,
    private val announcements: Announcements
) : ViewModel() {
    private val asking = MutableStateFlow(Asking())

    private val arrangement = MutableStateFlow(ProjectArrangement())

    private val known = combine(
        directory.directory,
        browse.projects,
        browse.views,
        browse.favorites,
        // Only projects are tied to one another; the other lists never watch it.
        if (section == BrowseSection.Projects) browse.dependencies else flowOf(null)
    ) { names, projects, views, favorites, dependencies ->
        Known(names, projects, views, favorites, dependencies.orEmpty())
    }

    val state = combine(known, asking, arrangement) { known, asked, arranged ->
        present(section, known, asked, arranged)
    }
        .stateIn(viewModelScope, SharingStarted.WhileSubscribed(5_000), BrowseState(section))

    /** The list is in front: ask again if what is kept has aged. */
    fun shown() = ask(force = false)

    fun arrange(next: ProjectArrangement) {
        arrangement.value = next
    }

    /** The filters are about to be chosen from: have what they need. */
    fun filtering() {
        viewModelScope.launch {
            try {
                browse.refreshDependencies()
            } catch (_: TrackletException) {
                // What is kept narrows the list; refreshing it says why it is not newer.
            }
        }
    }

    fun refresh() {
        asking.update { it.copy(refreshing = true) }
        ask(force = true)
    }

    fun create(project: NewProject) = make(SharedWords.browseProjectCreated, SharedWords.browseProjectNotCreated) {
        browse.createProject(project)
    }

    /** A view without filters: they are set on its own page. */
    fun create(view: ViewDraft) =
        make(SharedWords.browseViewCreated, SharedWords.browseViewNotCreated) { browse.saveView(view) }

    private fun make(done: String, failed: String, request: suspend () -> Unit) {
        viewModelScope.launch {
            val said = try {
                request()
                done
            } catch (refused: TrackletException) {
                refused.failure.said(failed)
            }
            announcements.say(Announcement(said))
        }
    }

    private fun ask(force: Boolean) {
        viewModelScope.launch {
            val failure = try {
                when (section) {
                    BrowseSection.Projects -> {
                        browse.refreshProjects(force)
                        if (arrangement.value.dependencies.isNotEmpty()) browse.refreshDependencies(force)
                    }

                    BrowseSection.Views -> browse.refreshViews(force)

                    BrowseSection.Teams -> directory.refresh(force)

                    // What is kept at hand, and the names of it.
                    BrowseSection.Favorites -> {
                        browse.refreshFavorites(force)
                        directory.refresh(force)
                        browse.refreshViews(force)
                    }
                }
                null
            } catch (failed: TrackletException) {
                failed.failure
            }
            asking.update { it.copy(refreshing = false, failure = failure) }
        }
    }
}
