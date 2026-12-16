package app.tavren.tracklet.feature.issues

import app.tavren.tracklet.data.BrowseRepository
import app.tavren.tracklet.data.DirectoryRepository
import app.tavren.tracklet.data.Drafts
import app.tavren.tracklet.data.IssueActions
import app.tavren.tracklet.data.IssueList
import app.tavren.tracklet.data.IssueRepository
import app.tavren.tracklet.data.Media
import app.tavren.tracklet.data.ModerationRepository
import app.tavren.tracklet.data.PendingSignIn
import app.tavren.tracklet.data.SessionRepository
import app.tavren.tracklet.data.SessionState
import app.tavren.tracklet.model.Account
import app.tavren.tracklet.model.BlockedPerson
import app.tavren.tracklet.model.DescriptionVersionDetail
import app.tavren.tracklet.model.Diagram
import app.tavren.tracklet.model.Directory
import app.tavren.tracklet.model.Failure
import app.tavren.tracklet.model.Favorite
import app.tavren.tracklet.model.Issue
import app.tavren.tracklet.model.IssueDetail
import app.tavren.tracklet.model.IssueEdit
import app.tavren.tracklet.model.IssueLink
import app.tavren.tracklet.model.IssueQuery
import app.tavren.tracklet.model.Line
import app.tavren.tracklet.model.LinkPreview
import app.tavren.tracklet.model.ListChoice
import app.tavren.tracklet.model.Milestone
import app.tavren.tracklet.model.NewIssue
import app.tavren.tracklet.model.NewProject
import app.tavren.tracklet.model.Priority
import app.tavren.tracklet.model.ProjectInfo
import app.tavren.tracklet.model.ProjectUpdate
import app.tavren.tracklet.model.RelationKind
import app.tavren.tracklet.model.Reminder
import app.tavren.tracklet.model.ReportReason
import app.tavren.tracklet.model.SavedView
import app.tavren.tracklet.model.SignInOptions
import app.tavren.tracklet.model.StateKind
import app.tavren.tracklet.model.Team
import app.tavren.tracklet.model.TrackletException
import app.tavren.tracklet.model.ViewDraft
import app.tavren.tracklet.model.WorkflowState
import app.tavren.tracklet.model.WorkspaceRef
import kotlinx.coroutines.CompletableDeferred
import kotlinx.coroutines.flow.Flow
import kotlinx.coroutines.flow.MutableStateFlow
import kotlinx.coroutines.flow.flowOf
import kotlinx.coroutines.flow.map
import kotlinx.serialization.KSerializer
import kotlinx.serialization.json.Json

internal fun issue(id: String, state: String) = Issue(id, "ENG-$id", "Issue $id", "team", state, Priority.None)

private val states = listOf(
    WorkflowState("todo", "Todo", StateKind.Todo),
    WorkflowState("doing", "In Progress", StateKind.Started)
)

internal val names = Directory(
    "w",
    "Demo",
    "me",
    listOf(Team("team", "ENG", "Engineering", listOf("me"), states)),
    emptyList()
)

internal class FakeDirectory : DirectoryRepository {
    override val directory = MutableStateFlow<Directory?>(names)

    override suspend fun refresh(force: Boolean) = Unit
}

/** Lists and pages as they are put in; refreshes are recorded, and fail as told. */
internal class FakeIssues : IssueRepository {
    val lists = MutableStateFlow(mapOf<String, IssueList>())
    val pages = MutableStateFlow(mapOf<String, IssueDetail>())
    val refreshed = mutableListOf<String>()
    val more = mutableListOf<String>()
    val edits = mutableListOf<IssueEdit>()

    /** The issues each edit was made to, in order. */
    val edited = mutableListOf<String>()

    /** Each edit with the issue it was made to. */
    val editsBy = mutableListOf<Pair<String, IssueEdit>>()
    val comments = mutableListOf<Pair<String, String?>>()
    val reactions = mutableListOf<Pair<String, Boolean>>()
    var failure: Failure? = null
    var gate: CompletableDeferred<Unit>? = null

    private fun fail() {
        failure?.let { throw TrackletException(it) }
    }

    override fun list(query: IssueQuery): Flow<IssueList> = lists.map { it[query.key] ?: IssueList() }

    val choices = MutableStateFlow(mapOf<String, ListChoice>())

    override fun choice(list: String, usual: ListChoice): Flow<ListChoice> = choices.map { it[list] ?: usual }

    override suspend fun choose(list: String, choice: ListChoice) {
        choices.value += list to choice
    }

    override suspend fun refresh(query: IssueQuery, force: Boolean) {
        refreshed += query.key
        fail()
    }

    override suspend fun loadMore(query: IssueQuery) {
        more += query.key
        gate?.await()
        fail()
    }

    override fun detail(name: String): Flow<IssueDetail?> = pages.map { it[name] }
    override suspend fun refreshDetail(name: String, force: Boolean) = fail()

    override suspend fun edit(issueId: String, edit: IssueEdit) {
        edits += edit
        edited += issueId
        editsBy += issueId to edit
    }

    /** The lines of each comment sent. */
    val sent = mutableListOf<List<Line>>()

    override suspend fun comment(issueId: String, lines: List<Line>, parentId: String?) {
        sent += lines
        comments += lines.joinToString("\n") { it.text } to parentId
    }

    val reworded = mutableListOf<Pair<String, List<Line>>>()
    val deleted = mutableListOf<String>()
    val described = mutableListOf<Pair<List<Line>, String>>()
    var conflict: Failure? = null

    val attached = mutableListOf<Pair<String, String>>()

    override suspend fun attach(issueId: String, filename: String, bytes: ByteArray) {
        fail()
        attached += issueId to filename
    }

    override suspend fun editComment(issueId: String, commentId: String, lines: List<Line>) {
        reworded += commentId to lines
    }

    override suspend fun deleteComment(issueId: String, commentId: String) {
        deleted += commentId
    }

    override suspend fun saveDescription(issueId: String, lines: List<Line>, base: String) {
        conflict?.let { throw TrackletException(it) }
        fail()
        described += lines to base
    }

    override suspend fun react(issueId: String, emoji: String, on: Boolean, commentId: String?) {
        reactions += emoji to on
    }

    var found = emptyList<Issue>()
    val created = mutableListOf<NewIssue>()

    override suspend fun search(words: String): List<Issue> {
        fail()
        return found
    }

    override suspend fun searchKept(words: String): List<Issue> = found
    override fun known(ids: List<String>): Flow<Map<String, Issue>> = flowOf(emptyMap())
    override suspend fun create(draft: NewIssue): String {
        created += draft
        return "new"
    }
}

/** Projects, views and updates as they are put in, and what is kept at hand. */
internal class FakeModeration : ModerationRepository {
    val reports = mutableListOf<String>()
    val blockedNow = mutableListOf<String>()
    var failure: Failure? = null

    override suspend fun report(issueId: String, commentId: String?, reason: ReportReason, note: String) {
        failure?.let { throw TrackletException(it) }
        reports += "$issueId $commentId $reason $note"
    }

    override suspend fun blocked(): List<BlockedPerson> = blockedNow.map { BlockedPerson(it, it) }

    override suspend fun setBlocked(userId: String, blocked: Boolean) {
        failure?.let { throw TrackletException(it) }
        if (blocked) blockedNow += userId else blockedNow -= userId
    }
}

internal class FakeBrowse : BrowseRepository {
    override suspend fun createProject(project: NewProject): String = error("not used")
    override val projects = MutableStateFlow<List<ProjectInfo>?>(null)
    override val views = MutableStateFlow<List<SavedView>?>(null)
    val written = MutableStateFlow(mapOf<String, List<ProjectUpdate>>())
    override val favorites = MutableStateFlow(emptyList<Favorite>())
    override val pinned = MutableStateFlow<String?>(null)
    override val recent = MutableStateFlow(emptyList<Favorite>())

    override suspend fun viewed(target: Favorite) {
        recent.value = listOf(target) + recent.value.filterNot { it.id == target.id }
    }
    val refreshed = mutableListOf<String>()
    var failure: Failure? = null

    private fun ask(what: String) {
        refreshed += what
        failure?.let { throw TrackletException(it) }
    }

    override fun updates(projectId: String) = written.map { it[projectId] }

    override suspend fun refreshProjects(force: Boolean) = ask("projects")
    override suspend fun refreshViews(force: Boolean) = ask("views")
    val savedViews = mutableListOf<ViewDraft>()
    val deletedViews = mutableListOf<String>()

    override suspend fun saveView(view: ViewDraft) {
        ask("save view")
        savedViews += view
    }

    override suspend fun deleteView(viewId: String) {
        ask("delete view")
        deletedViews += viewId
    }
    override suspend fun refreshUpdates(projectId: String, force: Boolean) = ask("updates $projectId")

    override suspend fun refreshFavorites(force: Boolean) = Unit
    override suspend fun toggleFavorite(favorite: Favorite) {
        val had = favorites.value.any { it.id == favorite.id }
        favorites.value = if (had) {
            favorites.value.filterNot { it.id == favorite.id }
        } else {
            favorites.value + favorite
        }
    }

    override suspend fun pin(projectId: String?) {
        pinned.value = projectId
    }
}

internal class FakeSession : SessionRepository {
    override val state = MutableStateFlow<SessionState>(
        SessionState.SignedIn(Account("me", "Ada", "ada@demo.test"), WorkspaceRef("w", "Demo", "demo"))
    )

    override val updateRequired = MutableStateFlow(false)
    override val server = "https://server.test"

    override fun pending(): PendingSignIn? = null
    override suspend fun check() = error("not used")
    override suspend fun switchTo(workspace: String) = error("not used")
    override suspend fun restore() = error("not used")
    override suspend fun options(server: String): SignInOptions = error("not used")
    override suspend fun requestCode(server: String, email: String) = error("not used")
    override suspend fun verifyCode(server: String, email: String, code: String) = error("not used")
    override suspend fun linkOwner(server: String, token: String): String = error("not used")
    override suspend fun followLink(server: String, token: String) = error("not used")
    override fun forgetPending() = error("not used")
    override suspend fun devSignIn(server: String, email: String) = error("not used")
    override suspend fun signOut() = error("not used")
    override suspend fun forgetDeleted() = error("not used")
    override fun farewell(): String? = null
    override suspend fun expired() = error("not used")
}

internal class FakeActions : IssueActions {
    /** What was asked, as `verb arguments`. */
    val done = mutableListOf<String>()
    var plans = emptyList<Milestone>()
    var reminding: Reminder? = null
    var versions = emptyMap<String, DescriptionVersionDetail>()
    var failure: Failure? = null

    private fun say(what: String) {
        done += what
    }

    private fun ask() {
        failure?.let { throw TrackletException(it) }
    }

    override suspend fun archive(issueId: String, archived: Boolean) = say("archive $issueId $archived")
    override suspend fun trash(issueId: String, trashed: Boolean) = say("trash $issueId $trashed")
    override suspend fun relate(issueId: String, kind: RelationKind, other: IssueLink) =
        say("relate $issueId $kind ${other.id}")

    override suspend fun unrelate(issueId: String, relationId: String) = say("unrelate $issueId $relationId")
    override suspend fun remind(issueId: String, at: Long) = say("remind $issueId $at")
    override suspend fun forgetReminder(issueId: String, reminderId: String) = say("forget $issueId $reminderId")
    override suspend fun subscribe(issueId: String, subscribed: Boolean) = say("subscribe $issueId $subscribed")
    override suspend fun reminder(issueId: String): Reminder? {
        ask()
        return reminding
    }

    override suspend fun descriptionVersion(issueId: String, versionId: String): DescriptionVersionDetail {
        ask()
        return versions.getValue(versionId)
    }

    override suspend fun duplicate(issueId: String): String {
        ask()
        say("duplicate $issueId")
        return "copy"
    }

    override suspend fun place(issueId: String, others: List<String>, index: Int) {
        ask()
        say("place $issueId ${others.joinToString(",")} $index")
    }

    override suspend fun milestones(projectId: String): List<Milestone> {
        ask()
        return plans.filter { it.projectId == projectId }
    }
}

internal class FakeMedia : Media {
    var found: String? = "https://files.test/a"

    override suspend fun address(link: String): String? = found

    override suspend fun diagram(source: String): Diagram? = null

    override suspend fun preview(link: String): LinkPreview? = null

    override suspend fun thumbnail(previewId: String): ByteArray? = null
}

internal class FakeDrafts : Drafts {
    val kept = mutableMapOf<String, String>()

    override suspend fun keepFile(id: String, bytes: ByteArray) = error("not used")
    override suspend fun file(id: String): ByteArray = error("not used")
    override suspend fun dropFile(id: String) = error("not used")

    override suspend fun <T> read(name: String, shape: KSerializer<T>): T? =
        kept[name]?.let { Json.decodeFromString(shape, it) }

    override suspend fun <T> keep(name: String, shape: KSerializer<T>, draft: T?) {
        if (draft == null) kept.remove(name) else kept[name] = Json.encodeToString(shape, draft)
    }
}
