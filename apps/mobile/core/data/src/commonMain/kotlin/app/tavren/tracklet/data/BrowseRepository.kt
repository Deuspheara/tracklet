package app.tavren.tracklet.data

import app.tavren.tracklet.database.Kept
import app.tavren.tracklet.model.Change
import app.tavren.tracklet.model.Favorite
import app.tavren.tracklet.model.NewProject
import app.tavren.tracklet.model.PendingChange
import app.tavren.tracklet.model.ProjectDependency
import app.tavren.tracklet.model.ProjectInfo
import app.tavren.tracklet.model.ProjectUpdate
import app.tavren.tracklet.model.SavedView
import app.tavren.tracklet.model.ShortcutChange
import app.tavren.tracklet.model.Shortcuts
import app.tavren.tracklet.model.TrackletException
import app.tavren.tracklet.model.ViewDraft
import app.tavren.tracklet.model.after
import app.tavren.tracklet.network.TrackletApi
import kotlin.uuid.ExperimentalUuidApi
import kotlin.uuid.Uuid
import kotlinx.coroutines.flow.Flow
import kotlinx.coroutines.flow.channelFlow
import kotlinx.coroutines.flow.combine
import kotlinx.coroutines.flow.distinctUntilChanged
import kotlinx.coroutines.flow.first
import kotlinx.coroutines.flow.flowOf
import kotlinx.coroutines.flow.map
import kotlinx.coroutines.flow.onCompletion
import kotlinx.coroutines.flow.onStart
import kotlinx.coroutines.launch
import kotlinx.serialization.KSerializer
import kotlinx.serialization.SerializationException
import kotlinx.serialization.builtins.ListSerializer
import kotlinx.serialization.json.Json

/**
 * Projects, saved views and what is written about projects, kept like the rest, what the person
 * keeps at hand, which every device of theirs shows, and what they opened lately, which is of
 * this phone alone. A flow that can be null is until something was received.
 */
interface BrowseRepository {
    val projects: Flow<List<ProjectInfo>?>

    val views: Flow<List<SavedView>?>

    /** Which projects wait on which; asked for only where the list can be narrowed by it. */
    val dependencies: Flow<List<ProjectDependency>?> get() = flowOf(null)

    suspend fun refreshDependencies(force: Boolean = false) = Unit

    /** What was written about a project, the newest first. */
    fun updates(projectId: String): Flow<List<ProjectUpdate>?>

    suspend fun refreshProjects(force: Boolean = false)

    suspend fun refreshViews(force: Boolean = false)

    /** Keep a view, new or changed, and read the views again. */
    suspend fun saveView(view: ViewDraft)

    /** Make a project and read the projects again; gives its id. */
    suspend fun createProject(project: NewProject): String

    /** Let a view go, and read the views again. */
    suspend fun deleteView(viewId: String)

    suspend fun refreshUpdates(projectId: String, force: Boolean = false)

    /** In the order they were added, with what waits to be sent. */
    val favorites: Flow<List<Favorite>>

    suspend fun refreshFavorites(force: Boolean = false)

    /** Keep at hand what is not, and let go of what is. */
    suspend fun toggleFavorite(favorite: Favorite)

    /** What was opened lately, the latest first. */
    val recent: Flow<List<Favorite>>

    suspend fun viewed(target: Favorite)

    /** The project given a place of its own in the bar. */
    val pinned: Flow<String?>

    /** Put a project in the bar, or with null take it out. */
    suspend fun pin(projectId: String?)
}

private const val RECENT = "recent"

/** How many things seen lately are remembered. */
private const val REMEMBERED = 20

class DefaultBrowseRepository(
    private val api: TrackletApi,
    private val places: Places,
    private val fetches: Fetches,
    private val watched: Watched,
    private val outbox: Outbox
) : BrowseRepository {
    override val projects = kept(Kept.PROJECTS, ListSerializer(ProjectInfo.serializer())) { refreshProjects() }

    override val views = kept(Kept.VIEWS, ListSerializer(SavedView.serializer())) { refreshViews() }

    override val dependencies =
        kept(Kept.DEPENDENCIES, ListSerializer(ProjectDependency.serializer())) { refreshDependencies() }

    override suspend fun refreshDependencies(force: Boolean) =
        ask(Kept.DEPENDENCIES, ListSerializer(ProjectDependency.serializer()), force) { api.projectDependencies(it) }

    override fun updates(projectId: String) =
        kept(Kept.updates(projectId), ListSerializer(ProjectUpdate.serializer())) { refreshUpdates(projectId) }

    override suspend fun refreshProjects(force: Boolean) =
        ask(Kept.PROJECTS, ListSerializer(ProjectInfo.serializer()), force) { api.projects(it) }

    override suspend fun refreshViews(force: Boolean) =
        ask(Kept.VIEWS, ListSerializer(SavedView.serializer()), force) { api.views(it) }

    @OptIn(ExperimentalUuidApi::class)
    override suspend fun saveView(view: ViewDraft) {
        val place = places.require()
        api.saveView(place.workspace, place.account, view, Uuid.random().toString())
        refreshViews(force = true)
    }

    @OptIn(ExperimentalUuidApi::class)
    override suspend fun createProject(project: NewProject): String {
        val place = places.require()
        val id = Uuid.random().toString()
        api.createProject(place.workspace, id, project, Uuid.random().toString())
        refreshProjects(force = true)
        return id
    }

    @OptIn(ExperimentalUuidApi::class)
    override suspend fun deleteView(viewId: String) {
        val place = places.require()
        api.deleteView(place.workspace, viewId, Uuid.random().toString())
        refreshViews(force = true)
    }

    override suspend fun refreshUpdates(projectId: String, force: Boolean) =
        ask(Kept.updates(projectId), ListSerializer(ProjectUpdate.serializer()), force) {
            api.projectUpdates(it, projectId)
        }

    /** What is kept under `name`; while someone looks at it, a change makes it asked for again. */
    private fun <T> kept(name: String, shape: KSerializer<T>, again: suspend () -> Unit): Flow<T?> =
        places.watch<T?>(null) { place -> place.store.answer(name).map { read(it, shape) } }
            .onStart { watched.addAnswer(name, again) }
            .onCompletion { watched.removeAnswer(name) }

    private suspend fun <T> ask(name: String, shape: KSerializer<T>, force: Boolean, request: suspend (String) -> T) =
        fetches.refresh(name, Fresh.BROWSE, force) { place ->
            place.store.saveAnswer(name, Json.encodeToString(shape, request(place.workspace)), fetches.time())
        }

    /** Asked for as soon as someone looks: the bar and the menu of every page show it. */
    private val shortcuts: Flow<Shortcuts> = places.watch(Shortcuts()) { place ->
        channelFlow {
            launch {
                try {
                    refreshFavorites()
                } catch (_: TrackletException) {
                    // What is kept is shown; the favorites' screen says why it is not newer.
                }
            }
            combine(place.store.answer(Kept.SHORTCUTS), place.store.pending(), ::overlaidShortcuts)
                .collect { send(it) }
        }
    }.onStart { watched.addAnswer(Kept.SHORTCUTS) { refreshFavorites() } }
        .onCompletion { watched.removeAnswer(Kept.SHORTCUTS) }

    override val favorites: Flow<List<Favorite>> = shortcuts.map { it.favorites }.distinctUntilChanged()

    override suspend fun refreshFavorites(force: Boolean) =
        fetches.refresh(Kept.SHORTCUTS, Fresh.BROWSE, force) { place ->
            val now = api.shortcuts(place.workspace, place.account)
            place.store.saveAnswer(Kept.SHORTCUTS, Json.encodeToString(Shortcuts.serializer(), now), fetches.time())
        }

    override suspend fun toggleFavorite(favorite: Favorite) {
        val store = places.require().store
        val now = overlaidShortcuts(store.answer(Kept.SHORTCUTS).first(), store.pending().first())
        val had = now.favorites.any { it.kind == favorite.kind && it.id == favorite.id }
        outbox.add(Change.SetFavorite(favorite, kept = !had))
    }

    override val recent: Flow<List<Favorite>> = places.watch(emptyList()) { place ->
        place.store.preference(RECENT).map { read(it, ListSerializer(Favorite.serializer())).orEmpty() }
    }

    override suspend fun viewed(target: Favorite) {
        // Nothing is remembered of someone who has left.
        val store = places.now.value?.store ?: return
        val shape = ListSerializer(Favorite.serializer())
        val before = read(store.preference(RECENT).first(), shape).orEmpty()
        val next = listOf(target) + before.filterNot { it.kind == target.kind && it.id == target.id }
        store.savePreference(RECENT, Json.encodeToString(shape, next.take(REMEMBERED)))
    }

    override val pinned: Flow<String?> = shortcuts.map { it.bar }.distinctUntilChanged()

    override suspend fun pin(projectId: String?) = outbox.add(Change.SetBarProject(projectId))
}

/** What is kept of the shortcuts, if this version can read it. */
internal fun readShortcuts(kept: String?): Shortcuts? = read(kept, Shortcuts.serializer())

/** What was received, with the changes that wait to be sent. */
private fun overlaidShortcuts(kept: String?, pending: List<PendingChange>): Shortcuts =
    pending.map { it.change }.filterIsInstance<ShortcutChange>()
        .fold(readShortcuts(kept) ?: Shortcuts()) { now, change -> now.after(change) }

/** What another version wrote in another shape reads as nothing. */
private fun <T> read(kept: String?, shape: KSerializer<T>): T? = kept?.let {
    try {
        Json.decodeFromString(shape, it)
    } catch (_: SerializationException) {
        null
    }
}
