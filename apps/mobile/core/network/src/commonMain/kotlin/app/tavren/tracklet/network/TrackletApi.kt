package app.tavren.tracklet.network

import app.tavren.tracklet.model.AccountPlan
import app.tavren.tracklet.model.AgentChat
import app.tavren.tracklet.model.AgentChats
import app.tavren.tracklet.model.AgentStart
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
import app.tavren.tracklet.model.TriageQueue
import app.tavren.tracklet.model.TriageVerdict
import app.tavren.tracklet.model.ViewDraft
import kotlinx.coroutines.flow.Flow
import kotlinx.coroutines.flow.StateFlow

/** The server's web API as the app uses it. Failures are `TrackletException`. */
interface TrackletApi :
    AccountApi,
    WorkspaceApi,
    PushApi

/** Which server, who is signed in to it, and from where. */
interface AccountApi {
    /** Use another server from now on, and forget the session of the one before. */
    fun connect(server: String)

    /** The secret of the current session, for the app to keep; null when signed out. */
    val sessionSecret: String?

    /**
     * True once the server has said that this version of the app is too old for it, until it
     * answers again.
     */
    val updateRequired: StateFlow<Boolean>

    /** Carry on a session the app kept (call after [connect]), or with null, drop the current one. */
    fun resume(secret: String?)

    suspend fun signInOptions(): SignInOptions
    suspend fun requestCode(email: String)
    suspend fun verifyCode(email: String, code: String): Session

    /** Asked right after a sign-in: the server refuses a session older than a few minutes. */
    suspend fun restoreKeyQuestion(): RestoreQuestion
    suspend fun addRestoreKey(question: String, answer: String)

    /** Asked of nobody in particular, by a phone that may hold a key. */
    suspend fun restoreQuestion(): RestoreQuestion
    suspend fun restoreSignIn(question: String, answer: String): Session

    /** Whose mailed sign-in link this is; it stays usable. */
    suspend fun linkOwner(token: String): String
    suspend fun followLink(token: String): Session

    /** Who the current session belongs to. */
    suspend fun session(): Session

    /** Sign in without a code, which only a development server allows. */
    suspend fun devSignIn(email: String): Session
    suspend fun signOut()

    /** Where this person is signed in, the latest used first. */
    suspend fun devices(): List<Device>

    /** Sign one of those out. */
    suspend fun signOutDevice(id: String)

    /** The account's plan and what is left of it; null on a server that limits nothing. */
    suspend fun accountPlan(): AccountPlan?

    /** What deleting the account would do. Changes nothing. */
    suspend fun accountDeletion(): DeletionPreview

    /** Mail the six digits that confirm deleting the account to its own address. */
    suspend fun requestDeletionCode()

    /**
     * Delete the account with the mailed `code`, and with it exactly the workspaces it is the only
     * member of. Afterwards no session of it works, this one included.
     */
    suspend fun deleteAccount(code: String, workspaces: List<String>): DeletionAnswer
}

/**
 * What is read and written in a workspace. A write takes the idempotency `key` of the change: sent
 * again under the same key, it happens once.
 */
interface WorkspaceApi :
    IssueApi,
    IssueActionsApi,
    InboxApi,
    BrowseApi,
    MakeApi,
    AgentApi,
    ChoicesApi,
    MediaApi,
    ModerationApi {
    /**
     * What happens in the workspace, from the point `after` if the server still knows it. The flow
     * ends when the server closes the stream, and fails when it cannot be had.
     */
    fun events(workspace: String, after: Long?): Flow<LiveEvent>

    suspend fun directory(workspace: String): Directory
}

/** Reporting what someone wrote, and blocking people. The server does the hiding. */
interface ModerationApi {
    /** Report an issue, or with `commentId` one of its comments. */
    suspend fun report(
        workspace: String,
        issueId: String,
        commentId: String?,
        reason: ReportReason,
        note: String,
        key: String
    )

    /** The people blocked, newest first. */
    suspend fun blocks(workspace: String): List<BlockedPerson>

    suspend fun setBlocked(workspace: String, userId: String, blocked: Boolean, key: String)
}

/** Issues, their pages and what is written on them. */
interface IssueApi {
    suspend fun issues(workspace: String, query: IssueQuery, cursor: String?): IssuePage

    /** The cycles of a team that are not archived, oldest first. */
    suspend fun cycles(workspace: String, team: String): List<CycleSummary>

    /** Start an upcoming cycle today; the one running ends yesterday. */
    suspend fun startCycle(workspace: String, cycleId: String, today: Long, key: String)

    /** Move the unfinished issues of a cycle into the next one, which is made if there is none. */
    suspend fun rollOverCycle(workspace: String, cycleId: String, key: String): RolledOver

    /** The dashboards of the workspace, by name. */
    suspend fun dashboards(workspace: String): List<Dashboard>

    /** A dashboard's charts as the server keeps them, or null if it is gone. */
    suspend fun dashboardTiles(workspace: String, id: String): String?

    suspend fun setDashboardTiles(workspace: String, id: String, tiles: String, key: String)

    /** Make a dashboard with the charts a new one starts with. */
    suspend fun createDashboard(workspace: String, id: String, name: String, creatorId: String, at: Long, key: String)

    suspend fun renameDashboard(workspace: String, id: String, name: String, key: String)

    suspend fun deleteDashboard(workspace: String, id: String, key: String)

    /** Every initiative that is not archived, with its projects, parent and updates. */
    suspend fun initiatives(workspace: String): List<Initiative>

    suspend fun postInitiativeUpdate(
        workspace: String,
        initiativeId: String,
        authorId: String,
        health: Health,
        body: String,
        at: Long,
        key: String
    )

    suspend fun setInitiativeStatus(workspace: String, initiativeId: String, status: InitiativeStatus, key: String)

    suspend fun archiveInitiative(workspace: String, initiativeId: String, at: Long, key: String)

    /** Figures about the issues `query` lists: `measure` split by `by`, and by `segment` within that. */
    suspend fun insights(
        workspace: String,
        query: IssueQuery,
        measure: InsightMeasure,
        by: Grouping,
        segment: Grouping?
    ): Insights

    /** The page of one issue, named by its id or its identifier. */
    suspend fun issue(workspace: String, name: String): IssueDetail
    suspend fun createIssue(workspace: String, issue: NewIssue, key: String): Issue

    /** Change one property. A milestone is not one of these: [IssueActionsApi.setMilestone]. */
    suspend fun editIssue(workspace: String, issueId: String, edit: IssueEdit, key: String): Issue
    suspend fun addComment(
        workspace: String,
        issueId: String,
        commentId: String,
        lines: List<Line>,
        parentId: String?,
        key: String
    ): IssueDetail

    suspend fun editComment(
        workspace: String,
        issueId: String,
        commentId: String,
        lines: List<Line>,
        key: String
    ): IssueDetail

    suspend fun deleteComment(workspace: String, issueId: String, commentId: String, key: String): IssueDetail

    /**
     * Replace the description, if it still reads as `base` names it; otherwise the failure is a
     * conflict that says how it reads now.
     */
    suspend fun saveDescription(
        workspace: String,
        issueId: String,
        lines: List<Line>,
        base: String,
        key: String
    ): Description

    /** Adds your reaction, or takes it back if it is there. */
    suspend fun toggleReaction(
        workspace: String,
        issueId: String,
        emoji: String,
        commentId: String?,
        key: String
    ): IssueDetail
}

/** What is done to an issue as a whole. */
interface IssueActionsApi {
    suspend fun setArchived(workspace: String, issueId: String, archived: Boolean, key: String)

    /** Put an issue among the other issues of its column, `index` of them before it, as a board does. */
    suspend fun rankIssue(workspace: String, issueId: String, others: List<String>, index: Int, key: String)

    /** Delete it, to be restored for a while, or restore it. */
    suspend fun setTrashed(workspace: String, issueId: String, trashed: Boolean, key: String): IssueDetail
    suspend fun duplicate(workspace: String, issueId: String, key: String): Issue
    suspend fun relate(
        workspace: String,
        issueId: String,
        kind: RelationKind,
        otherId: String,
        key: String
    ): IssueDetail

    suspend fun unrelate(workspace: String, issueId: String, relationId: String, key: String): IssueDetail

    /** The milestones of a project, in its order. */
    suspend fun milestones(workspace: String, projectId: String): List<Milestone>
    suspend fun setMilestone(workspace: String, issueId: String, milestoneId: String?, key: String)

    /** One version of an issue's description (its id), with what changed from the one before. */
    suspend fun descriptionVersion(workspace: String, issueId: String, versionId: String): DescriptionVersionDetail

    /** Your reminder of the issue, if you asked for one. */
    suspend fun reminder(workspace: String, issueId: String): Reminder?
    suspend fun setReminder(workspace: String, userId: String, issueId: String, at: Long, key: String)
    suspend fun forgetReminder(workspace: String, reminderId: String, key: String)

    /** Your own choice to follow the issue or not, which wins over the server's implicit rule. */
    suspend fun setSubscription(
        workspace: String,
        userId: String,
        issueId: String,
        subscribed: Boolean,
        at: Long,
        key: String
    )
}

/** Make a project, an initiative or a cycle. */
interface MakeApi {
    suspend fun createProject(workspace: String, id: String, project: NewProject, key: String)

    suspend fun createInitiative(workspace: String, id: String, initiative: NewInitiative, at: Long, key: String)

    suspend fun createCycle(workspace: String, id: String, cycle: NewCycle, key: String)

    /** Change a cycle's name and days, and what is written about it, together. */
    suspend fun updateCycle(workspace: String, cycleId: String, edit: CycleEdit, key: String)
}

/** Projects, saved views and what is said about them. */
@Suppress("TooManyFunctions") // One call per thing a project page changes.
interface BrowseApi {
    /** The milestones of every project, each project's in its order. */
    suspend fun allMilestones(workspace: String): List<Milestone>

    /** How a cycle has gone, a day at a time up to today. */
    suspend fun cycleProgress(workspace: String, cycleId: String): List<ProgressDay>

    suspend fun projects(workspace: String): List<ProjectInfo>

    /** The saved views you may read. */
    suspend fun views(workspace: String): List<SavedView>

    /** Keep a view: a new one, or the named one changed. `userId` owns a new one. */
    suspend fun saveView(workspace: String, userId: String, view: ViewDraft, key: String)

    suspend fun deleteView(workspace: String, viewId: String, key: String)

    /** What was written about a project, the newest first. */
    suspend fun projectUpdates(workspace: String, projectId: String): List<ProjectUpdate>

    /** Which projects of the workspace wait on which. */
    suspend fun projectDependencies(workspace: String): List<ProjectDependency>

    /** The documents of the workspace that are not archived, with their text. */
    suspend fun documents(workspace: String): List<Document>

    /** Make an empty document on a team, or on none. `at` is the moment, in milliseconds. */
    suspend fun createDocument(workspace: String, id: String, teamId: String?, creatorId: String, at: Long, key: String)

    /**
     * Give a document its title and, when `lines` is not null, its text, if the text still reads as `base`
     * names it; otherwise the failure is a conflict.
     */
    suspend fun saveDocument(
        workspace: String,
        id: String,
        title: String?,
        lines: List<Line>?,
        base: String,
        key: String
    )

    suspend fun archiveDocument(workspace: String, id: String, at: Long, key: String)

    /** The comments on a document, with their replies, the oldest first. */
    suspend fun documentComments(workspace: String, documentId: String): List<DocumentComment>

    /** Write a comment on a passage of a document, or a reply to `parentId`. */
    suspend fun addDocumentComment(workspace: String, document: Document, comment: DocumentComment, key: String)

    /** Settle a thread (`at` is the moment), or open it again with null. */
    suspend fun resolveDocumentComment(workspace: String, id: String, at: Long?, key: String)

    /** The versions the server kept of a document, the newest first. */
    suspend fun documentVersions(workspace: String, documentId: String): List<DocumentVersion>

    /** Read a CSV file for issues of `team` (`dryRun`), or file its rows as issues; `columns` fixes the mapping. */
    suspend fun importIssues(
        workspace: String,
        team: String,
        csv: String,
        columns: List<ImportColumn?>?,
        dryRun: Boolean,
        key: String
    ): ImportReport

    /** A team's triage queue; `snoozed` lists the issues put off too. */
    suspend fun triageQueue(workspace: String, team: String, snoozed: Boolean): TriageQueue

    /** Decide about an issue in the queue. */
    suspend fun decideTriage(workspace: String, issueId: String, verdict: TriageVerdict, key: String)

    /** What a team deleted or archived. */
    suspend fun teamArchive(workspace: String, team: String): TeamArchive

    /** Move a project's start and target, as days counted since 1970-01-01; null clears one. */
    suspend fun setProjectDates(workspace: String, projectId: String, startOn: Long?, targetOn: Long?, key: String)

    suspend fun setProjectStatus(workspace: String, projectId: String, status: ProjectStatus, key: String)

    /** Who leads a project; null for nobody. */
    suspend fun setProjectLead(workspace: String, projectId: String, leadId: String?, key: String)

    suspend fun postProjectUpdate(
        workspace: String,
        projectId: String,
        authorId: String,
        health: Health,
        body: String,
        at: Long,
        key: String
    )

    /** Choose a person's character and face; null for both goes back to the default. */
    suspend fun setAvatar(workspace: String, userId: String, look: AvatarLook?, key: String)

    /** A person's colour, which their avatar and their name carry, as `#rrggbb`. */
    suspend fun setPersonColor(workspace: String, userId: String, color: String, key: String)

    /** Choose a project's icon, a Phosphor name; null goes back to the default. */
    suspend fun setProjectIcon(workspace: String, projectId: String, icon: String?, key: String)

    suspend fun setProjectColor(workspace: String, projectId: String, color: String, key: String)
}

/** What is asked of the workspace's agent. */
interface AgentApi {
    /** The person's chats with the agent, the last used first. */
    suspend fun agentChats(workspace: String): AgentChats

    /** One chat, oldest question first, with what is being written now. */
    suspend fun agentChat(workspace: String, chatId: String): AgentChat

    /** Ask the agent something, in the chat `chatId` or in a new one. */
    suspend fun askAgent(workspace: String, prompt: String, chatId: String?, key: String): AgentStart

    /** Stop an answer that is going on. */
    suspend fun stopAgent(workspace: String, runId: String, key: String)

    /** Say yes or no to something the agent waits to do; true when it changed since it was shown. */
    suspend fun decideAgentApproval(
        workspace: String,
        approvalId: String,
        approve: Boolean,
        batch: Int?,
        key: String
    ): Boolean

    /** Undo what the agent did in one call. */
    suspend fun undoAgentCall(workspace: String, callId: String, key: String)
}

/** What a person chose for themself that the server keeps. */
interface ChoicesApi {
    /** How `userId`, the person signed in, is mailed; the server's default until they chose. */
    /** What `userId` keeps at hand in the workspace. */
    suspend fun shortcuts(workspace: String, userId: String): Shortcuts

    suspend fun setFavorite(workspace: String, userId: String, favorite: Favorite, kept: Boolean, key: String)

    /** The project of the bar, or with null none. */
    suspend fun setBarProject(workspace: String, userId: String, projectId: String?, key: String)

    suspend fun mailPrefs(workspace: String, userId: String): MailPrefs
    suspend fun setMailPrefs(workspace: String, userId: String, prefs: MailPrefs, key: String)
}

/** Push notifications: this app's registration, which goes with its session. */
interface PushApi {
    /** The platforms the server can push to; none from a server that has no push. */
    suspend fun pushPlatforms(): List<PushPlatform>

    /** `sandbox` for a development build of the iOS app, reached through Apple's other host. */
    suspend fun registerPush(platform: PushPlatform, token: String, sandbox: Boolean)
    suspend fun pushPrefs(workspace: String): PushPrefs
    suspend fun setPushPrefs(workspace: String, prefs: PushPrefs)
}

/** Notifications. */
interface InboxApi {
    /** The snoozed ones too, as in every answer below. */
    suspend fun inbox(workspace: String): Inbox
    suspend fun readNotice(workspace: String, noticeId: String, read: Boolean, key: String): Inbox
    suspend fun archiveNotice(workspace: String, noticeId: String, key: String): Inbox
    suspend fun snoozeNotice(workspace: String, noticeId: String, until: Long?, key: String): Inbox

    /** Those made by `through`, in milliseconds. */
    suspend fun readAllNotices(workspace: String, through: Long, key: String): Inbox

    /** Bring back a deleted notification of `userId`, the person signed in. */
    suspend fun restoreNotice(workspace: String, userId: String, noticeId: String, key: String)
}

/** What a text shows that is not in it. */
interface MediaApi {
    /** A short-lived address from which an attached file can be had without signing in. */
    suspend fun attachmentLink(workspace: String, attachmentId: String): String

    /** Send a file to the server's storage and record it on its issue under `file.id`. */
    suspend fun attach(workspace: String, file: NewAttachment, bytes: ByteArray, key: String)

    /** The drawing of a flowchart written as text. */
    suspend fun diagram(source: String): Diagram

    /**
     * What the server says of `link`, or null when it shows as a plain link: not an allow-listed
     * provider, previews off, or nothing the provider would say.
     */
    suspend fun linkPreview(workspace: String, link: String): LinkPreview?

    /** The thumbnail of a preview, which the server fetched from its provider. */
    suspend fun linkPreviewThumbnail(workspace: String, previewId: String): ByteArray
}
