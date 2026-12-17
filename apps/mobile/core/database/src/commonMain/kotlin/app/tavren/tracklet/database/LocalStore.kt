package app.tavren.tracklet.database

import app.tavren.tracklet.model.Directory
import app.tavren.tracklet.model.Inbox
import app.tavren.tracklet.model.Issue
import app.tavren.tracklet.model.IssueDetail
import app.tavren.tracklet.model.IssueGroup
import app.tavren.tracklet.model.IssuePage
import app.tavren.tracklet.model.PendingChange
import kotlinx.coroutines.flow.Flow

/** The pages of a list read so far, in the server's order. */
data class CachedList(val issues: List<Issue>, val groups: List<IssueGroup>, val total: Int, val nextCursor: String?)

/**
 * The order of a list once its first page is asked again: the page, followed by what had been read
 * beyond it, so that a long list does not shrink under the person reading it. `before` and
 * `beforeCursor` are what was kept.
 */
fun refreshedOrder(
    before: List<String>,
    beforeCursor: String?,
    page: List<String>,
    pageCursor: String?
): Pair<List<String>, String?> {
    // A page that is the whole list, or no shorter than what was read, replaces it.
    if (pageCursor == null || before.size <= page.size) return page to pageCursor
    val last = before.indexOf(page.lastOrNull())
    val fresh = page.toHashSet()
    val rest = before.drop(if (last >= 0) last + 1 else page.size).filterNot { it in fresh }
    return if (rest.isEmpty()) page to pageCursor else page + rest to beforeCursor
}

/** Names of the answers kept, by which their age is asked. */
object Kept {
    const val DIRECTORY = "directory"
    const val INBOX = "inbox"

    fun list(key: String) = "list:$key"

    fun detail(issueId: String) = "detail:$issueId"

    /** Every list, and every issue's page: what [LocalStore.outdate] takes to mean all of them. */
    const val LISTS = "list:"
    const val DETAILS = "detail:"

    const val DEPENDENCIES = "project-dependencies"
    const val PROJECTS = "projects"
    const val VIEWS = "views"
    const val MAIL_PREFS = "mail-prefs"
    const val SHORTCUTS = "shortcuts"

    fun updates(projectId: String) = "$UPDATES$projectId"

    /** Every project's updates. */
    const val UPDATES = "updates:"
}

/**
 * What one person's phone keeps of one workspace. The screens read only this; the network writes
 * into it. Each flow gives what is kept now and again after every change; null means nothing was
 * ever kept. Times are milliseconds.
 */
interface LocalStore :
    LocalAnswers,
    LocalFiles,
    LocalPreferences {
    fun directory(): Flow<Directory?>

    fun list(key: String): Flow<CachedList?>

    /** An issue by its id or its identifier. */
    fun issue(name: String): Flow<Issue?>

    /** The page of an issue by its id or its identifier. */
    fun detail(name: String): Flow<IssueDetail?>

    fun inbox(): Flow<Inbox?>

    /** The changes waiting to be sent, oldest first. */
    fun pending(): Flow<List<PendingChange>>

    /** When the answer named `what` (see [Kept]) was received. */
    suspend fun keptAt(what: String): Long?

    /** The point of the server's log what is kept has been brought up to. */
    suspend fun cursor(): Long?

    suspend fun saveCursor(cursor: Long)

    /**
     * Mark what is named `what` (see [Kept]) as old, so that it is asked for again; a name ending
     * in a colon means all that start with it. What is kept still shows meanwhile.
     */
    suspend fun outdate(what: String)

    /** Take an issue out of every list, keeping what is known of it. */
    suspend fun unlist(issueId: String)

    /** Remove these issues and their pages: they are gone, or no longer to be read. */
    suspend fun forget(issueIds: List<String>)

    suspend fun saveDirectory(directory: Directory, at: Long)

    /**
     * The first page replaces the list, a further one adds to it. With `keepRest`, a first page
     * leaves what was read beyond it ([refreshedOrder]).
     */
    suspend fun saveList(key: String, page: IssuePage, first: Boolean, at: Long, keepRest: Boolean = false)

    suspend fun saveIssues(issues: List<Issue>)

    suspend fun saveDetail(detail: IssueDetail, at: Long)

    suspend fun saveInbox(inbox: Inbox, at: Long)

    /** Kept issues whose title or identifier holds `words`, the latest changed first. */
    suspend fun search(words: String, limit: Int = 50): List<Issue>

    suspend fun add(change: PendingChange)

    suspend fun remove(changeId: String)

    suspend fun close()
}

/** Answers of the server that are only read whole, kept as the repository wrote them. */
interface LocalAnswers {
    fun answer(name: String): Flow<String?>

    suspend fun saveAnswer(name: String, json: String, at: Long)
}

/** What files waiting to be sent hold. */
interface LocalFiles {
    suspend fun keepFile(id: String, bytes: ByteArray)

    suspend fun file(id: String): ByteArray?

    suspend fun dropFile(id: String)
}

/** Things the person chose, or that are kept by a name, on this phone. */
interface LocalPreferences {
    fun preference(name: String): Flow<String?>

    suspend fun savePreference(name: String, value: String)
}

/** Makes and removes stores. A name belongs to one account in one workspace. */
interface LocalStores {
    /** Returns once what is kept can be read: an iPhone seals it while it is locked. */
    suspend fun awaitReadable() = Unit

    fun open(name: String): LocalStore

    /** Remove everything kept under `name`; its store must be closed. */
    suspend fun delete(name: String)
}
