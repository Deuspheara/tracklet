package app.tavren.tracklet.data

import app.tavren.tracklet.database.Kept
import app.tavren.tracklet.model.AvatarLook
import app.tavren.tracklet.model.Directory
import app.tavren.tracklet.model.ReadableNames
import app.tavren.tracklet.network.TrackletApi
import kotlin.uuid.ExperimentalUuidApi
import kotlin.uuid.Uuid
import kotlinx.coroutines.flow.Flow
import kotlinx.coroutines.flow.map

/** The names of the workspace: teams, statuses, people, labels and plans. */
interface DirectoryRepository {
    val directory: Flow<Directory?>

    suspend fun refresh(force: Boolean = false)

    /** Choose my avatar; null goes back to the default one. Written at once; the names are read again. */
    suspend fun setAvatar(look: AvatarLook?) = Unit

    /** My colour, as `#rrggbb`. */
    suspend fun setColor(color: String) = Unit

    /** Choose a project's icon; null goes back to the default one. */
    suspend fun setProjectIcon(projectId: String, icon: String?) = Unit

    suspend fun setProjectColor(projectId: String, color: String) = Unit
}

@OptIn(ExperimentalUuidApi::class)
class DefaultDirectoryRepository(
    private val api: TrackletApi,
    private val places: Places,
    private val fetches: Fetches,
    private val names: ReadableNames = ReadableNames()
) : DirectoryRepository {
    override val directory = places.watch<Directory?>(null) { place ->
        place.store.directory().map { kept -> kept?.let(names::directory) }
    }

    override suspend fun refresh(force: Boolean) = fetches.refresh(Kept.DIRECTORY, Fresh.DIRECTORY, force) { place ->
        place.store.saveDirectory(api.directory(place.workspace), fetches.time())
    }

    override suspend fun setAvatar(look: AvatarLook?) {
        val place = places.require()
        fetches.owned { api.setAvatar(place.workspace, place.account, look, key()) }
        refresh(force = true)
    }

    override suspend fun setColor(color: String) {
        val place = places.require()
        fetches.owned { api.setPersonColor(place.workspace, place.account, color, key()) }
        refresh(force = true)
    }

    override suspend fun setProjectIcon(projectId: String, icon: String?) {
        val place = places.require()
        fetches.owned { api.setProjectIcon(place.workspace, projectId, icon, key()) }
        refresh(force = true)
    }

    override suspend fun setProjectColor(projectId: String, color: String) {
        val place = places.require()
        fetches.owned { api.setProjectColor(place.workspace, projectId, color, key()) }
        refresh(force = true)
    }

    private fun key() = Uuid.random().toString()
}
