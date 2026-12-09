package app.tavren.tracklet.data

import app.tavren.tracklet.model.Health
import app.tavren.tracklet.model.Initiative
import app.tavren.tracklet.model.InitiativeStatus
import app.tavren.tracklet.model.NewInitiative
import app.tavren.tracklet.network.TrackletApi
import kotlin.uuid.ExperimentalUuidApi
import kotlin.uuid.Uuid

/** Initiatives, asked of the server when they are shown and changed there at once. */
interface InitiativesRepository {
    suspend fun initiatives(): List<Initiative>

    suspend fun create(initiative: NewInitiative, at: Long)

    /** Write how the initiative goes, as the person. `at` is the moment, in milliseconds. */
    suspend fun postUpdate(initiativeId: String, health: Health, body: String, at: Long)

    suspend fun setStatus(initiativeId: String, status: InitiativeStatus)

    /** Set the initiative aside; the server keeps its projects and updates. */
    suspend fun archive(initiativeId: String, at: Long)
}

@OptIn(ExperimentalUuidApi::class)
class DefaultInitiativesRepository(
    private val api: TrackletApi,
    private val places: Places,
    private val fetches: Fetches
) : InitiativesRepository {
    override suspend fun initiatives(): List<Initiative> {
        val place = places.require()
        return fetches.owned { api.initiatives(place.workspace) }
    }

    override suspend fun create(initiative: NewInitiative, at: Long) {
        val place = places.require()
        val id = Uuid.random().toString()
        fetches.owned { api.createInitiative(place.workspace, id, initiative, at, key()) }
    }

    override suspend fun postUpdate(initiativeId: String, health: Health, body: String, at: Long) {
        val place = places.require()
        fetches.owned {
            api.postInitiativeUpdate(place.workspace, initiativeId, place.account, health, body, at, key())
        }
    }

    override suspend fun setStatus(initiativeId: String, status: InitiativeStatus) {
        val place = places.require()
        fetches.owned { api.setInitiativeStatus(place.workspace, initiativeId, status, key()) }
    }

    override suspend fun archive(initiativeId: String, at: Long) {
        val place = places.require()
        fetches.owned { api.archiveInitiative(place.workspace, initiativeId, at, key()) }
    }

    private fun key() = Uuid.random().toString()
}
