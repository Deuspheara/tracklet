package app.tavren.tracklet.feature.browse

import app.tavren.tracklet.data.BrowseRepository
import app.tavren.tracklet.data.DirectoryRepository
import app.tavren.tracklet.model.Directory
import app.tavren.tracklet.model.Failure
import app.tavren.tracklet.model.Favorite
import app.tavren.tracklet.model.NewProject
import app.tavren.tracklet.model.Project
import app.tavren.tracklet.model.ProjectInfo
import app.tavren.tracklet.model.ProjectStatus
import app.tavren.tracklet.model.ProjectUpdate
import app.tavren.tracklet.model.SavedView
import app.tavren.tracklet.model.Team
import app.tavren.tracklet.model.TrackletException
import app.tavren.tracklet.model.ViewDraft
import kotlinx.coroutines.flow.MutableStateFlow

internal val names = Directory(
    "w",
    "Demo",
    "me",
    listOf(
        Team("t2", "ENG", "Engineering", emptyList(), emptyList(), color = "#4cb782"),
        Team("t1", "DES", "Design", emptyList(), emptyList(), color = "#5f64d5")
    ),
    emptyList(),
    projects = listOf(Project("p1", "Atlas", "#4cb782"))
)

internal val projects = listOf(
    ProjectInfo("p1", "Atlas", "", ProjectStatus.Planned, "#4cb782", issues = 12, done = 3),
    ProjectInfo("p2", "Beacon", "", ProjectStatus.InProgress, "#c97c3d", issues = 4, done = 4),
    ProjectInfo("p3", "Compass", "", ProjectStatus.Completed, "#5f64d5")
)

internal val views = listOf(
    SavedView("v1", "Mine this week", "me", filter = "{}"),
    SavedView("v2", "Triage", "me", teamId = "t2", shared = true, filter = "{}")
)

internal class FakeDirectory : DirectoryRepository {
    override val directory = MutableStateFlow<Directory?>(names)
    var refreshes = 0

    override suspend fun refresh(force: Boolean) {
        refreshes += 1
    }
}

internal class FakeBrowse : BrowseRepository {
    val created = mutableListOf<NewProject>()

    override suspend fun createProject(project: NewProject): String {
        ask("create project")
        created += project
        return "new"
    }

    override val projects = MutableStateFlow<List<ProjectInfo>?>(null)
    override val views = MutableStateFlow<List<SavedView>?>(null)
    override val favorites = MutableStateFlow(emptyList<Favorite>())
    override val pinned = MutableStateFlow<String?>(null)
    override val recent = MutableStateFlow(emptyList<Favorite>())
    override suspend fun viewed(target: Favorite) = error("not used")
    val refreshed = mutableListOf<String>()
    var failure: Failure? = null

    private fun ask(what: String) {
        refreshed += what
        failure?.let { throw TrackletException(it) }
    }

    override fun updates(projectId: String) = MutableStateFlow<List<ProjectUpdate>?>(null)
    override suspend fun refreshProjects(force: Boolean) = ask("projects $force")
    override suspend fun refreshViews(force: Boolean) = ask("views $force")

    override suspend fun saveView(view: ViewDraft) = ask("save view")

    override suspend fun deleteView(viewId: String) = ask("delete view")
    override suspend fun refreshFavorites(force: Boolean) = ask("favorites $force")
    override suspend fun refreshUpdates(projectId: String, force: Boolean) = ask("updates")
    override suspend fun toggleFavorite(favorite: Favorite) = error("not used")
    override suspend fun pin(projectId: String?) = error("not used")
}
