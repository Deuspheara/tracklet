package app.tavren.tracklet.data

import app.tavren.tracklet.model.Change
import app.tavren.tracklet.model.DescriptionVersionDetail
import app.tavren.tracklet.model.IssueLink
import app.tavren.tracklet.model.Milestone
import app.tavren.tracklet.model.ReadableNames
import app.tavren.tracklet.model.RelationKind
import app.tavren.tracklet.model.Reminder
import app.tavren.tracklet.network.TrackletApi
import kotlin.uuid.ExperimentalUuidApi
import kotlin.uuid.Uuid
import kotlinx.coroutines.flow.first
import kotlinx.serialization.SerializationException
import kotlinx.serialization.builtins.ListSerializer
import kotlinx.serialization.json.Json

/**
 * What is done to an issue as a whole. The changes are kept at once and sent when they can be;
 * what is asked of the server needs it now.
 */
interface IssueActions {
    suspend fun archive(issueId: String, archived: Boolean)

    /** Delete, which the server keeps for a while, or restore. */
    suspend fun trash(issueId: String, trashed: Boolean)

    suspend fun relate(issueId: String, kind: RelationKind, other: IssueLink)
    suspend fun unrelate(issueId: String, relationId: String)
    suspend fun remind(issueId: String, at: Long)
    suspend fun forgetReminder(issueId: String, reminderId: String)

    suspend fun subscribe(issueId: String, subscribed: Boolean)

    /** Your reminder of the issue, asked of the server. */
    suspend fun reminder(issueId: String): Reminder?

    /** One version of the issue's description and what it changed, asked of the server. */
    suspend fun descriptionVersion(issueId: String, versionId: String): DescriptionVersionDetail

    /** A copy of the issue, made by the server now; gives its id. */
    suspend fun duplicate(issueId: String): String

    /** Put an issue among the others of its column, `index` of them before it: asked of the server now. */
    suspend fun place(issueId: String, others: List<String>, index: Int)

    /** The milestones of a project: the server's, or the ones kept when it cannot be asked. */
    suspend fun milestones(projectId: String): List<Milestone>
}

class DefaultIssueActions(
    private val api: TrackletApi,
    private val places: Places,
    private val fetches: Fetches,
    private val outbox: Outbox,
    private val readable: ReadableNames = ReadableNames()
) : IssueActions {
    override suspend fun archive(issueId: String, archived: Boolean) =
        outbox.add(Change.ArchiveIssue(issueId, archived))

    override suspend fun trash(issueId: String, trashed: Boolean) = outbox.add(Change.TrashIssue(issueId, trashed))

    override suspend fun relate(issueId: String, kind: RelationKind, other: IssueLink) =
        outbox.add(Change.Relate(issueId, kind, other))

    override suspend fun unrelate(issueId: String, relationId: String) =
        outbox.add(Change.Unrelate(issueId, relationId))

    override suspend fun remind(issueId: String, at: Long) = outbox.add(Change.Remind(issueId, at))

    override suspend fun forgetReminder(issueId: String, reminderId: String) =
        outbox.add(Change.ForgetReminder(issueId, reminderId))

    override suspend fun subscribe(issueId: String, subscribed: Boolean) =
        outbox.add(Change.Subscribe(issueId, subscribed))

    override suspend fun reminder(issueId: String): Reminder? {
        val place = places.require()
        return fetches.owned { api.reminder(place.workspace, issueId) }
    }

    override suspend fun descriptionVersion(issueId: String, versionId: String): DescriptionVersionDetail {
        val place = places.require()
        return readable.version(fetches.owned { api.descriptionVersion(place.workspace, issueId, versionId) })
    }

    @OptIn(ExperimentalUuidApi::class)
    override suspend fun duplicate(issueId: String): String {
        val place = places.require()
        return fetches.owned {
            val copy = api.duplicate(place.workspace, issueId, Uuid.random().toString())
            place.store.saveIssues(listOf(copy))
            copy.id
        }
    }

    @OptIn(ExperimentalUuidApi::class)
    override suspend fun place(issueId: String, others: List<String>, index: Int) {
        val place = places.require()
        fetches.owned { api.rankIssue(place.workspace, issueId, others, index, Uuid.random().toString()) }
    }

    override suspend fun milestones(projectId: String): List<Milestone> {
        val place = places.require()
        val name = "milestones:$projectId"
        val shape = ListSerializer(Milestone.serializer())
        return try {
            fetches.owned {
                api.milestones(place.workspace, projectId)
                    .also { place.store.savePreference(name, Json.encodeToString(shape, it)) }
            }
        } catch (failed: app.tavren.tracklet.model.TrackletException) {
            val kept = place.store.preference(name).first() ?: throw failed
            try {
                Json.decodeFromString(shape, kept)
            } catch (_: SerializationException) {
                throw failed
            }
        }
    }
}
