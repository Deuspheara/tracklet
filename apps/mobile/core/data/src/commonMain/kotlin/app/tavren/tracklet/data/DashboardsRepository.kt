package app.tavren.tracklet.data

import app.tavren.tracklet.model.Dashboard
import app.tavren.tracklet.model.TileEdit
import app.tavren.tracklet.network.TrackletApi
import app.tavren.tracklet.network.editTiles as editedTiles
import kotlin.uuid.ExperimentalUuidApi
import kotlin.uuid.Uuid

/** Dashboards, asked of the server when they are shown and changed there at once. */
interface DashboardsRepository {
    suspend fun dashboards(): List<Dashboard>

    /** Make a dashboard with the usual charts; gives its id. `at` is the moment, in milliseconds. */
    suspend fun create(name: String, at: Long): String

    suspend fun rename(id: String, name: String)

    /** Change the charts, starting from what the server has now. */
    suspend fun editTiles(id: String, edit: TileEdit)

    suspend fun delete(id: String)
}

@OptIn(ExperimentalUuidApi::class)
class DefaultDashboardsRepository(
    private val api: TrackletApi,
    private val places: Places,
    private val fetches: Fetches
) : DashboardsRepository {
    override suspend fun dashboards(): List<Dashboard> {
        val place = places.require()
        return fetches.owned { api.dashboards(place.workspace) }
    }

    override suspend fun create(name: String, at: Long): String {
        val place = places.require()
        val id = Uuid.random().toString()
        fetches.owned { api.createDashboard(place.workspace, id, name, place.account, at, key()) }
        return id
    }

    override suspend fun rename(id: String, name: String) {
        val place = places.require()
        fetches.owned { api.renameDashboard(place.workspace, id, name, key()) }
    }

    override suspend fun editTiles(id: String, edit: TileEdit) {
        val place = places.require()
        fetches.owned {
            val tiles = api.dashboardTiles(place.workspace, id)
            if (tiles != null) api.setDashboardTiles(place.workspace, id, editedTiles(tiles, edit), key())
        }
    }

    override suspend fun delete(id: String) {
        val place = places.require()
        fetches.owned { api.deleteDashboard(place.workspace, id, key()) }
    }

    private fun key() = Uuid.random().toString()
}
