package app.tavren.tracklet.data

import app.tavren.tracklet.model.TeamArchive
import app.tavren.tracklet.network.TrackletApi
import kotlin.uuid.ExperimentalUuidApi
import kotlin.uuid.Uuid

/** What a team put away, asked of the server when it is shown. */
interface ArchiveRepository {
    suspend fun archive(team: String): TeamArchive

    /** Bring an archived issue back. */
    suspend fun unarchive(issueId: String)

    /** Bring a deleted issue back. */
    suspend fun restore(issueId: String)
}

@OptIn(ExperimentalUuidApi::class)
class DefaultArchiveRepository(private val api: TrackletApi, private val places: Places, private val fetches: Fetches) :
    ArchiveRepository {
    override suspend fun archive(team: String): TeamArchive {
        val place = places.require()
        return fetches.owned { api.teamArchive(place.workspace, team) }
    }

    override suspend fun unarchive(issueId: String) {
        val place = places.require()
        fetches.owned { api.setArchived(place.workspace, issueId, false, Uuid.random().toString()) }
    }

    override suspend fun restore(issueId: String) {
        val place = places.require()
        fetches.owned { api.setTrashed(place.workspace, issueId, false, Uuid.random().toString()) }
    }
}
