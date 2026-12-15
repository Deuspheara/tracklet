package app.tavren.tracklet.database

import androidx.room3.RoomDatabase
import androidx.room3.withWriteTransaction
import androidx.sqlite.driver.bundled.BundledSQLiteDriver
import app.tavren.tracklet.model.Directory
import app.tavren.tracklet.model.Inbox
import app.tavren.tracklet.model.Issue
import app.tavren.tracklet.model.IssueDetail
import app.tavren.tracklet.model.IssueGroup
import app.tavren.tracklet.model.IssuePage
import app.tavren.tracklet.model.PendingChange
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.ExperimentalCoroutinesApi
import kotlinx.coroutines.IO
import kotlinx.coroutines.flow.Flow
import kotlinx.coroutines.flow.combine
import kotlinx.coroutines.flow.distinctUntilChanged
import kotlinx.coroutines.flow.emitAll
import kotlinx.coroutines.flow.flatMapLatest
import kotlinx.coroutines.flow.flow
import kotlinx.coroutines.flow.flowOf
import kotlinx.coroutines.flow.flowOn
import kotlinx.coroutines.flow.map
import kotlinx.serialization.KSerializer
import kotlinx.serialization.Serializable
import kotlinx.serialization.SerializationException
import kotlinx.serialization.json.Json

/** What a list's document holds: which issues, in which order. */
@Serializable
private data class ListOrder(
    val ids: List<String>,
    val groups: List<IssueGroup>,
    val total: Int,
    val nextCursor: String? = null
)

/** Before the name of each thing the person chose. */
private const val PREFERENCE = "preference:"

/** The name the log's point is kept under. */
private const val CURSOR = "cursor"

/** SQLite takes this many values in one question at the very least. */
private const val ASKED_AT_ONCE = 900

private val json = Json { ignoreUnknownKeys = true }

/** A kept value another version wrote in another shape reads as absent, and is fetched again. */
private fun <T> read(shape: KSerializer<T>, text: String): T? = try {
    json.decodeFromString(shape, text)
} catch (_: SerializationException) {
    null
} catch (_: IllegalArgumentException) {
    null
}

private fun Issue.record() =
    IssueRecord(id, identifier, title, updatedAt, json.encodeToString(Issue.serializer(), this))

private fun IssueRecord.issue() = read(Issue.serializer(), json)

/** The issues of one list's rows, remembering what each row held. One flow's own. */
private class Rereading {
    private var last = emptyMap<String, Pair<String, Issue>>()

    fun issues(records: Sequence<IssueRecord>): Map<String, Issue> {
        val next = HashMap<String, Pair<String, Issue>>(last.size)
        records.forEach { record ->
            val known = last[record.id]?.takeIf { it.first == record.json }
            val issue = known?.second ?: record.issue()
            if (issue != null) next[record.id] = record.json to issue
        }
        last = next
        return next.mapValues { it.value.second }
    }
}

/** [LocalStore] in SQLite through Room. */
@OptIn(ExperimentalCoroutinesApi::class)
internal class RoomStore(private val database: TrackletDatabase) : LocalStore {
    private val dao = database.dao()

    /** A document's value, read again only when its text changed: not when it was only fetched again. */
    private fun <T> document(name: String, shape: KSerializer<T>): Flow<T?> =
        dao.document(name).map { it?.json }.distinctUntilChanged().map { text -> text?.let { read(shape, it) } }

    override fun directory() = document(Kept.DIRECTORY, Directory.serializer()).flowOn(Dispatchers.Default)

    override fun inbox() = document(Kept.INBOX, Inbox.serializer()).flowOn(Dispatchers.Default)

    override fun list(key: String): Flow<CachedList?> = flow {
        // Kept while the list is watched, so that a new order or a further page reads only new rows.
        val read = Rereading()
        emitAll(
            document(Kept.list(key), ListOrder.serializer()).flatMapLatest { order ->
                if (order == null) {
                    flowOf(null)
                } else {
                    rows(order.ids, read).map { rows ->
                        CachedList(order.ids.mapNotNull(rows::get), order.groups, order.total, order.nextCursor)
                    }
                }
            }
        )
    }.distinctUntilChanged().flowOn(Dispatchers.Default)

    private fun rows(ids: List<String>, read: Rereading): Flow<Map<String, Issue>> {
        if (ids.isEmpty()) return flowOf(emptyMap())
        val parts = ids.chunked(ASKED_AT_ONCE).map(dao::issues)
        // A change to one issue gives all the rows again: those that did not change are not read
        // twice, which in a list of thousands is nearly all of them.
        return combine(parts) { found -> read.issues(found.asSequence().flatMap { it.asSequence() }) }
    }

    override fun issue(name: String): Flow<Issue?> =
        dao.issue(name).distinctUntilChanged().map { it?.issue() }.flowOn(Dispatchers.Default)

    override fun detail(name: String): Flow<IssueDetail?> =
        dao.issue(name).distinctUntilChanged().flatMapLatest { row ->
            // A page may be kept for an issue known only by the id it was asked with.
            val id = row?.id ?: name
            val latest = row?.issue()
            document(Kept.detail(id), IssueDetail.serializer()).map { page ->
                page?.copy(issue = latest ?: page.issue)
            }
        }.flowOn(Dispatchers.Default)

    override fun pending(): Flow<List<PendingChange>> =
        dao.pending().map { records -> records.mapNotNull { read(PendingChange.serializer(), it.json) } }
            .flowOn(Dispatchers.Default)

    override suspend fun keptAt(what: String): Long? = dao.keptAt(what)

    override suspend fun cursor(): Long? = dao.readDocument(CURSOR)?.json?.toLongOrNull()

    override suspend fun saveCursor(cursor: Long) = dao.put(DocumentRecord(CURSOR, cursor.toString(), 0))

    override suspend fun outdate(what: String) = if (what.endsWith(':')) dao.outdateAll("$what%") else dao.outdate(what)

    override suspend fun unlist(issueId: String) {
        database.withWriteTransaction {
            dao.documents("${Kept.LISTS}%").forEach { record ->
                val order = read(ListOrder.serializer(), record.json) ?: return@forEach
                if (issueId !in order.ids) return@forEach
                val left = order.copy(ids = order.ids - issueId, total = (order.total - 1).coerceAtLeast(0))
                put(record.name, ListOrder.serializer(), left, record.keptAt)
            }
        }
    }

    override suspend fun forget(issueIds: List<String>) {
        database.withWriteTransaction {
            issueIds.chunked(ASKED_AT_ONCE).forEach { ids ->
                dao.removeIssues(ids)
                dao.removeDocuments(ids.map(Kept::detail))
            }
        }
    }

    override suspend fun saveDirectory(directory: Directory, at: Long) =
        put(Kept.DIRECTORY, Directory.serializer(), directory, at)

    override suspend fun saveInbox(inbox: Inbox, at: Long) = put(Kept.INBOX, Inbox.serializer(), inbox, at)

    override suspend fun saveList(key: String, page: IssuePage, first: Boolean, at: Long, keepRest: Boolean) {
        database.withWriteTransaction {
            val name = Kept.list(key)
            val before = dao.readDocument(name)?.let { read(ListOrder.serializer(), it.json) }
            val listed = page.issues.map { it.id }
            val (ids, cursor) = when {
                // A row that moved between two pages is listed once.
                !first -> (before?.ids.orEmpty() + listed).distinct() to page.nextCursor

                keepRest && before != null ->
                    refreshedOrder(before.ids, before.nextCursor, listed, page.nextCursor)

                else -> listed to page.nextCursor
            }
            putChanged(page.issues)
            put(name, ListOrder.serializer(), ListOrder(ids, page.groups, page.total, cursor), at)
        }
    }

    override fun answer(name: String): Flow<String?> = dao.document(name).distinctUntilChanged().map { it?.json }

    override suspend fun saveAnswer(name: String, json: String, at: Long) = dao.put(DocumentRecord(name, json, at))

    override suspend fun keepFile(id: String, bytes: ByteArray) = dao.putFile(FileRecord(id, bytes))

    override suspend fun file(id: String): ByteArray? = dao.file(id)?.bytes

    override suspend fun dropFile(id: String) = dao.removeFile(id)

    override fun preference(name: String): Flow<String?> =
        dao.document("$PREFERENCE$name").distinctUntilChanged().map { it?.json }

    override suspend fun savePreference(name: String, value: String) =
        dao.put(DocumentRecord("$PREFERENCE$name", value, 0))

    override suspend fun saveIssues(issues: List<Issue>) = database.withWriteTransaction { putChanged(issues) }

    /**
     * Write the rows that differ from what is kept: any write makes every list on screen read all
     * its rows again, and most of a refreshed page is as it was.
     */
    private suspend fun putChanged(issues: List<Issue>) {
        val records = issues.map { it.record() }
        val kept = records.map { it.id }.chunked(ASKED_AT_ONCE)
            .flatMap { dao.readIssues(it) }
            .associate { it.id to it.json }
        val changed = records.filter { kept[it.id] != it.json }
        if (changed.isNotEmpty()) dao.putIssues(changed)
    }

    override suspend fun saveDetail(detail: IssueDetail, at: Long) {
        database.withWriteTransaction {
            putChanged(listOf(detail.issue) + detail.children)
            put(Kept.detail(detail.issue.id), IssueDetail.serializer(), detail, at)
        }
    }

    override suspend fun search(words: String, limit: Int): List<Issue> {
        val literal = words.trim().replace("!", "!!").replace("%", "!%").replace("_", "!_")
        if (literal.isEmpty()) return emptyList()
        return dao.search("%$literal%", limit).mapNotNull { it.issue() }
    }

    override suspend fun add(change: PendingChange) =
        dao.add(PendingRecord(id = change.id, json = json.encodeToString(PendingChange.serializer(), change)))

    override suspend fun remove(changeId: String) = dao.remove(changeId)

    override suspend fun close() = database.close()

    private suspend fun <T> put(name: String, shape: KSerializer<T>, value: T, at: Long) =
        dao.put(DocumentRecord(name, json.encodeToString(shape, value), at))
}

/** Finish a platform's builder the same way everywhere. */
internal fun RoomDatabase.Builder<TrackletDatabase>.store(): LocalStore = RoomStore(
    setDriver(BundledSQLiteDriver())
        .setQueryCoroutineContext(Dispatchers.IO)
        .build()
)
