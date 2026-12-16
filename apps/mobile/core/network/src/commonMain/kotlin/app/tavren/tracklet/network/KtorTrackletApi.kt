package app.tavren.tracklet.network

import app.tavren.tracklet.model.AccountPlan
import app.tavren.tracklet.model.AgentChat
import app.tavren.tracklet.model.AgentChats
import app.tavren.tracklet.model.AgentStart
import app.tavren.tracklet.model.AppInfo
import app.tavren.tracklet.model.AvatarLook
import app.tavren.tracklet.model.BlockedPerson
import app.tavren.tracklet.model.CycleEdit
import app.tavren.tracklet.model.CycleSummary
import app.tavren.tracklet.model.Dashboard
import app.tavren.tracklet.model.DeletionAnswer
import app.tavren.tracklet.model.DeletionPreview
import app.tavren.tracklet.model.Description
import app.tavren.tracklet.model.DescriptionVersionDetail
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
import app.tavren.tracklet.model.InsightMeasure
import app.tavren.tracklet.model.Insights
import app.tavren.tracklet.model.Issue
import app.tavren.tracklet.model.IssueDetail
import app.tavren.tracklet.model.IssueEdit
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
import app.tavren.tracklet.model.RestoreQuestion
import app.tavren.tracklet.model.RolledOver
import app.tavren.tracklet.model.SavedView
import app.tavren.tracklet.model.Session
import app.tavren.tracklet.model.Shortcuts
import app.tavren.tracklet.model.SignInOptions
import app.tavren.tracklet.model.TeamArchive
import app.tavren.tracklet.model.TrackletException
import app.tavren.tracklet.model.TriageQueue
import app.tavren.tracklet.model.TriageVerdict
import app.tavren.tracklet.model.ViewDraft
import app.tavren.tracklet.model.deviceLanguages
import io.ktor.client.HttpClient
import io.ktor.client.HttpClientConfig
import io.ktor.client.call.body
import io.ktor.client.engine.HttpClientEngine
import io.ktor.client.plugins.HttpRequestRetry
import io.ktor.client.plugins.HttpRequestTimeoutException
import io.ktor.client.plugins.HttpTimeout
import io.ktor.client.plugins.HttpTimeoutConfig
import io.ktor.client.plugins.compression.ContentEncoding
import io.ktor.client.plugins.contentnegotiation.ContentNegotiation
import io.ktor.client.plugins.defaultRequest
import io.ktor.client.plugins.timeout
import io.ktor.client.request.HttpRequestBuilder
import io.ktor.client.request.delete
import io.ktor.client.request.get
import io.ktor.client.request.header
import io.ktor.client.request.parameter
import io.ktor.client.request.patch
import io.ktor.client.request.post
import io.ktor.client.request.prepareGet
import io.ktor.client.request.put
import io.ktor.client.request.setBody
import io.ktor.client.statement.HttpResponse
import io.ktor.client.statement.bodyAsBytes
import io.ktor.client.statement.bodyAsChannel
import io.ktor.http.ContentType
import io.ktor.http.HttpHeaders
import io.ktor.http.HttpMethod
import io.ktor.http.HttpStatusCode
import io.ktor.http.contentType
import io.ktor.http.isSuccess
import io.ktor.http.setCookie
import io.ktor.serialization.kotlinx.json.json
import io.ktor.utils.io.readUTF8Line
import kotlinx.coroutines.CancellationException
import kotlinx.coroutines.flow.Flow
import kotlinx.coroutines.flow.MutableStateFlow
import kotlinx.coroutines.flow.asStateFlow
import kotlinx.coroutines.flow.channelFlow
import kotlinx.serialization.json.Json
import kotlinx.serialization.json.JsonArray
import kotlinx.serialization.json.JsonNull
import kotlinx.serialization.json.JsonObject
import kotlinx.serialization.json.JsonObjectBuilder
import kotlinx.serialization.json.JsonPrimitive
import kotlinx.serialization.json.buildJsonObject
import kotlinx.serialization.json.contentOrNull
import kotlinx.serialization.json.jsonObject
import kotlinx.serialization.json.put

/** Marks requests as the app's own; the server refuses writes without it. */
private const val APP_HEADER = "x-tracklet-web"

private const val COOKIE = "tl_session"

/** How a session the server made for an installed app begins; it is sent as a bearer token. */
private const val TOKEN_PREFIX = "app_"

private const val CLIENT_HEADER = "x-tracklet-client"

private const val LAST_EVENT_HEADER = "Last-Event-ID"

/** Three of the server's keep-alives, which come every 15 seconds. */
private const val STREAM_SILENCE_MILLIS = 45_000L

private val REDIRECTS = 300..399

private const val READ_RETRIES = 2

private const val FIRST_RETRY_MILLIS = 300L

private const val LONGEST_RETRY_MILLIS = 2_000L

/** Answers of a server being restarted or briefly overloaded. */
private val passing =
    setOf(HttpStatusCode.BadGateway, HttpStatusCode.ServiceUnavailable, HttpStatusCode.GatewayTimeout)

private const val KEY_HEADER = "Idempotency-Key"

/** What the server answers when it no longer knows a session; its own test holds the words. */
private const val SESSION_GONE = "invalid or missing token"

/** What the server says of an error it does not explain. */
private const val BARE_SERVER_ERROR = "internal error"

/**
 * [TrackletApi] over Ktor. The session is held here and nowhere else, so that the app decides where
 * it is kept: a token of its own, or the browser app's cookie from a server that has no tokens yet.
 *
 * `engine` is the platform's when absent. `system` is the platform's name as the server knows it.
 */
@Suppress("LargeClass")
class KtorTrackletApi(
    private val info: AppInfo,
    private val engine: HttpClientEngine? = null,
    private val system: String = appName
) : TrackletApi {
    private var server = ""
    private var client = newClient()

    /** For addresses that carry their own permission: no session, and as long as a file takes. */
    private val storage: HttpClient by lazy {
        val config: HttpClientConfig<*>.() -> Unit = {
            expectSuccess = false
            followRedirects = false
            install(HttpTimeout) {
                connectTimeoutMillis = 10_000
                socketTimeoutMillis = STREAM_SILENCE_MILLIS
            }
        }
        engine?.let { HttpClient(it, config) } ?: platformClient(config)
    }
    override var sessionSecret: String? = null
        private set
    private val outdated = MutableStateFlow(false)
    override val updateRequired = outdated.asStateFlow()

    override fun connect(server: String) {
        val normalized = server.trim().trimEnd('/')
        if (normalized == this.server) return
        client.close()
        client = newClient()
        sessionSecret = null
        outdated.value = false
        this.server = normalized
    }

    override fun resume(secret: String?) {
        sessionSecret = secret
    }

    override suspend fun signInOptions(): SignInOptions = call {
        get(url("auth/options"))
    }.read<AuthOptionsAnswer>().let { SignInOptions(it.devSignIn, it.digitCodes) }

    override suspend fun requestCode(email: String) {
        call { post(url("auth/email")) { json(CodeMailBody(email, system)) } }
    }

    override suspend fun verifyCode(email: String, code: String): Session = signIn {
        post(url("auth/verify")) { json(CodeBody(email, code, info.device)) }
    }

    override suspend fun linkOwner(token: String): String = call {
        post(url("auth/peek")) { json(LinkBody(token)) }
    }.read<LinkOwnerAnswer>().email

    override suspend fun followLink(token: String): Session = signIn {
        post(url("auth/link")) { json(LinkBody(token, info.device)) }
    }

    override suspend fun session(): Session = call {
        get(url("session"))
    }.read<SessionAnswer>().toModel()

    override suspend fun restoreKeyQuestion(): RestoreQuestion =
        call { post(url("restore-keys/options")) }.read<QuestionAnswer>().toModel()

    override suspend fun addRestoreKey(question: String, answer: String) {
        call { post(url("restore-keys")) { json(NewRestoreKeyBody(question, answer.asObject())) } }
    }

    override suspend fun restoreQuestion(): RestoreQuestion =
        call { post(url("auth/restore/options")) }.read<QuestionAnswer>().toModel()

    override suspend fun restoreSignIn(question: String, answer: String): Session = signIn {
        post(url("auth/restore/verify")) { json(RestoreBody(question, answer.asObject(), info.device)) }
    }

    private fun String.asObject(): JsonObject = Json.parseToJsonElement(this).jsonObject

    override suspend fun devSignIn(email: String): Session = signIn {
        post(url("auth/dev")) { json(EmailBody(email, info.device)) }
    }

    override suspend fun signOut() {
        call { post(url("auth/sign-out")) }
        sessionSecret = null
    }

    override suspend fun devices(): List<Device> = call {
        get(url("devices"))
    }.read<List<DeviceDto>>().map { it.toModel() }

    override suspend fun signOutDevice(id: String) {
        call { delete(url("devices/$id")) }
    }

    override suspend fun accountPlan(): AccountPlan? = call {
        get(root("me/billing"))
    }.read<AccountPlanDto>().toModel()

    override suspend fun accountDeletion(): DeletionPreview = call {
        get(url("account/deletion"))
    }.read<DeletionPreviewDto>().toModel()

    override suspend fun requestDeletionCode() {
        call { post(url("account/deletion/code")) }
    }

    override suspend fun deleteAccount(code: String, workspaces: List<String>): DeletionAnswer {
        val response = reaching {
            client.post(url("account/deletion")) { json(DeleteAccountBody(code.trim(), workspaces)) }
        }
        heard(response)
        if (response.status == HttpStatusCode.Conflict) {
            val refused = response.read<DeletionRefusedAnswer>()
            return DeletionAnswer.Refused(refused.refusal(), refused.preview.toModel())
        }
        if (response.status == HttpStatusCode.InternalServerError) {
            throw TrackletException(deletionFailure(response))
        }
        if (!response.status.isSuccess()) throw TrackletException(failureOf(response))
        // The server has ended every session of the account, this one too.
        sessionSecret = null
        return DeletionAnswer.Deleted
    }

    override fun events(workspace: String, after: Long?): Flow<LiveEvent> = channelFlow {
        reaching {
            client.prepareGet(url("workspaces/$workspace/events")) {
                header(HttpHeaders.Accept, ContentType.Text.EventStream)
                after?.let { header(LAST_EVENT_HEADER, it) }
                // Open for as long as it is wanted; a stream gone silent is a lost one.
                timeout {
                    requestTimeoutMillis = HttpTimeoutConfig.INFINITE_TIMEOUT_MS
                    socketTimeoutMillis = STREAM_SILENCE_MILLIS
                }
            }.execute { response ->
                heard(response)
                if (!response.status.isSuccess()) throw TrackletException(failureOf(response))
                val lines = EventLines()
                val body = response.bodyAsChannel()
                while (true) {
                    val line = body.readUTF8Line() ?: break
                    lines.read(line)?.let { send(it) }
                }
            }
        }
    }

    override suspend fun directory(workspace: String): Directory = call {
        get(url("workspaces/$workspace/directory"))
    }.read<DirectoryAnswer>().toModel()

    override suspend fun report(
        workspace: String,
        issueId: String,
        commentId: String?,
        reason: ReportReason,
        note: String,
        key: String
    ) {
        val body = buildJsonObject {
            put("issue_id", issueId)
            commentId?.let { put("comment_id", it) }
            put("reason", reason.name.lowercase())
            if (note.isNotBlank()) put("note", note.trim())
        }
        call { post(url("workspaces/$workspace/reports")) { write(key, body) } }
    }

    override suspend fun blocks(workspace: String): List<BlockedPerson> = call {
        get(url("workspaces/$workspace/blocks"))
    }.read<List<BlockedDto>>().map { BlockedPerson(it.userId, it.name) }

    override suspend fun setBlocked(workspace: String, userId: String, blocked: Boolean, key: String) {
        val address = "workspaces/$workspace/blocks/$userId"
        call {
            if (blocked) {
                put(url(address)) { header(KEY_HEADER, key) }
            } else {
                delete(url(address)) { header(KEY_HEADER, key) }
            }
        }
    }

    override suspend fun issues(workspace: String, query: IssueQuery, cursor: String?): IssuePage = call {
        get(url("workspaces/$workspace/issues")) {
            asking(query)
            parameter("cursor", cursor)
        }
    }.read<IssuePageAnswer>().toModel()

    override suspend fun cycles(workspace: String, team: String): List<CycleSummary> = call {
        get(url("workspaces/$workspace/cycles")) { parameter("team", team) }
    }.read<List<CycleSummaryDto>>().map { it.toModel() }

    override suspend fun createProject(workspace: String, id: String, project: NewProject, key: String) {
        records(
            workspace,
            key,
            rowWrite("insert", "project", id) {
                put("name", project.name)
                put("summary", project.summary)
                put("state", project.status.stored())
                put("lead_id", project.leadId)
                put("start_date", project.startsOn)
                put("target_date", project.targetOn)
                put("color", project.color)
            }
        )
    }

    override suspend fun createInitiative(
        workspace: String,
        id: String,
        initiative: NewInitiative,
        at: Long,
        key: String
    ) {
        records(
            workspace,
            key,
            rowWrite("insert", "initiative", id) {
                put("name", initiative.name)
                put("summary", initiative.summary)
                put("status", initiative.status.ordinal)
                put("owner_id", initiative.ownerId)
                put("target_date", initiative.targetOn)
                put("color", initiative.color)
                put("created_at", at)
            }
        )
    }

    override suspend fun createCycle(workspace: String, id: String, cycle: NewCycle, key: String) {
        val row = Triple<String, String?, JsonObjectBuilder.() -> Unit>("cycle", id) {
            put("team_id", cycle.teamId)
            put("number", cycle.number)
            put("name", cycle.name)
            put("starts_at", cycle.startsOn)
            put("ends_at", cycle.endsOn)
        }
        val note = Triple<String, String?, JsonObjectBuilder.() -> Unit>("cycle_note", null) {
            put("team_id", cycle.teamId)
            put("cycle_id", id)
            put("description", cycle.description)
        }
        records(workspace, key, if (cycle.description.isEmpty()) insertRows(row) else insertRows(row, note))
    }

    override suspend fun updateCycle(workspace: String, cycleId: String, edit: CycleEdit, key: String) {
        val cycle = rowWrite("update", "cycle", cycleId) {
            put("name", edit.name)
            put("starts_at", edit.startsOn)
            put("ends_at", edit.endsOn)
        }
        val note = edit.description?.let {
            rowWrite("put", "cycle_note") {
                put("cycle_id", cycleId)
                put("description", it)
            }
        }
        records(workspace, key, together(listOfNotNull(cycle, note)))
    }

    /** The server's number for a project's state. */
    private fun ProjectStatus.stored() = when (this) {
        ProjectStatus.Planned -> 0
        ProjectStatus.InProgress -> 1
        ProjectStatus.Completed -> 2
        ProjectStatus.Canceled -> 3
        ProjectStatus.Backlog -> 4
    }

    override suspend fun startCycle(workspace: String, cycleId: String, today: Long, key: String) {
        call { post(url("workspaces/$workspace/cycles/$cycleId/start")) { write(key, CycleStartBody(today)) } }
    }

    override suspend fun rollOverCycle(workspace: String, cycleId: String, key: String): RolledOver = call {
        post(url("workspaces/$workspace/cycles/$cycleId/rollover")) { header(KEY_HEADER, key) }
    }.read<RolledOverAnswer>().toModel()
    override suspend fun dashboards(workspace: String): List<Dashboard> = call {
        get(url("workspaces/$workspace/records/dashboard"))
    }.read<RecordsAnswer>().toDashboards()

    override suspend fun dashboardTiles(workspace: String, id: String): String? = call {
        get(url("workspaces/$workspace/records/dashboard"))
    }.read<RecordsAnswer>().tilesOf(id)

    override suspend fun setDashboardTiles(workspace: String, id: String, tiles: String, key: String) {
        records(workspace, key, rowWrite("update", "dashboard", id) { put("tiles", tiles) })
    }

    override suspend fun createDashboard(
        workspace: String,
        id: String,
        name: String,
        creatorId: String,
        at: Long,
        key: String
    ) {
        records(
            workspace,
            key,
            rowWrite("insert", "dashboard", id) {
                put("name", name)
                put("tiles", DEFAULT_TILES)
                put("creator_id", creatorId)
                put("created_at", at)
            }
        )
    }

    override suspend fun renameDashboard(workspace: String, id: String, name: String, key: String) {
        records(workspace, key, rowWrite("update", "dashboard", id) { put("name", name) })
    }

    override suspend fun deleteDashboard(workspace: String, id: String, key: String) {
        records(workspace, key, rowWrite("delete", "dashboard", id))
    }

    override suspend fun initiatives(workspace: String): List<Initiative> = call {
        get(url("workspaces/$workspace/records")) { parameter("of", INITIATIVE_LISTINGS) }
    }.read<ManyRecordsAnswer>().toInitiatives()

    override suspend fun postInitiativeUpdate(
        workspace: String,
        initiativeId: String,
        authorId: String,
        health: Health,
        body: String,
        at: Long,
        key: String
    ) {
        records(
            workspace,
            key,
            rowWrite("insert", "initiative_update", fields = {
                put("initiative_id", initiativeId)
                put("author_id", authorId)
                put("health", health.number())
                put("body", body)
                put("created_at", at)
            })
        )
    }

    override suspend fun setInitiativeStatus(
        workspace: String,
        initiativeId: String,
        status: InitiativeStatus,
        key: String
    ) {
        records(workspace, key, rowWrite("update", "initiative", initiativeId) { put("status", status.ordinal) })
    }

    override suspend fun archiveInitiative(workspace: String, initiativeId: String, at: Long, key: String) {
        records(workspace, key, rowWrite("update", "initiative", initiativeId) { put("archived_at", at) })
    }

    override suspend fun insights(
        workspace: String,
        query: IssueQuery,
        measure: InsightMeasure,
        by: Grouping,
        segment: Grouping?
    ): Insights = call {
        get(url("workspaces/$workspace/insights")) {
            asking(query)
            // The figures are about the issues the list holds, whatever it is on the page.
            if (query.saved == null) parameter("today", today())
            parameter("measure", measure.wire)
            parameter("by", by.name)
            parameter("segment", segment?.name)
        }
    }.read<InsightsAnswer>().toModel()

    /** What `query` asks of the server, which is the same of a list and of its figures. */
    private fun HttpRequestBuilder.asking(query: IssueQuery) {
        parameter("assignee", query.assignee)
        parameter("creator", query.creator)
        if (query.subscribed) parameter("subscribed", true)
        parameter("team", query.team)
        parameter("project", query.project)
        parameter("q", query.text)
        parameter("display", query.view.parameter())
        // A saved view says itself what it lists; some of what it says is about today.
        val saved = query.saved
        parameter("filter", saved?.json ?: query.filter.parameter(query.cycle))
        if (saved != null) parameter("today", today())
    }

    override suspend fun issue(workspace: String, name: String): IssueDetail = call {
        get(url("workspaces/$workspace/issues/$name"))
    }.read<IssueDetailAnswer>().toModel()

    override suspend fun createIssue(workspace: String, issue: NewIssue, key: String): Issue = call {
        post(url("workspaces/$workspace/issues")) { write(key, issue.toBody()) }
    }.read<IssueDto>().toModel()

    override suspend fun editIssue(workspace: String, issueId: String, edit: IssueEdit, key: String): Issue = call {
        patch(url("workspaces/$workspace/issues/$issueId")) { write(key, edit.toBody()) }
    }.read<IssueDto>().toModel()

    override suspend fun addComment(
        workspace: String,
        issueId: String,
        commentId: String,
        lines: List<Line>,
        parentId: String?,
        key: String
    ): IssueDetail = call {
        post(url("workspaces/$workspace/issues/$issueId/comments")) {
            write(key, NewCommentBody(commentId, lines.map { it.toDto() }, parentId))
        }
    }.read<IssueDetailAnswer>().toModel()

    override suspend fun editComment(
        workspace: String,
        issueId: String,
        commentId: String,
        lines: List<Line>,
        key: String
    ): IssueDetail = call {
        put(url("workspaces/$workspace/issues/$issueId/comments/$commentId")) {
            write(key, CommentEditBody(lines.map { it.toDto() }))
        }
    }.read<IssueDetailAnswer>().toModel()

    override suspend fun deleteComment(
        workspace: String,
        issueId: String,
        commentId: String,
        key: String
    ): IssueDetail = call {
        delete(url("workspaces/$workspace/issues/$issueId/comments/$commentId")) { header(KEY_HEADER, key) }
    }.read<IssueDetailAnswer>().toModel()

    override suspend fun saveDescription(
        workspace: String,
        issueId: String,
        lines: List<Line>,
        base: String,
        key: String
    ): Description {
        val response = reaching {
            client.put(url("workspaces/$workspace/issues/$issueId/description")) {
                write(key, DescriptionBody(lines.map { it.toDto() }, base))
            }
        }
        heard(response)
        if (response.status == HttpStatusCode.Conflict) {
            val current = response.read<ConflictAnswer>().current.toModel()
            throw TrackletException(Failure.Conflict(current))
        }
        if (!response.status.isSuccess()) throw TrackletException(failureOf(response))
        return response.read<DescriptionDto>().toModel()
    }

    override suspend fun toggleReaction(
        workspace: String,
        issueId: String,
        emoji: String,
        commentId: String?,
        key: String
    ): IssueDetail = call {
        post(url("workspaces/$workspace/issues/$issueId/reactions")) { write(key, ReactionBody(emoji, commentId)) }
    }.read<IssueDetailAnswer>().toModel()

    override suspend fun projects(workspace: String): List<ProjectInfo> = call {
        get(url("workspaces/$workspace/projects"))
    }.read<List<ProjectInfoDto>>().map { it.toModel() }

    override suspend fun views(workspace: String): List<SavedView> = call {
        get(url("workspaces/$workspace/records/view"))
    }.read<RecordsAnswer>().toViews()

    override suspend fun saveView(workspace: String, userId: String, view: ViewDraft, key: String) {
        val stored = view.layout?.let { (filter, layout) -> storedView(filter, layout) }
        val fields: kotlinx.serialization.json.JsonObjectBuilder.() -> Unit = {
            put("name", view.name)
            if (view.id == null) put("owner_id", userId)
            // A view of a team keeps its team; one of the whole workspace has none.
            put("team_id", view.teamId)
            put("shared", view.shared)
            if (stored != null) put("filter", stored)
        }
        // A new view needs its filter, even if nothing narrows.
        val write = if (view.id == null) {
            rowWrite("insert", "view", fields = {
                fields()
                if (stored == null) put("filter", "{}")
            })
        } else {
            rowWrite("update", "view", view.id, fields)
        }
        records(workspace, key, write)
    }

    override suspend fun deleteView(workspace: String, viewId: String, key: String) {
        records(workspace, key, rowWrite("delete", "view", viewId))
    }

    override suspend fun documents(workspace: String): List<Document> = call {
        get(url("workspaces/$workspace/records/document"))
    }.read<RecordsAnswer>().toDocuments()

    override suspend fun createDocument(
        workspace: String,
        id: String,
        teamId: String?,
        creatorId: String,
        at: Long,
        key: String
    ) {
        records(
            workspace,
            key,
            rowWrite("insert", "document", id) {
                put("title", "")
                put("team_id", teamId)
                put("creator_id", creatorId)
                put("created_at", at)
            }
        )
    }

    override suspend fun saveDocument(
        workspace: String,
        id: String,
        title: String?,
        lines: List<Line>?,
        base: String,
        key: String
    ) {
        val response = reaching {
            client.post(url("workspaces/$workspace/records")) { write(key, documentSave(id, title, lines, base)) }
        }
        heard(response)
        // The server does not say how the text reads now: the page asks again.
        if (response.status == HttpStatusCode.Conflict) throw TrackletException(Failure.Conflict(Description()))
        if (!response.status.isSuccess()) throw TrackletException(failureOf(response))
    }

    override suspend fun documentComments(workspace: String, documentId: String): List<DocumentComment> = call {
        get(url("workspaces/$workspace/records/document_comment")) {
            parameter("field", "document_id")
            parameter("value", documentId)
        }
    }.read<RecordsAnswer>().toDocumentComments()

    override suspend fun addDocumentComment(
        workspace: String,
        document: Document,
        comment: DocumentComment,
        key: String
    ) {
        records(
            workspace,
            key,
            rowWrite("insert", "document_comment", comment.id) {
                put("team_id", document.teamId)
                put("document_id", document.id)
                put("author_id", comment.authorId)
                put("parent_id", comment.parentId)
                put("quote", comment.quote)
                put("offset", comment.offset)
                put("body", comment.body)
                put("created_at", comment.createdAt)
            }
        )
    }

    override suspend fun resolveDocumentComment(workspace: String, id: String, at: Long?, key: String) {
        records(workspace, key, rowWrite("update", "document_comment", id) { put("resolved_at", at) })
    }

    override suspend fun documentVersions(workspace: String, documentId: String): List<DocumentVersion> = call {
        get(url("workspaces/$workspace/records/document_version")) {
            parameter("field", "document_id")
            parameter("value", documentId)
        }
    }.read<RecordsAnswer>().toDocumentVersions()

    override suspend fun archiveDocument(workspace: String, id: String, at: Long, key: String) {
        records(workspace, key, rowWrite("update", "document", id) { put("archived_at", at) })
    }

    override suspend fun setProjectDates(
        workspace: String,
        projectId: String,
        startOn: Long?,
        targetOn: Long?,
        key: String
    ) {
        records(
            workspace,
            key,
            rowWrite("update", "project", projectId) {
                put("start_date", startOn)
                put("target_date", targetOn)
            }
        )
    }

    override suspend fun setProjectStatus(workspace: String, projectId: String, status: ProjectStatus, key: String) {
        records(workspace, key, rowWrite("update", "project", projectId) { put("state", status.stored()) })
    }

    override suspend fun setProjectLead(workspace: String, projectId: String, leadId: String?, key: String) {
        records(workspace, key, rowWrite("update", "project", projectId) { put("lead_id", leadId) })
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
        records(
            workspace,
            key,
            rowWrite("insert", "project_update", fields = {
                put("project_id", projectId)
                put("author_id", authorId)
                put("health", health.number())
                put("body", body)
                put("created_at", at)
            })
        )
    }

    override suspend fun setAvatar(workspace: String, userId: String, look: AvatarLook?, key: String) {
        if (look != null) {
            records(
                workspace,
                key,
                rowWrite("put", "user_avatar") {
                    put("user_id", userId)
                    put("character", look.character)
                    put("face", look.face)
                }
            )
        } else {
            forget(workspace, "user_avatar", "user_id", userId, key)
        }
    }

    override suspend fun setPersonColor(workspace: String, userId: String, color: String, key: String) {
        records(workspace, key, rowWrite("update", "user", userId) { put("color", color) })
    }

    override suspend fun setProjectIcon(workspace: String, projectId: String, icon: String?, key: String) {
        if (icon != null) {
            records(
                workspace,
                key,
                rowWrite("put", "project_icon") {
                    put("project_id", projectId)
                    put("icon", icon)
                }
            )
        } else {
            forget(workspace, "project_icon", "project_id", projectId, key)
        }
    }

    override suspend fun setProjectColor(workspace: String, projectId: String, color: String, key: String) {
        records(workspace, key, rowWrite("update", "project", projectId) { put("color", color) })
    }

    /** Delete the row of `model` that belongs to `owner`, which is looked up for its id; none is no-op. */
    private suspend fun forget(workspace: String, model: String, field: String, owner: String, key: String) {
        val rows = call {
            get(url("workspaces/$workspace/records/$model")) {
                parameter("field", field)
                parameter("value", owner)
            }
        }.read<RecordsAnswer>()
        val id = rows.rows.firstOrNull()?.words("id") ?: return
        records(workspace, key, rowWrite("delete", model, id))
    }

    // The agent's routes are beside the web API's, not under it; the session token reaches them
    // as a bearer token, which a cookie session does not.
    override suspend fun agentChats(workspace: String): AgentChats = call {
        get(root("workspaces/$workspace/ai/chats"))
    }.read<JsonObject>().toAgentChats()

    override suspend fun agentChat(workspace: String, chatId: String): AgentChat = call {
        get(root("workspaces/$workspace/ai/chats/$chatId"))
    }.read<JsonObject>().toAgentChat()

    override suspend fun askAgent(workspace: String, prompt: String, chatId: String?, key: String): AgentStart {
        val answer = call {
            post(root("workspaces/$workspace/ai/runs")) {
                write(
                    key,
                    buildJsonObject {
                        put("prompt", prompt)
                        put("chat", chatId)
                    }
                )
            }
        }.read<JsonObject>()
        return answer.toAgentStart() ?: throw TrackletException(Failure.Unexpected)
    }

    override suspend fun stopAgent(workspace: String, runId: String, key: String) {
        call { post(root("workspaces/$workspace/ai/runs/$runId/cancel")) { write(key, buildJsonObject { }) } }
    }

    override suspend fun importIssues(
        workspace: String,
        team: String,
        csv: String,
        columns: List<ImportColumn?>?,
        dryRun: Boolean,
        key: String
    ): ImportReport = call {
        post(url("workspaces/$workspace/import")) {
            write(
                key,
                buildJsonObject {
                    put("team_id", team)
                    put("csv", csv)
                    put("dry_run", dryRun)
                    if (columns != null) {
                        put("columns", JsonArray(columns.map { if (it == null) JsonNull else JsonPrimitive(it.wire) }))
                    }
                }
            )
        }
    }.read<JsonObject>().toImportReport()

    override suspend fun triageQueue(workspace: String, team: String, snoozed: Boolean): TriageQueue = call {
        get(url("workspaces/$workspace/teams/$team/triage")) { if (snoozed) parameter("snoozed", true) }
    }.read<JsonObject>().toTriageQueue()

    override suspend fun decideTriage(workspace: String, issueId: String, verdict: TriageVerdict, key: String) {
        val body = buildJsonObject {
            when (verdict) {
                TriageVerdict.Accept -> put("action", "accept")

                TriageVerdict.Decline -> put("action", "decline")

                is TriageVerdict.Snooze -> {
                    put("action", "snooze")
                    put("days", verdict.days)
                }
            }
        }
        call { post(url("workspaces/$workspace/issues/$issueId/triage")) { write(key, body) } }
    }

    override suspend fun teamArchive(workspace: String, team: String): TeamArchive = call {
        get(url("workspaces/$workspace/teams/$team/archive"))
    }.read<JsonObject>().toTeamArchive()

    override suspend fun decideAgentApproval(
        workspace: String,
        approvalId: String,
        approve: Boolean,
        batch: Int?,
        key: String
    ): Boolean {
        val answer = call {
            post(root("workspaces/$workspace/ai/approvals/$approvalId")) {
                write(
                    key,
                    buildJsonObject {
                        put("approve", approve)
                        if (batch != null) put("batch", batch)
                    }
                )
            }
        }.read<JsonObject>()
        return (answer["decided"] as? JsonPrimitive)?.contentOrNull == "changed"
    }

    override suspend fun undoAgentCall(workspace: String, callId: String, key: String) {
        call { post(root("workspaces/$workspace/ai/calls/$callId/undo")) { write(key, buildJsonObject { }) } }
    }

    override suspend fun projectUpdates(workspace: String, projectId: String): List<ProjectUpdate> = call {
        get(url("workspaces/$workspace/records/project_update")) {
            parameter("field", "project_id")
            parameter("value", projectId)
        }
    }.read<RecordsAnswer>().toUpdates()

    override suspend fun projectDependencies(workspace: String): List<ProjectDependency> = call {
        get(url("workspaces/$workspace/records/project_dependency"))
    }.read<RecordsAnswer>().toDependencies()

    override suspend fun shortcuts(workspace: String, userId: String): Shortcuts =
        favoriteRows(workspace, userId).toShortcuts()

    private suspend fun favoriteRows(workspace: String, userId: String): RecordsAnswer = call {
        get(url("workspaces/$workspace/records/favorite")) {
            parameter("field", "user_id")
            parameter("value", userId)
        }
    }.read()

    override suspend fun setFavorite(
        workspace: String,
        userId: String,
        favorite: Favorite,
        kept: Boolean,
        key: String
    ) {
        if (kept) {
            keep(workspace, userId, favorite.kind.number, favorite.id, favorite.name, key)
        } else {
            letGo(workspace, userId, favorite.id, key)
        }
    }

    override suspend fun setBarProject(workspace: String, userId: String, projectId: String?, key: String) {
        if (projectId == null) {
            letGo(workspace, userId, null, key)
        } else {
            keep(workspace, userId, BAR_ROW, projectId, "", key)
        }
    }

    private suspend fun keep(
        workspace: String,
        userId: String,
        kind: Long,
        target: String,
        label: String,
        key: String
    ) {
        val write = rowWrite("put", "favorite") {
            put("user_id", userId)
            put("kind", kind)
            put("target_id", target)
            put("label", label)
        }
        records(workspace, key, write)
    }

    /** The row is looked up as it is sent: one kept while offline has only now been written. */
    private suspend fun letGo(workspace: String, userId: String, target: String?, key: String) {
        val row = favoriteRows(workspace, userId).rowOf(target) ?: return
        records(workspace, key, rowWrite("delete", "favorite", row))
    }

    override suspend fun mailPrefs(workspace: String, userId: String): MailPrefs = call {
        get(url("workspaces/$workspace/records/email_prefs")) {
            parameter("field", "user_id")
            parameter("value", userId)
        }
    }.read<RecordsAnswer>().toMailPrefs()

    override suspend fun setMailPrefs(workspace: String, userId: String, prefs: MailPrefs, key: String) {
        val write = rowWrite("put", "email_prefs") {
            put("user_id", userId)
            put("enabled", prefs.enabled)
            put("digest", prefs.digest)
            put("kinds", prefs.kinds)
        }
        records(workspace, key, write)
    }

    override suspend fun pushPlatforms(): List<PushPlatform> = call { get(url("push")) }.read<PushAnswer>().platforms()

    override suspend fun registerPush(platform: PushPlatform, token: String, sandbox: Boolean) {
        call { put(url("push")) { json(PushBody(platform.name.lowercase(), token, sandbox)) } }
    }

    override suspend fun pushPrefs(workspace: String): PushPrefs =
        call { get(url("workspaces/$workspace/push-preferences")) }.read<PushPrefsBody>().toModel()

    override suspend fun setPushPrefs(workspace: String, prefs: PushPrefs) {
        call { put(url("workspaces/$workspace/push-preferences")) { json(PushPrefsBody.of(prefs)) } }
    }

    override suspend fun inbox(workspace: String): Inbox = call {
        get(url("workspaces/$workspace/inbox")) { withSnoozed() }
    }.read<InboxAnswer>().toModel()

    override suspend fun readNotice(workspace: String, noticeId: String, read: Boolean, key: String): Inbox = call {
        put(url("workspaces/$workspace/inbox/$noticeId")) {
            withSnoozed()
            write(key, ReadBody(read))
        }
    }.read<InboxAnswer>().toModel()

    override suspend fun archiveNotice(workspace: String, noticeId: String, key: String): Inbox = call {
        delete(url("workspaces/$workspace/inbox/$noticeId")) {
            withSnoozed()
            header(KEY_HEADER, key)
        }
    }.read<InboxAnswer>().toModel()

    override suspend fun snoozeNotice(workspace: String, noticeId: String, until: Long?, key: String): Inbox = call {
        put(url("workspaces/$workspace/inbox/$noticeId/snooze")) {
            withSnoozed()
            // A null brings the notice back, so it must be written.
            write(key, SnoozeBody(until))
        }
    }.read<InboxAnswer>().toModel()

    override suspend fun readAllNotices(workspace: String, through: Long, key: String): Inbox = call {
        post(url("workspaces/$workspace/inbox/read-all")) {
            withSnoozed()
            parameter("through", through)
            header(KEY_HEADER, key)
        }
    }.read<InboxAnswer>().toModel()

    override suspend fun restoreNotice(workspace: String, userId: String, noticeId: String, key: String) {
        val write = rowWrite("put", "notification_state") {
            put("notification_id", noticeId)
            put("user_id", userId)
            put("archived_at", JsonNull)
        }
        records(workspace, key, write)
    }

    private fun HttpRequestBuilder.withSnoozed() = parameter("snoozed", true)

    override suspend fun setArchived(workspace: String, issueId: String, archived: Boolean, key: String) {
        records(workspace, key, rowWrite(if (archived) "archive" else "unarchive", "issue", issueId))
    }

    override suspend fun rankIssue(workspace: String, issueId: String, others: List<String>, index: Int, key: String) {
        call { put(url("workspaces/$workspace/issues/$issueId/rank")) { write(key, RankBody(others, index)) } }
    }

    override suspend fun setTrashed(workspace: String, issueId: String, trashed: Boolean, key: String): IssueDetail =
        call {
            val issue = url("workspaces/$workspace/issues/$issueId")
            if (trashed) {
                delete(issue) { header(KEY_HEADER, key) }
            } else {
                post("$issue/restore") { header(KEY_HEADER, key) }
            }
        }.read<IssueDetailAnswer>().toModel()

    override suspend fun duplicate(workspace: String, issueId: String, key: String): Issue = call {
        post(url("workspaces/$workspace/issues/$issueId/duplicate")) { header(KEY_HEADER, key) }
    }.read<IssueDto>().toModel()

    override suspend fun relate(
        workspace: String,
        issueId: String,
        kind: RelationKind,
        otherId: String,
        key: String
    ): IssueDetail = call {
        post(url("workspaces/$workspace/issues/$issueId/relations")) { write(key, RelationBody(kind.word(), otherId)) }
    }.read<IssueDetailAnswer>().toModel()

    override suspend fun unrelate(workspace: String, issueId: String, relationId: String, key: String): IssueDetail =
        call {
            delete(url("workspaces/$workspace/issues/$issueId/relations/$relationId")) { header(KEY_HEADER, key) }
        }.read<IssueDetailAnswer>().toModel()

    override suspend fun allMilestones(workspace: String): List<Milestone> = call {
        get(url("workspaces/$workspace/records/milestone"))
    }.read<RecordsAnswer>().toMilestones()

    override suspend fun cycleProgress(workspace: String, cycleId: String): List<ProgressDay> = call {
        get(url("workspaces/$workspace/progress")) { parameter("cycle", cycleId) }
    }.read<ProgressAnswer>().toModel()

    override suspend fun milestones(workspace: String, projectId: String): List<Milestone> = call {
        get(url("workspaces/$workspace/records/milestone")) {
            parameter("field", "project_id")
            parameter("value", projectId)
        }
    }.read<RecordsAnswer>().toMilestones()

    override suspend fun setMilestone(workspace: String, issueId: String, milestoneId: String?, key: String) {
        val write = rowWrite("put", "issue_milestone") {
            put("issue_id", issueId)
            put("milestone_id", milestoneId)
        }
        records(workspace, key, write)
    }

    override suspend fun descriptionVersion(
        workspace: String,
        issueId: String,
        versionId: String
    ): DescriptionVersionDetail = call {
        get(url("workspaces/$workspace/issues/$issueId/description-versions/$versionId"))
    }.read<DescriptionVersionDetailDto>().toModel()

    override suspend fun reminder(workspace: String, issueId: String): Reminder? = call {
        get(url("workspaces/$workspace/records/reminder")) {
            parameter("field", "issue_id")
            parameter("value", issueId)
        }
    }.read<RecordsAnswer>().toReminder()

    override suspend fun setReminder(workspace: String, userId: String, issueId: String, at: Long, key: String) {
        val write = rowWrite("put", "reminder") {
            put("user_id", userId)
            put("issue_id", issueId)
            put("queue_id", workspace)
            put("due_at", at)
        }
        records(workspace, key, write)
    }

    override suspend fun forgetReminder(workspace: String, reminderId: String, key: String) {
        records(workspace, key, rowWrite("delete", "reminder", reminderId))
    }

    override suspend fun setSubscription(
        workspace: String,
        userId: String,
        issueId: String,
        subscribed: Boolean,
        at: Long,
        key: String
    ) {
        val write = rowWrite("put", "issue_subscription") {
            put("user_id", userId)
            put("issue_id", issueId)
            put("subscribed", subscribed)
            put("updated_at", at)
        }
        records(workspace, key, write)
    }

    private suspend fun records(workspace: String, key: String, writes: JsonObject) {
        call { post(url("workspaces/$workspace/records")) { write(key, writes) } }
    }

    override suspend fun attachmentLink(workspace: String, attachmentId: String): String {
        // The answer is a redirect to the signed address, which is read rather than followed.
        val response = reaching { client.get(url("workspaces/$workspace/attachments/$attachmentId")) }
        heard(response)
        val address = response.headers[HttpHeaders.Location]
        if (response.status.value in REDIRECTS && address != null) return address
        throw TrackletException(failureOf(response))
    }

    override suspend fun attach(workspace: String, file: NewAttachment, bytes: ByteArray, key: String) {
        val slot = call {
            post(url("core/attachments/presign")) {
                json(UploadAsk(workspace, file.issueId, file.filename, file.size, file.contentType))
            }
        }.read<UploadSlot>()
        // The address is signed for this file alone: it is sent without the session.
        val sent = reaching {
            storage.put(slot.url) {
                contentType(ContentType.parse(file.contentType))
                setBody(bytes)
            }
        }
        if (!sent.status.isSuccess()) throw TrackletException(failureOf(sent))
        val record = rowWrite("insert", "attachment", file.id) {
            put("issue_id", file.issueId)
            put("filename", file.filename)
            put("size", file.size)
            put("content_type", file.contentType)
            put("s3_key", slot.storageKey)
        }
        records(workspace, key, record)
    }

    override suspend fun diagram(source: String): Diagram = call {
        post(url("text/diagram")) { json(DiagramBody(source)) }
    }.read<DiagramAnswer>().toModel()

    override suspend fun linkPreview(workspace: String, link: String): LinkPreview? = call {
        // The link goes as a query parameter, encoded: a path could not hold it.
        get(url("workspaces/$workspace/link-preview")) { parameter("url", link) }
    }.read<LinkPreviewAnswer>().preview?.toModel()

    override suspend fun linkPreviewThumbnail(workspace: String, previewId: String): ByteArray = call {
        get(url("workspaces/$workspace/link-previews/$previewId/thumbnail"))
    }.bodyAsBytes()

    private suspend fun signIn(request: suspend HttpClient.() -> HttpResponse): Session {
        val answer = call(request).read<SessionAnswer>()
        answer.token?.let { sessionSecret = it }
        return answer.toModel()
    }

    private fun url(path: String) = "$server/api/web/$path"

    private fun root(path: String) = "$server/$path"

    private fun newClient(): HttpClient {
        val config: HttpClientConfig<*>.() -> Unit = {
            expectSuccess = false
            // A redirect would carry the session elsewhere; this API sends none.
            followRedirects = false
            defaultRequest {
                header(APP_HEADER, "1")
                header(CLIENT_HEADER, "$system/${info.version}")
                // The language of the mails a request leads to, such as the sign-in code.
                header(HttpHeaders.AcceptLanguage, deviceLanguages().joinToString(", "))
                sessionSecret?.let {
                    if (it.startsWith(TOKEN_PREFIX)) {
                        header(HttpHeaders.Authorization, "Bearer $it")
                    } else {
                        header(HttpHeaders.Cookie, "$COOKIE=$it")
                    }
                }
            }
            install(ContentNegotiation) {
                // The API only adds to its answers: what this version does not know, it skips.
                json(
                    Json {
                        ignoreUnknownKeys = true
                        explicitNulls = false
                    }
                )
            }
            install(ContentEncoding) { gzip() }
            // A read may simply be asked again. A write is repeated by the app's own queue, under
            // its key, and a request that already waited its full time is not made to wait twice.
            install(HttpRequestRetry) {
                maxRetries = READ_RETRIES
                retryIf { request, response -> request.method == HttpMethod.Get && response.status in passing }
                retryOnExceptionIf { request, cause ->
                    request.method == HttpMethod.Get &&
                        cause !is CancellationException && cause !is HttpRequestTimeoutException
                }
                exponentialDelay(baseDelayMs = FIRST_RETRY_MILLIS, maxDelayMs = LONGEST_RETRY_MILLIS)
            }
            install(HttpTimeout) {
                connectTimeoutMillis = 10_000
                requestTimeoutMillis = 30_000
            }
        }
        return engine?.let { HttpClient(it, config) } ?: platformClient(config)
    }

    private inline fun <reified T> HttpRequestBuilder.json(value: T) {
        contentType(ContentType.Application.Json)
        setBody(value)
    }

    private inline fun <reified T> HttpRequestBuilder.write(key: String, value: T) {
        header(KEY_HEADER, key)
        json(value)
    }

    private suspend fun call(request: suspend HttpClient.() -> HttpResponse): HttpResponse {
        val response = reaching { client.request() }
        heard(response)
        if (response.status.isSuccess()) return response
        throw TrackletException(failureOf(response))
    }

    /** Whatever keeps `request` from the server reads as not reaching it. */
    private suspend fun <T> reaching(request: suspend () -> T): T = try {
        request()
    } catch (cancelled: CancellationException) {
        throw cancelled
    } catch (known: TrackletException) {
        throw known
    } catch (cause: Exception) {
        throw TrackletException(Failure.Unreachable, cause)
    }

    /** What any answer says about the session and this version of the app. */
    private fun heard(response: HttpResponse) {
        // Signing in sets the cookie; signing out empties it.
        response.setCookie().lastOrNull { it.name == COOKIE }?.let { cookie ->
            sessionSecret = cookie.value.ifEmpty { null }
        }
        if (response.status == HttpStatusCode.UpgradeRequired) {
            outdated.value = true
        } else if (response.status.isSuccess()) {
            outdated.value = false
        }
    }

    private suspend fun failureOf(response: HttpResponse): Failure = when {
        response.status == HttpStatusCode.Unauthorized -> unauthorized(response)
        response.status == HttpStatusCode.NotFound -> Failure.NotFound
        response.status == HttpStatusCode.UpgradeRequired -> Failure.Outdated
        response.status.value >= 500 -> Failure.Unexpected
        else -> refusal(response)
    }

    /**
     * The phone erases what it kept when its session is gone, so only the server's own words for
     * that count. A 401 from anything in between (a proxy, a Wi-Fi sign-in page) is not having
     * reached the server, and everything stays.
     */
    private suspend fun unauthorized(response: HttpResponse): Failure {
        val answer = refusal(response)
        val ours = answer is Failure.Refused && answer.reason == SESSION_GONE
        return if (ours) Failure.SignedOut else Failure.Unreachable
    }

    /**
     * A deletion that failed on the server says what holds now (the account was kept, the code is
     * used up), so it is shown in its words. Its bare "internal error" says nothing and is not.
     */
    private suspend fun deletionFailure(response: HttpResponse): Failure {
        val failure = refusal(response)
        val bare = failure is Failure.Refused && failure.reason.trim().equals(BARE_SERVER_ERROR, ignoreCase = true)
        return if (bare) Failure.Unexpected else failure
    }

    /** A no in the server's words. */
    private suspend fun refusal(response: HttpResponse): Failure = try {
        Failure.Refused(response.body<ErrorAnswer>().error)
    } catch (cancelled: CancellationException) {
        throw cancelled
    } catch (_: Exception) {
        Failure.Unexpected
    }

    private suspend inline fun <reified T> HttpResponse.read(): T = try {
        body<T>()
    } catch (cancelled: CancellationException) {
        throw cancelled
    } catch (cause: Exception) {
        throw TrackletException(Failure.Unexpected, cause)
    }
}
