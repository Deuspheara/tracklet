package app.tavren.tracklet.data

import app.tavren.tracklet.network.TrackletApi
import kotlin.uuid.ExperimentalUuidApi
import kotlin.uuid.Uuid

/** The dates of projects, changed on the server at once; the projects are read again after. */
interface TimelineRepository {
    /** Give a project its start and target, as days counted since 1970-01-01. */
    suspend fun setDates(projectId: String, startOn: Long, targetOn: Long)
}

@OptIn(ExperimentalUuidApi::class)
class DefaultTimelineRepository(
    private val api: TrackletApi,
    private val places: Places,
    private val fetches: Fetches,
    private val browse: BrowseRepository
) : TimelineRepository {
    override suspend fun setDates(projectId: String, startOn: Long, targetOn: Long) {
        val place = places.require()
        fetches.owned { api.setProjectDates(place.workspace, projectId, startOn, targetOn, Uuid.random().toString()) }
        browse.refreshProjects(force = true)
    }
}
