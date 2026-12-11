package app.tavren.tracklet.data

import app.tavren.tracklet.model.Health
import app.tavren.tracklet.model.ProjectStatus
import app.tavren.tracklet.model.TrackletException
import app.tavren.tracklet.network.TrackletApi
import kotlin.uuid.ExperimentalUuidApi
import kotlin.uuid.Uuid

/** What someone changes of a project: sent at once, and the projects are read again after. */
interface ProjectsRepository {
    /** Write how the project goes, as the person. `at` is the moment, in milliseconds. */
    suspend fun postUpdate(projectId: String, health: Health, body: String, at: Long)

    suspend fun setStatus(projectId: String, status: ProjectStatus)

    /** Null for nobody. */
    suspend fun setLead(projectId: String, personId: String?)

    /** Days counted since 1970-01-01; null clears one. */
    suspend fun setDates(projectId: String, startOn: Long?, targetOn: Long?)
}

@OptIn(ExperimentalUuidApi::class)
class DefaultProjectsRepository(
    private val api: TrackletApi,
    private val places: Places,
    private val fetches: Fetches,
    private val browse: BrowseRepository
) : ProjectsRepository {
    override suspend fun postUpdate(projectId: String, health: Health, body: String, at: Long) {
        val place = places.require()
        fetches.owned {
            api.postProjectUpdate(place.workspace, projectId, place.account, health, body, at, key())
        }
        // The latest update gives the project its health.
        readAgain {
            browse.refreshUpdates(projectId, force = true)
            browse.refreshProjects(force = true)
        }
    }

    override suspend fun setStatus(projectId: String, status: ProjectStatus) {
        val place = places.require()
        fetches.owned { api.setProjectStatus(place.workspace, projectId, status, key()) }
        readAgain { browse.refreshProjects(force = true) }
    }

    override suspend fun setLead(projectId: String, personId: String?) {
        val place = places.require()
        fetches.owned { api.setProjectLead(place.workspace, projectId, personId, key()) }
        readAgain { browse.refreshProjects(force = true) }
    }

    override suspend fun setDates(projectId: String, startOn: Long?, targetOn: Long?) {
        val place = places.require()
        fetches.owned { api.setProjectDates(place.workspace, projectId, startOn, targetOn, key()) }
        readAgain { browse.refreshProjects(force = true) }
    }

    /** The change is made: failing to read it back is not a failure to make it. */
    private suspend fun readAgain(read: suspend () -> Unit) {
        try {
            read()
        } catch (_: TrackletException) {
            // The page asks again when it is next shown.
        }
    }

    private fun key() = Uuid.random().toString()
}
