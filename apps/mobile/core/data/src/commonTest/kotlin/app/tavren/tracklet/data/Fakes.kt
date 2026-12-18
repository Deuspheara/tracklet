package app.tavren.tracklet.data

import app.tavren.tracklet.database.CachedList
import app.tavren.tracklet.database.Kept
import app.tavren.tracklet.database.LocalStore
import app.tavren.tracklet.database.LocalStores
import app.tavren.tracklet.database.refreshedOrder
import app.tavren.tracklet.model.Account
import app.tavren.tracklet.model.AccountPlan
import app.tavren.tracklet.model.AgentChat
import app.tavren.tracklet.model.AgentChats
import app.tavren.tracklet.model.AgentStart
import app.tavren.tracklet.model.AgentTurn
import app.tavren.tracklet.model.AvatarLook
import app.tavren.tracklet.model.BlockedPerson
import app.tavren.tracklet.model.CycleEdit
import app.tavren.tracklet.model.CycleSummary
import app.tavren.tracklet.model.Dashboard
import app.tavren.tracklet.model.DeletionAnswer
import app.tavren.tracklet.model.DeletionPreview
import app.tavren.tracklet.model.Description
import app.tavren.tracklet.model.Device
import app.tavren.tracklet.model.Diagram
import app.tavren.tracklet.model.Directory
import app.tavren.tracklet.model.Document
import app.tavren.tracklet.model.DocumentComment
import app.tavren.tracklet.model.DocumentVersion
import app.tavren.tracklet.model.Failure
import app.tavren.tracklet.model.Favorite
import app.tavren.tracklet.model.Grouping
import app.tavren.tracklet.model.Health
import app.tavren.tracklet.model.ImportColumn
import app.tavren.tracklet.model.ImportReport
import app.tavren.tracklet.model.Inbox
import app.tavren.tracklet.model.Initiative
import app.tavren.tracklet.model.InitiativeStatus
import app.tavren.tracklet.model.InsightBar
import app.tavren.tracklet.model.InsightMeasure
import app.tavren.tracklet.model.InsightSegment
import app.tavren.tracklet.model.Insights
import app.tavren.tracklet.model.Issue
import app.tavren.tracklet.model.IssueDetail
import app.tavren.tracklet.model.IssueEdit
import app.tavren.tracklet.model.IssueGroup
import app.tavren.tracklet.model.IssuePage
import app.tavren.tracklet.model.IssueQuery
import app.tavren.tracklet.model.Line
import app.tavren.tracklet.model.LinkPreview
import app.tavren.tracklet.model.LiveEvent
import app.tavren.tracklet.model.MailPrefs
import app.tavren.tracklet.model.Milestone
import app.tavren.tracklet.model.NewAttachment
import app.tavren.tracklet.model.NewCycle
import app.tavren.tracklet.model.NewInitiative
import app.tavren.tracklet.model.NewIssue
import app.tavren.tracklet.model.NewProject
import app.tavren.tracklet.model.PendingChange
import app.tavren.tracklet.model.PreviewKind
import app.tavren.tracklet.model.Priority
import app.tavren.tracklet.model.ProgressDay
import app.tavren.tracklet.model.ProjectDependency
import app.tavren.tracklet.model.ProjectInfo
import app.tavren.tracklet.model.ProjectStatus
import app.tavren.tracklet.model.ProjectUpdate
import app.tavren.tracklet.model.PushPlatform
import app.tavren.tracklet.model.PushPrefs
import app.tavren.tracklet.model.RelationKind
import app.tavren.tracklet.model.Reminder
import app.tavren.tracklet.model.ReportReason
import app.tavren.tracklet.model.RolledOver
import app.tavren.tracklet.model.SavedView
import app.tavren.tracklet.model.Session
import app.tavren.tracklet.model.Shortcuts
import app.tavren.tracklet.model.SignInOptions
import app.tavren.tracklet.model.StateKind
import app.tavren.tracklet.model.Team
import app.tavren.tracklet.model.TeamArchive
import app.tavren.tracklet.model.TrackletException
import app.tavren.tracklet.model.TrendUnit
import app.tavren.tracklet.model.TriageQueue
import app.tavren.tracklet.model.TriageVerdict
import app.tavren.tracklet.model.Vault
import app.tavren.tracklet.model.ViewDraft
import app.tavren.tracklet.model.WorkflowState
import app.tavren.tracklet.model.WorkspaceRef
import app.tavren.tracklet.model.applyTo
import app.tavren.tracklet.network.TrackletApi
import kotlinx.coroutines.CompletableDeferred
import kotlinx.coroutines.awaitCancellation
import kotlinx.coroutines.flow.Flow
import kotlinx.coroutines.flow.MutableStateFlow
import kotlinx.coroutines.flow.emitAll
import kotlinx.coroutines.flow.flow
import kotlinx.coroutines.flow.map
import kotlinx.coroutines.flow.update

internal fun issue(id: String, state: String = "todo", assignee: String? = "me") =
    Issue(id, "ENG-$id", "Issue $id", "team", state, Priority.None, assigneeId = assignee, creatorId = "me")

internal val names = Directory(
    "w",
    "Demo",
    "me",
    listOf(
        Team(
            "team",
            "ENG",
            "Engineering",
            listOf("me"),
            listOf(
                WorkflowState("todo", "Todo", StateKind.Todo),
                WorkflowState("doing", "In Progress", StateKind.Started)
            )
        )
    ),
    emptyList()
)

internal val signedIn = Session(Account("me", "Ada", "ada@demo.test"), listOf(WorkspaceRef("w", "Demo", "demo")))

internal class FakeVault : Vault {
    private val values = mutableMapOf<String, String>()

    override fun read(name: String) = values[name]

    override fun write(name: String, value: String?) {
        if (value == null) values.remove(name) else values[name] = value
    }
}

/** A store in memory, with the database's own rules for lists and pages. */
internal class FakeStore : LocalStore {
    private data class Held(
        val directory: Directory? = null,
        val lists: Map<String, CachedList> = emptyMap(),
        val issues: Map<String, Issue> = emptyMap(),
        val pages: Map<String, IssueDetail> = emptyMap(),
        val inbox: Inbox? = null,
        val answers: Map<String, String> = emptyMap(),
        val pending: List<PendingChange> = emptyList(),
        val keptAt: Map<String, Long> = emptyMap(),
        val cursor: Long? = null,
        val preferences: Map<String, String> = emptyMap()
    ) {
        fun named(name: String) = issues[name] ?: issues.values.firstOrNull { it.identifier == name }
    }

    private val held = MutableStateFlow(Held())
    val queue: List<PendingChange> get() = held.value.pending

    override fun directory() = held.map { it.directory }
    override fun list(key: String) = held.map { kept ->
        kept.lists[key]?.let { list -> list.copy(issues = list.issues.map { kept.issues.getValue(it.id) }) }
    }
    override fun issue(name: String) = held.map { it.named(name) }
    override fun detail(name: String) = held.map { kept ->
        val row = kept.named(name)
        kept.pages[row?.id ?: name]?.let { it.copy(issue = row ?: it.issue) }
    }
    override fun inbox() = held.map { it.inbox }
    override fun pending() = held.map { it.pending }
    override suspend fun keptAt(what: String) = held.value.keptAt[what]

    override suspend fun cursor() = held.value.cursor

    override suspend fun saveCursor(cursor: Long) = held.update { it.copy(cursor = cursor) }

    override suspend fun outdate(what: String) = held.update { kept ->
        val named = { name: String -> if (what.endsWith(':')) name.startsWith(what) else name == what }
        kept.copy(keptAt = kept.keptAt.mapValues { (name, at) -> if (named(name)) 0 else at })
    }

    override suspend fun unlist(issueId: String) = held.update { kept ->
        kept.copy(
            lists = kept.lists.mapValues { (_, list) ->
                list.copy(issues = list.issues.filterNot { it.id == issueId })
            }
        )
    }

    override suspend fun forget(issueIds: List<String>) = held.update {
        it.copy(
            issues = it.issues - issueIds.toSet(),
            pages = it.pages - issueIds.toSet(),
            keptAt = it.keptAt - issueIds.map(Kept::detail).toSet()
        )
    }

    override suspend fun saveDirectory(directory: Directory, at: Long) =
        held.update { it.copy(directory = directory, keptAt = it.keptAt + (Kept.DIRECTORY to at)) }

    override suspend fun saveList(key: String, page: IssuePage, first: Boolean, at: Long, keepRest: Boolean) =
        held.update { kept ->
            val before = kept.lists[key]
            val listed = page.issues.map { it.id }
            val (ids, cursor) = when {
                !first -> (before?.issues.orEmpty().map { it.id } + listed).distinct() to page.nextCursor

                keepRest && before != null ->
                    refreshedOrder(before.issues.map { it.id }, before.nextCursor, listed, page.nextCursor)

                else -> listed to page.nextCursor
            }
            val issues = kept.issues + page.issues.associateBy { it.id }
            val all = ids.map { issues.getValue(it) }
            kept.copy(
                lists = kept.lists + (key to CachedList(all, page.groups, page.total, cursor)),
                issues = issues,
                keptAt = kept.keptAt + (Kept.list(key) to at)
            )
        }

    val files = mutableMapOf<String, ByteArray>()

    override suspend fun keepFile(id: String, bytes: ByteArray) {
        files[id] = bytes
    }

    override suspend fun file(id: String) = files[id]

    override suspend fun dropFile(id: String) {
        files -= id
    }

    override fun preference(name: String) = held.map { it.preferences[name] }

    override suspend fun savePreference(name: String, value: String) =
        held.update { it.copy(preferences = it.preferences + (name to value)) }

    override suspend fun saveIssues(issues: List<Issue>) =
        held.update { it.copy(issues = it.issues + issues.associateBy { issue -> issue.id }) }

    override suspend fun saveDetail(detail: IssueDetail, at: Long) = held.update {
        it.copy(
            issues = it.issues + (detail.issue.id to detail.issue),
            pages = it.pages + (detail.issue.id to detail),
            keptAt = it.keptAt + (Kept.detail(detail.issue.id) to at)
        )
    }

    override fun answer(name: String) = held.map { it.answers[name] }

    override suspend fun saveAnswer(name: String, json: String, at: Long) =
        held.update { it.copy(answers = it.answers + (name to json), keptAt = it.keptAt + (name to at)) }

    override suspend fun saveInbox(inbox: Inbox, at: Long) =
        held.update { it.copy(inbox = inbox, keptAt = it.keptAt + (Kept.INBOX to at)) }

    override suspend fun search(words: String, limit: Int) =
        held.value.issues.values.filter { words.lowercase() in it.title.lowercase() }.take(limit)

    override suspend fun add(change: PendingChange) = held.update { it.copy(pending = it.pending + change) }

    override suspend fun remove(changeId: String) =
        held.update { kept -> kept.copy(pending = kept.pending.filterNot { it.id == changeId }) }

    override suspend fun close() = Unit
}

internal class FakeStores : LocalStores {
    val kept = mutableMapOf<String, FakeStore>()
    val deleted = mutableListOf<String>()

    /** Set, it keeps what is kept unreadable until completed, as a locked iPhone does. */
    var locked: CompletableDeferred<Unit>? = null

    override suspend fun awaitReadable() {
        locked?.await()
    }

    override fun open(name: String) = kept.getOrPut(name) { FakeStore() }

    override suspend fun delete(name: String) {
        kept.remove(name)
        deleted += name
    }
}

/**
 * A server that answers from what it is given. `failure` makes every request fail; `gate`, when
 * set, holds list requests until it is completed.
 */
internal class FakeApi : TrackletApi {
    var headings = emptyList<IssueGroup>()
    var bars = emptyList<InsightBar>()
    var segments = emptyList<InsightSegment>()
    var turns = emptyList<AgentTurn>()

    override suspend fun createProject(workspace: String, id: String, project: NewProject, key: String) =
        error("not used")
    override suspend fun createInitiative(
        workspace: String,
        id: String,
        initiative: NewInitiative,
        at: Long,
        key: String
    ) = error("not used")
    override suspend fun createCycle(workspace: String, id: String, cycle: NewCycle, key: String) = error("not used")
    override suspend fun updateCycle(workspace: String, cycleId: String, edit: CycleEdit, key: String) =
        error("not used")
    override suspend fun report(
        workspace: String,
        issueId: String,
        commentId: String?,
        reason: ReportReason,
        note: String,
        key: String
    ) = error("not used")
    override suspend fun blocks(workspace: String): List<BlockedPerson> = error("not used")
    override suspend fun setBlocked(workspace: String, userId: String, blocked: Boolean, key: String) =
        error("not used")
    var server = ""
    var failure: Failure? = null
    var directoryFailure: Failure? = null
    var gate: CompletableDeferred<Unit>? = null
    override var sessionSecret: String? = null
    override val updateRequired = MutableStateFlow(false)
    var workspaces = signedIn.workspaces
    var listed = listOf(issue("1"))

    /** Every request after signing in, as `verb what key`. */
    val asked = mutableListOf<String>()

    private fun answer(request: String) {
        asked += request
        failure?.let { throw TrackletException(it) }
    }

    override fun connect(server: String) {
        this.server = server.trim()
    }

    override fun resume(secret: String?) {
        sessionSecret = secret
    }

    override suspend fun verifyCode(email: String, code: String): Session {
        sessionSecret = "sess_1"
        return signedIn.copy(workspaces = workspaces)
    }

    override suspend fun session(): Session =
        failure?.let { throw TrackletException(it) } ?: signedIn.copy(workspaces = workspaces)

    /** The points the stream was asked from; `stream` is what each asking is answered with. */
    val listened = mutableListOf<Long?>()
    var stream: (Long?) -> Flow<LiveEvent> = { flow { awaitCancellation() } }

    override fun events(workspace: String, after: Long?): Flow<LiveEvent> = flow {
        listened += after
        failure?.let { throw TrackletException(it) }
        emitAll(stream(after))
    }

    override suspend fun directory(workspace: String): Directory =
        (directoryFailure ?: failure)?.let { throw TrackletException(it) } ?: names.copy(workspaceId = workspace)

    override suspend fun issues(workspace: String, query: IssueQuery, cursor: String?): IssuePage {
        answer("list ${query.key} ${cursor.orEmpty()}".trim())
        gate?.await()
        return IssuePage(listed, headings, listed.size, nextCursor = null)
    }

    override suspend fun cycles(workspace: String, team: String): List<CycleSummary> {
        answer("cycles $team")
        return emptyList()
    }

    override suspend fun startCycle(workspace: String, cycleId: String, today: Long, key: String) =
        answer("start cycle $cycleId $today")

    override suspend fun rollOverCycle(workspace: String, cycleId: String, key: String): RolledOver {
        answer("roll over cycle $cycleId")
        return RolledOver("next", "Cycle 2", 3)
    }
    override suspend fun dashboards(workspace: String): List<Dashboard> {
        answer("dashboards")
        return emptyList()
    }

    override suspend fun dashboardTiles(workspace: String, id: String): String? = "[]"

    override suspend fun setDashboardTiles(workspace: String, id: String, tiles: String, key: String) = Unit

    override suspend fun createDashboard(
        workspace: String,
        id: String,
        name: String,
        creatorId: String,
        at: Long,
        key: String
    ) = answer("create dashboard $name")

    override suspend fun renameDashboard(workspace: String, id: String, name: String, key: String) =
        answer("rename dashboard $id $name")

    override suspend fun deleteDashboard(workspace: String, id: String, key: String) = answer("delete dashboard $id")

    override suspend fun initiatives(workspace: String): List<Initiative> {
        answer("initiatives")
        return emptyList()
    }

    override suspend fun postInitiativeUpdate(
        workspace: String,
        initiativeId: String,
        authorId: String,
        health: Health,
        body: String,
        at: Long,
        key: String
    ) = answer("initiative update $initiativeId $health")

    override suspend fun setInitiativeStatus(
        workspace: String,
        initiativeId: String,
        status: InitiativeStatus,
        key: String
    ) = answer("initiative status $initiativeId $status")

    override suspend fun archiveInitiative(workspace: String, initiativeId: String, at: Long, key: String) =
        answer("archive initiative $initiativeId")

    override suspend fun insights(
        workspace: String,
        query: IssueQuery,
        measure: InsightMeasure,
        by: Grouping,
        segment: Grouping?
    ): Insights {
        answer("insights ${query.key} ${measure.wire} $by $segment")
        return Insights(listed.size, listed.size.toDouble(), bars, segments, TrendUnit.Week, emptyList())
    }

    override suspend fun issue(workspace: String, name: String): IssueDetail {
        answer("page $name")
        return IssueDetail(listed.first { it.id == name }, subscribed = name in followed)
    }

    override suspend fun createIssue(workspace: String, issue: NewIssue, key: String): Issue {
        answer("create ${issue.title} $key")
        return issue(issue.id).copy(title = issue.title).also { listed = listed + it }
    }

    override suspend fun editIssue(workspace: String, issueId: String, edit: IssueEdit, key: String): Issue {
        answer("edit $issueId $key")
        val changed = edit.applyTo(listed.first { it.id == issueId })
        listed = listed.map { if (it.id == issueId) changed else it }
        return changed
    }

    override suspend fun addComment(
        workspace: String,
        issueId: String,
        commentId: String,
        lines: List<Line>,
        parentId: String?,
        key: String
    ): IssueDetail {
        answer("comment $issueId $key")
        return IssueDetail(listed.first { it.id == issueId })
    }

    override suspend fun requestCode(email: String) = Unit

    override suspend fun editComment(
        workspace: String,
        issueId: String,
        commentId: String,
        lines: List<Line>,
        key: String
    ): IssueDetail {
        answer("edit-comment $commentId")
        return IssueDetail(listed.first { it.id == issueId })
    }

    override suspend fun deleteComment(
        workspace: String,
        issueId: String,
        commentId: String,
        key: String
    ): IssueDetail {
        answer("delete-comment $commentId")
        return IssueDetail(listed.first { it.id == issueId })
    }

    override suspend fun saveDescription(
        workspace: String,
        issueId: String,
        lines: List<Line>,
        base: String,
        key: String
    ): Description {
        answer("describe $issueId $base")
        return Description(lines, "$base+1")
    }
    override suspend fun signOut() = answer("sign out")
    override suspend fun devices(): List<Device> = error("not used")
    override suspend fun setArchived(workspace: String, issueId: String, archived: Boolean, key: String) {
        answer("archive $issueId $archived")
    }

    override suspend fun setTrashed(workspace: String, issueId: String, trashed: Boolean, key: String): IssueDetail {
        answer("trash $issueId $trashed")
        return IssueDetail(listed.first { it.id == issueId }, deleted = trashed)
    }

    override suspend fun duplicate(workspace: String, issueId: String, key: String): Issue = error("not used")
    override suspend fun rankIssue(workspace: String, issueId: String, others: List<String>, index: Int, key: String) =
        answer("rank $issueId")
    override suspend fun relate(
        workspace: String,
        issueId: String,
        kind: RelationKind,
        otherId: String,
        key: String
    ): IssueDetail {
        answer("relate $issueId $kind $otherId")
        return IssueDetail(listed.first { it.id == issueId })
    }

    override suspend fun unrelate(workspace: String, issueId: String, relationId: String, key: String): IssueDetail {
        answer("unrelate $issueId $relationId")
        return IssueDetail(listed.first { it.id == issueId })
    }

    var plans: List<Milestone> = emptyList()

    override suspend fun allMilestones(workspace: String): List<Milestone> = plans

    override suspend fun cycleProgress(workspace: String, cycleId: String): List<ProgressDay> = emptyList()

    override suspend fun milestones(workspace: String, projectId: String): List<Milestone> {
        answer("milestones $projectId")
        return plans
    }

    override suspend fun setMilestone(workspace: String, issueId: String, milestoneId: String?, key: String) {
        answer("milestone $issueId $milestoneId")
    }

    override suspend fun reminder(workspace: String, issueId: String): Reminder? = null
    override suspend fun descriptionVersion(workspace: String, issueId: String, versionId: String) = error("not used")
    override suspend fun setReminder(workspace: String, userId: String, issueId: String, at: Long, key: String) {
        answer("remind $issueId $at")
    }

    override suspend fun forgetReminder(workspace: String, reminderId: String, key: String) {
        answer("forget $reminderId")
    }

    /** The issues you chose to follow. */
    var followed = emptySet<String>()

    override suspend fun setSubscription(
        workspace: String,
        userId: String,
        issueId: String,
        subscribed: Boolean,
        at: Long,
        key: String
    ) {
        answer("subscribe $issueId $subscribed")
        followed = if (subscribed) followed + issueId else followed - issueId
    }

    override suspend fun attachmentLink(workspace: String, attachmentId: String): String {
        answer("attachment $attachmentId")
        return "http://files.test/$attachmentId"
    }

    /** What each attaching sent. */
    val uploaded = mutableListOf<Pair<NewAttachment, ByteArray>>()

    override suspend fun attach(workspace: String, file: NewAttachment, bytes: ByteArray, key: String) {
        answer("attach ${file.issueId} ${file.filename}")
        uploaded += file to bytes
    }

    override suspend fun diagram(source: String): Diagram {
        answer("diagram")
        return Diagram(1f, 1f, emptyList(), emptyList())
    }

    override suspend fun linkPreview(workspace: String, link: String): LinkPreview? {
        answer("preview $link")
        return if ("none" in link) null else LinkPreview("p", "loom", "Loom", PreviewKind.Video, "Demo", null, true)
    }

    override suspend fun linkPreviewThumbnail(workspace: String, previewId: String): ByteArray {
        answer("thumbnail $previewId")
        return byteArrayOf(7)
    }
    override suspend fun signOutDevice(id: String) = error("not used")
    override suspend fun accountPlan(): AccountPlan? = error("not used")

    override suspend fun accountDeletion(): DeletionPreview = error("not used")
    override suspend fun requestDeletionCode() = error("not used")
    override suspend fun deleteAccount(code: String, workspaces: List<String>): DeletionAnswer = error("not used")
    override suspend fun signInOptions(): SignInOptions = error("not used")
    override suspend fun linkOwner(token: String): String = error("not used")
    override suspend fun followLink(token: String): Session = error("not used")
    override suspend fun devSignIn(email: String): Session = error("not used")
    override suspend fun toggleReaction(
        workspace: String,
        issueId: String,
        emoji: String,
        commentId: String?,
        key: String
    ): IssueDetail = error("not used")
    var inbox = Inbox()
    var platforms = listOf(PushPlatform.Android)

    override suspend fun pushPlatforms(): List<PushPlatform> {
        answer("push")
        return platforms
    }

    override suspend fun registerPush(platform: PushPlatform, token: String, sandbox: Boolean) =
        answer("register $token $sandbox")

    override suspend fun pushPrefs(workspace: String): PushPrefs = error("not used")
    override suspend fun setPushPrefs(workspace: String, prefs: PushPrefs) = error("not used")
    var shortcuts = Shortcuts()

    override suspend fun shortcuts(workspace: String, userId: String): Shortcuts {
        answer("shortcuts")
        return shortcuts
    }

    override suspend fun setFavorite(
        workspace: String,
        userId: String,
        favorite: Favorite,
        kept: Boolean,
        key: String
    ) {
        answer("set-favorite ${favorite.id} $kept")
        shortcuts = shortcuts.keeping(favorite, kept)
    }

    override suspend fun setBarProject(workspace: String, userId: String, projectId: String?, key: String) {
        answer("set-bar $projectId")
        shortcuts = shortcuts.copy(bar = projectId)
    }

    var mail = MailPrefs()

    override suspend fun mailPrefs(workspace: String, userId: String): MailPrefs {
        answer("mail")
        return mail
    }

    override suspend fun setMailPrefs(workspace: String, userId: String, prefs: MailPrefs, key: String) {
        answer("set-mail ${prefs.enabled} ${prefs.kinds}")
        mail = prefs
    }
    var projects = listOf<ProjectInfo>()

    override suspend fun projects(workspace: String): List<ProjectInfo> {
        answer("projects")
        return projects
    }

    override suspend fun views(workspace: String): List<SavedView> {
        answer("views")
        return emptyList()
    }

    override suspend fun saveView(workspace: String, userId: String, view: ViewDraft, key: String) {
        answer("save view ${view.name}")
    }

    override suspend fun deleteView(workspace: String, viewId: String, key: String) {
        answer("delete view $viewId")
    }

    override suspend fun documents(workspace: String): List<Document> {
        answer("documents")
        return emptyList()
    }

    override suspend fun createDocument(
        workspace: String,
        id: String,
        teamId: String?,
        creatorId: String,
        at: Long,
        key: String
    ) {
        answer("create document $id")
    }

    override suspend fun saveDocument(
        workspace: String,
        id: String,
        title: String?,
        lines: List<Line>?,
        base: String,
        key: String
    ) {
        answer("save document $id")
    }

    override suspend fun documentComments(workspace: String, documentId: String): List<DocumentComment> {
        answer("document comments $documentId")
        return emptyList()
    }

    override suspend fun addDocumentComment(
        workspace: String,
        document: Document,
        comment: DocumentComment,
        key: String
    ) {
        answer("comment on document ${document.id}")
    }

    override suspend fun resolveDocumentComment(workspace: String, id: String, at: Long?, key: String) {
        answer("resolve $id")
    }

    override suspend fun documentVersions(workspace: String, documentId: String): List<DocumentVersion> {
        answer("document versions $documentId")
        return emptyList()
    }

    override suspend fun archiveDocument(workspace: String, id: String, at: Long, key: String) {
        answer("archive document $id")
    }

    override suspend fun setProjectDates(
        workspace: String,
        projectId: String,
        startOn: Long?,
        targetOn: Long?,
        key: String
    ) {
        answer("dates $projectId $startOn $targetOn")
    }

    override suspend fun setProjectStatus(workspace: String, projectId: String, status: ProjectStatus, key: String) {
        answer("status $projectId $status")
    }

    override suspend fun setProjectLead(workspace: String, projectId: String, leadId: String?, key: String) {
        answer("lead $projectId $leadId")
    }

    override suspend fun postProjectUpdate(
        workspace: String,
        projectId: String,
        authorId: String,
        health: Health,
        body: String,
        at: Long,
        key: String
    ) {
        answer("update $projectId $authorId $health $body $at")
    }

    override suspend fun agentChats(workspace: String): AgentChats {
        answer("agent chats")
        return AgentChats(emptyList())
    }

    override suspend fun agentChat(workspace: String, chatId: String): AgentChat {
        answer("agent chat $chatId")
        return AgentChat(chatId, turns)
    }

    override suspend fun askAgent(workspace: String, prompt: String, chatId: String?, key: String): AgentStart {
        answer("ask agent $prompt")
        return AgentStart("run", chatId ?: "run")
    }

    override suspend fun importIssues(
        workspace: String,
        team: String,
        csv: String,
        columns: List<ImportColumn?>?,
        dryRun: Boolean,
        key: String
    ): ImportReport {
        answer("import $team")
        return ImportReport(emptyList(), emptyList(), 0, 0, emptyList(), emptyList(), emptyList(), emptyList())
    }

    override suspend fun triageQueue(workspace: String, team: String, snoozed: Boolean): TriageQueue {
        answer("triage $team")
        return TriageQueue(false, false, 0, emptyList())
    }

    override suspend fun decideTriage(workspace: String, issueId: String, verdict: TriageVerdict, key: String) {
        answer("decide triage $issueId")
    }

    override suspend fun teamArchive(workspace: String, team: String): TeamArchive {
        answer("archive $team")
        return TeamArchive(0, emptyList(), emptyList(), emptyList(), emptyList())
    }

    override suspend fun decideAgentApproval(
        workspace: String,
        approvalId: String,
        approve: Boolean,
        batch: Int?,
        key: String
    ): Boolean {
        answer("decide $approvalId $approve")
        return false
    }

    override suspend fun undoAgentCall(workspace: String, callId: String, key: String) {
        answer("undo $callId")
    }

    override suspend fun stopAgent(workspace: String, runId: String, key: String) {
        answer("stop agent $runId")
    }

    override suspend fun projectUpdates(workspace: String, projectId: String): List<ProjectUpdate> {
        answer("updates $projectId")
        return emptyList()
    }

    override suspend fun projectDependencies(workspace: String): List<ProjectDependency> {
        answer("dependencies")
        return emptyList()
    }

    private fun told(request: String): Inbox {
        answer(request)
        return inbox
    }

    override suspend fun inbox(workspace: String): Inbox = told("inbox")

    override suspend fun readNotice(workspace: String, noticeId: String, read: Boolean, key: String): Inbox =
        told("read $noticeId $read")

    override suspend fun archiveNotice(workspace: String, noticeId: String, key: String): Inbox =
        told("archive $noticeId")

    override suspend fun snoozeNotice(workspace: String, noticeId: String, until: Long?, key: String): Inbox =
        told("snooze $noticeId $until")

    override suspend fun readAllNotices(workspace: String, through: Long, key: String): Inbox =
        told("read-all $through")

    override suspend fun restoreNotice(workspace: String, userId: String, noticeId: String, key: String) =
        answer("restore $noticeId")

    override suspend fun setAvatar(workspace: String, userId: String, look: AvatarLook?, key: String) =
        answer("avatar ${look?.character}/${look?.face}")

    override suspend fun setPersonColor(workspace: String, userId: String, color: String, key: String) =
        answer("person-color $color")

    override suspend fun setProjectIcon(workspace: String, projectId: String, icon: String?, key: String) =
        answer("project-icon $projectId $icon")

    override suspend fun setProjectColor(workspace: String, projectId: String, color: String, key: String) =
        answer("project-color $projectId $color")
}
