package app.tavren.tracklet.data

import app.tavren.tracklet.model.TriageQueue
import app.tavren.tracklet.model.TriageVerdict
import app.tavren.tracklet.network.TrackletApi
import kotlin.uuid.ExperimentalUuidApi
import kotlin.uuid.Uuid

/** A team's triage queue, asked of the server when it is shown and decided there at once. */
interface TriageRepository {
    suspend fun queue(team: String, snoozedToo: Boolean): TriageQueue

    suspend fun decide(issueId: String, verdict: TriageVerdict)
}

@OptIn(ExperimentalUuidApi::class)
class DefaultTriageRepository(private val api: TrackletApi, private val places: Places, private val fetches: Fetches) :
    TriageRepository {
    override suspend fun queue(team: String, snoozedToo: Boolean): TriageQueue {
        val place = places.require()
        return fetches.owned { api.triageQueue(place.workspace, team, snoozedToo) }
    }

    override suspend fun decide(issueId: String, verdict: TriageVerdict) {
        val place = places.require()
        fetches.owned { api.decideTriage(place.workspace, issueId, verdict, Uuid.random().toString()) }
    }
}
