package app.tavren.tracklet.data

import app.tavren.tracklet.model.BlockedPerson
import app.tavren.tracklet.model.ReportReason
import app.tavren.tracklet.network.TrackletApi
import kotlin.uuid.ExperimentalUuidApi
import kotlin.uuid.Uuid

/**
 * Reporting and blocking. Both need the server now: nothing waits in the outbox, so that nobody
 * believes they are protected when the server has not heard of it.
 */
interface ModerationRepository {
    /** Report an issue, or with `commentId` one of its comments. */
    suspend fun report(issueId: String, commentId: String?, reason: ReportReason, note: String)

    suspend fun blocked(): List<BlockedPerson>

    /** Block or unblock; everything kept is asked for again, since it now reads differently. */
    suspend fun setBlocked(userId: String, blocked: Boolean)
}

@OptIn(ExperimentalUuidApi::class)
class DefaultModerationRepository(
    private val api: TrackletApi,
    private val places: Places,
    private val fetches: Fetches,
    private val shown: Shown
) : ModerationRepository {
    override suspend fun report(issueId: String, commentId: String?, reason: ReportReason, note: String) {
        val place = places.require()
        fetches.owned { api.report(place.workspace, issueId, commentId, reason, note, key()) }
    }

    override suspend fun blocked(): List<BlockedPerson> {
        val place = places.require()
        return fetches.owned { api.blocks(place.workspace) }
    }

    override suspend fun setBlocked(userId: String, blocked: Boolean) {
        val place = places.require()
        fetches.owned { api.setBlocked(place.workspace, userId, blocked, key()) }
        Touched.EVERYTHING.names.forEach { fetches.outdate(place, it) }
        shown.refresh()
    }

    private fun key() = Uuid.random().toString()
}
