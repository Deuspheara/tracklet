package app.tavren.tracklet.data

import app.tavren.tracklet.model.CycleSummary
import app.tavren.tracklet.model.NewCycle
import app.tavren.tracklet.model.ProgressDay
import app.tavren.tracklet.model.RolledOver
import app.tavren.tracklet.network.TrackletApi
import kotlin.uuid.ExperimentalUuidApi
import kotlin.uuid.Uuid

/** Cycles, which the server counts and changes in several rows at once: they need it now. */
interface CyclesRepository {
    /** How a cycle has gone, a day at a time. */
    suspend fun progress(cycleId: String): List<ProgressDay>

    /** The cycles of these teams, team by team, oldest first. */
    suspend fun cycles(teamIds: List<String>): List<CycleSummary>

    suspend fun create(cycle: NewCycle)

    /** Start an upcoming cycle today; the one running ends yesterday. */
    suspend fun start(cycleId: String, today: Long)

    /** Move the unfinished issues of a cycle into the next one, which is made if there is none. */
    suspend fun rollOver(cycleId: String): RolledOver
}

class DefaultCyclesRepository(private val api: TrackletApi, private val places: Places, private val fetches: Fetches) :
    CyclesRepository {
    override suspend fun progress(cycleId: String): List<ProgressDay> {
        val place = places.require()
        return fetches.owned { api.cycleProgress(place.workspace, cycleId) }
    }

    override suspend fun cycles(teamIds: List<String>): List<CycleSummary> {
        val place = places.require()
        return fetches.owned { teamIds.flatMap { api.cycles(place.workspace, it) } }
    }

    @OptIn(ExperimentalUuidApi::class)
    override suspend fun create(cycle: NewCycle) {
        val place = places.require()
        val id = Uuid.random().toString()
        fetches.owned { api.createCycle(place.workspace, id, cycle, Uuid.random().toString()) }
    }

    @OptIn(ExperimentalUuidApi::class)
    override suspend fun start(cycleId: String, today: Long) {
        val place = places.require()
        fetches.owned { api.startCycle(place.workspace, cycleId, today, Uuid.random().toString()) }
    }

    @OptIn(ExperimentalUuidApi::class)
    override suspend fun rollOver(cycleId: String): RolledOver {
        val place = places.require()
        return fetches.owned { api.rollOverCycle(place.workspace, cycleId, Uuid.random().toString()) }
    }
}
