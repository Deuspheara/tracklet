package app.tavren.tracklet.data

import app.tavren.tracklet.database.Kept
import app.tavren.tracklet.model.ATTACHMENT_BYTES_MAX
import app.tavren.tracklet.model.ATTACHMENT_REFUSED_EMPTY
import app.tavren.tracklet.model.ATTACHMENT_REFUSED_KIND
import app.tavren.tracklet.model.ATTACHMENT_REFUSED_SIZE
import app.tavren.tracklet.model.Change
import app.tavren.tracklet.model.Failure
import app.tavren.tracklet.model.Issue
import app.tavren.tracklet.model.IssueDetail
import app.tavren.tracklet.model.IssueEdit
import app.tavren.tracklet.model.IssueQuery
import app.tavren.tracklet.model.Line
import app.tavren.tracklet.model.ListChoice
import app.tavren.tracklet.model.NewIssue
import app.tavren.tracklet.model.ReadableNames
import app.tavren.tracklet.model.TrackletException
import app.tavren.tracklet.model.contentTypeFor
import app.tavren.tracklet.network.TrackletApi
import kotlin.uuid.ExperimentalUuidApi
import kotlin.uuid.Uuid
import kotlinx.coroutines.flow.Flow
import kotlinx.coroutines.flow.combine
import kotlinx.coroutines.flow.first
import kotlinx.coroutines.flow.flowOf
import kotlinx.coroutines.flow.map
import kotlinx.coroutines.flow.onCompletion
import kotlinx.coroutines.flow.onStart
import kotlinx.serialization.SerializationException
import kotlinx.serialization.json.Json

/**
 * Issues of the current workspace. The flows give what the phone keeps, with unsent changes
 * applied; the refreshes ask the server to bring that up to date; the changes are kept at once
 * and sent when they can be.
 */
interface IssueRepository {
    fun list(query: IssueQuery): Flow<IssueList>

    /** How the person chose to see the list called `list`, on this phone; `usual` until they have. */
    fun choice(list: String, usual: ListChoice = ListChoice()): Flow<ListChoice>

    suspend fun choose(list: String, choice: ListChoice)

    /**
     * The first page again, if what is kept is no longer fresh, or always when `force`d, which
     * also starts the list over.
     */
    suspend fun refresh(query: IssueQuery, force: Boolean = false)

    /** The page after the last one kept, if there is one. */
    suspend fun loadMore(query: IssueQuery)

    /** The page of an issue by its id or identifier; null until something of it is known. */
    fun detail(name: String): Flow<IssueDetail?>

    suspend fun refreshDetail(name: String, force: Boolean = false)

    /** The server's answer to `words`. Cancelling it cancels the request. */
    suspend fun search(words: String): List<Issue>

    /** What the phone already keeps that answers `words`. */
    suspend fun searchKept(words: String): List<Issue>

    /** What the phone keeps of these issues, by their ids. */
    fun known(ids: List<String>): Flow<Map<String, Issue>>

    suspend fun edit(issueId: String, edit: IssueEdit)

    suspend fun comment(issueId: String, lines: List<Line>, parentId: String? = null)

    suspend fun react(issueId: String, emoji: String, on: Boolean, commentId: String? = null)

    suspend fun editComment(issueId: String, commentId: String, lines: List<Line>)
    suspend fun deleteComment(issueId: String, commentId: String)

    /**
     * Replace the description now, if it still reads as `base` names it. It is not queued: a
     * conflict, thrown with how it reads now, is the writer's to settle.
     */
    suspend fun saveDescription(issueId: String, lines: List<Line>, base: String)

    /** File a new issue; gives the id it will have. */
    suspend fun create(draft: NewIssue): String

    /**
     * Attach a file to an issue, which may be one still to be filed. Throws a refusal, in words,
     * for a file the server would not take.
     */
    suspend fun attach(issueId: String, filename: String, bytes: ByteArray)
}

class DefaultIssueRepository(
    private val api: TrackletApi,
    private val places: Places,
    private val fetches: Fetches,
    private val outbox: Outbox,
    private val watched: Watched,
    private val readable: ReadableNames = ReadableNames()
) : IssueRepository {
    override fun list(query: IssueQuery): Flow<IssueList> = places.watch(IssueList()) { place ->
        combine(place.store.list(query.key), place.store.pending(), place.store.directory()) { kept, pending, names ->
            val shown = overlaid(kept, query, pending, place.account, names)
            shown.copy(groups = readable.groups(shown.groups, query.view.grouping))
        }
    }.onStart { watched.add(query) }.onCompletion { watched.remove(query) }

    override suspend fun refresh(query: IssueQuery, force: Boolean) =
        fetches.refresh(Kept.list(query.key), Fresh.LIST, force) { place ->
            val page = api.issues(place.workspace, query, cursor = null)
            place.store.saveList(query.key, page, first = true, fetches.time(), keepRest = !force)
        }

    override fun choice(list: String, usual: ListChoice): Flow<ListChoice> = places.watch(usual) { place ->
        place.store.preference(list).map { kept -> kept?.let(::readChoice) ?: usual }
    }

    override suspend fun choose(list: String, choice: ListChoice) =
        places.require().store.savePreference(list, Json.encodeToString(ListChoice.serializer(), choice))

    /** A choice another version wrote in another shape reads as none made. */
    private fun readChoice(kept: String): ListChoice? = try {
        Json.decodeFromString(ListChoice.serializer(), kept)
    } catch (_: SerializationException) {
        null
    }

    override suspend fun loadMore(query: IssueQuery) {
        val place = places.require()
        fetches.once("${place.name}/more:${query.key}") {
            val cursor = place.store.list(query.key).first()?.nextCursor ?: return@once
            val page = api.issues(place.workspace, query, cursor)
            place.store.saveList(query.key, page, first = false, fetches.time())
        }
    }

    override fun detail(name: String): Flow<IssueDetail?> = places.watch<IssueDetail?>(null) { place ->
        combine(place.store.detail(name), place.store.pending(), place.store.directory()) { kept, pending, names ->
            overlaid(kept, name, pending, place.account, names)?.let(readable::detail)
        }
    }.onStart { watched.addDetail(name) }.onCompletion { watched.removeDetail(name) }

    override suspend fun refreshDetail(name: String, force: Boolean) {
        val place = places.require()
        // A draft is not known to the server yet.
        val draft = place.store.pending().first().any { (it.change as? Change.CreateIssue)?.draft?.id == name }
        if (draft) return
        val id = place.store.issue(name).first()?.id ?: name
        fetches.refresh(Kept.detail(id), Fresh.DETAIL, force) { here ->
            here.store.saveDetail(api.issue(here.workspace, name), fetches.time())
        }
    }

    override suspend fun search(words: String): List<Issue> {
        val place = places.require()
        // Not shared as other requests are: a search overtaken by more typing is stopped.
        return fetches.owned {
            api.issues(place.workspace, IssueQuery(text = words), cursor = null).issues
                .also { place.store.saveIssues(it) }
        }
    }

    override suspend fun searchKept(words: String): List<Issue> = places.require().store.search(words)

    override fun known(ids: List<String>): Flow<Map<String, Issue>> = places.watch(emptyMap()) { place ->
        if (ids.isEmpty()) {
            flowOf(emptyMap())
        } else {
            combine(ids.map { place.store.issue(it) }) { found -> found.filterNotNull().associateBy { it.id } }
        }
    }

    override suspend fun edit(issueId: String, edit: IssueEdit) = outbox.add(Change.EditIssue(issueId, edit))

    @OptIn(ExperimentalUuidApi::class)
    override suspend fun comment(issueId: String, lines: List<Line>, parentId: String?) =
        outbox.add(Change.AddComment(issueId, Uuid.random().toString(), lines, parentId))

    override suspend fun react(issueId: String, emoji: String, on: Boolean, commentId: String?) =
        outbox.add(Change.React(issueId, emoji, on, commentId))

    override suspend fun editComment(issueId: String, commentId: String, lines: List<Line>) =
        outbox.add(Change.EditComment(issueId, commentId, lines))

    override suspend fun deleteComment(issueId: String, commentId: String) =
        outbox.add(Change.DeleteComment(issueId, commentId))

    @OptIn(ExperimentalUuidApi::class)
    override suspend fun saveDescription(issueId: String, lines: List<Line>, base: String) {
        val place = places.require()
        fetches.owned {
            val saved = api.saveDescription(place.workspace, issueId, lines, base, Uuid.random().toString())
            place.store.detail(issueId).first()?.let {
                place.store.saveDetail(it.copy(description = saved), fetches.time())
            }
        }
    }

    @OptIn(ExperimentalUuidApi::class)
    override suspend fun attach(issueId: String, filename: String, bytes: ByteArray) {
        val type = contentTypeFor(filename) ?: refuse(ATTACHMENT_REFUSED_KIND)
        if (bytes.isEmpty()) refuse(ATTACHMENT_REFUSED_EMPTY)
        if (bytes.size > ATTACHMENT_BYTES_MAX) refuse(ATTACHMENT_REFUSED_SIZE)
        val id = Uuid.random().toString()
        // Kept before the change that sends it, so that the change always finds it.
        places.require().store.keepFile(id, bytes)
        outbox.add(Change.Attach(issueId, id, filename, type, bytes.size.toLong()))
    }

    private fun refuse(reason: String): Nothing = throw TrackletException(Failure.Refused(reason))

    @OptIn(ExperimentalUuidApi::class)
    override suspend fun create(draft: NewIssue): String {
        val id = draft.id.ifEmpty { Uuid.random().toString() }
        outbox.add(Change.CreateIssue(draft.copy(id = id)))
        return id
    }
}
