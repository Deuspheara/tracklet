package app.tavren.tracklet.data

import app.tavren.tracklet.database.Kept
import app.tavren.tracklet.model.Directory
import app.tavren.tracklet.network.TrackletApi
import kotlinx.coroutines.flow.Flow

/** The names of the workspace: teams, statuses, people, labels and plans. */
interface DirectoryRepository {
    val directory: Flow<Directory?>

    suspend fun refresh(force: Boolean = false)
}

class DefaultDirectoryRepository(
    private val api: TrackletApi,
    private val places: Places,
    private val fetches: Fetches
) : DirectoryRepository {
    override val directory = places.watch<Directory?>(null) { it.store.directory() }

    override suspend fun refresh(force: Boolean) = fetches.refresh(Kept.DIRECTORY, Fresh.DIRECTORY, force) { place ->
        place.store.saveDirectory(api.directory(place.workspace), fetches.time())
    }
}
