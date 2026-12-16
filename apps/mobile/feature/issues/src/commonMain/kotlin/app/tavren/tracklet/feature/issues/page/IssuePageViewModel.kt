package app.tavren.tracklet.feature.issues.page

import androidx.lifecycle.ViewModel
import androidx.lifecycle.viewModelScope
import app.tavren.tracklet.data.Announcement
import app.tavren.tracklet.model.Comment
import app.tavren.tracklet.model.DescriptionVersionDetail
import app.tavren.tracklet.model.Directory
import app.tavren.tracklet.model.Failure
import app.tavren.tracklet.model.Favorite
import app.tavren.tracklet.model.FavoriteKind
import app.tavren.tracklet.model.Issue
import app.tavren.tracklet.model.IssueDetail
import app.tavren.tracklet.model.IssueEdit
import app.tavren.tracklet.model.IssueLink
import app.tavren.tracklet.model.Mention
import app.tavren.tracklet.model.Milestone
import app.tavren.tracklet.model.NewIssue
import app.tavren.tracklet.model.Person
import app.tavren.tracklet.model.REPORT_NOTE_LIMIT
import app.tavren.tracklet.model.RelationKind
import app.tavren.tracklet.model.Reminder
import app.tavren.tracklet.model.ReportReason
import app.tavren.tracklet.model.TrackletException
import app.tavren.tracklet.model.asDraft
import app.tavren.tracklet.model.mentioning
import app.tavren.tracklet.model.rewrite
import app.tavren.tracklet.presentation.IssueProperty
import app.tavren.tracklet.presentation.SharedWords
import app.tavren.tracklet.presentation.menu.branchName as gitBranch
import kotlinx.coroutines.ExperimentalCoroutinesApi
import kotlinx.coroutines.FlowPreview
import kotlinx.coroutines.channels.Channel
import kotlinx.coroutines.delay
import kotlinx.coroutines.flow.MutableStateFlow
import kotlinx.coroutines.flow.SharingStarted
import kotlinx.coroutines.flow.collectLatest
import kotlinx.coroutines.flow.combine
import kotlinx.coroutines.flow.distinctUntilChanged
import kotlinx.coroutines.flow.first
import kotlinx.coroutines.flow.map
import kotlinx.coroutines.flow.mapNotNull
import kotlinx.coroutines.flow.receiveAsFlow
import kotlinx.coroutines.flow.stateIn
import kotlinx.coroutines.flow.update
import kotlinx.coroutines.launch

/** What lies over the page. */
sealed interface Overlay {
    /** The choices of one property. */
    data class Property(val property: IssueProperty) : Overlay

    /** The properties that are not set. */
    data object AddProperty : Overlay

    /** An emoji for the issue, or for one comment. */
    data class Reaction(val commentId: String?) : Overlay

    /** The title of a new sub-issue. */
    data class SubIssue(val title: String = "") : Overlay

    /** What a new relation says. */
    data object RelationKinds : Overlay

    /** The issue a new relation is with, searched by `words`. */
    data class Related(val kind: RelationKind, val words: String = "") : Overlay

    /** What can be done with one relation. */
    data class Relation(val id: String) : Overlay

    /** When to be reminded. */
    data object Remind : Overlay

    /** What one version of the description changed: the version's id. */
    data class Version(val id: String) : Overlay

    /** Choosing a file to attach. */
    data object Attach : Overlay

    /** The editor of the description. */
    data object Describe : Overlay

    /** What can be done with one comment: one's own is changed, another's reported. */
    data class CommentActions(val id: String) : Overlay

    /** Whether to delete it, which cannot be undone. */
    data class DeleteComment(val id: String) : Overlay

    /** The report of the comment `commentId`, or of the issue when null, written by `authorId`. */
    data class Report(
        val commentId: String?,
        val authorId: String,
        val reason: ReportReason? = null,
        val note: String = "",
        val busy: Boolean = false,
        val sent: Boolean = false,
        val failure: Failure? = null
    ) : Overlay

    /** Whether to block this person. */
    data class Block(val userId: String, val busy: Boolean = false, val failure: Failure? = null) : Overlay
}

/** What the person is doing on the page. */
data class Doing(
    val overlay: Overlay? = null,
    val comment: String = "",
    val replyTo: Comment? = null,
    /** The comment of one's own being rewritten in the bar. */
    val rewriting: Comment? = null,
    /** Who the bar's words name. */
    val mentions: List<Mention> = emptyList(),
    /** The title while it is being changed. */
    val title: String? = null
)

/** What was looked up for an overlay or a chip. */
data class Looked(
    val milestones: List<Milestone> = emptyList(),
    val reminder: Reminder? = null,
    /** Issues a relation may be made with. */
    val candidates: List<Issue> = emptyList(),
    /** The version of the description being looked at. */
    val version: VersionLook? = null
)

/** A version of the description, while it is asked for (`detail` null), and once it has come or failed. */
data class VersionLook(val id: String, val detail: DescriptionVersionDetail? = null, val failed: Boolean = false)

private data class Asking(val refreshing: Boolean = false, val failure: Failure? = null)

data class IssuePageState(
    val favorite: Boolean = false,
    val page: IssueDetail? = null,
    val directory: Directory? = null,
    val doing: Doing = Doing(),
    val looked: Looked = Looked(),
    val loading: Boolean = true,
    val refreshing: Boolean = false,
    val failure: Failure? = null,
    /** What the lists already keep of the issue: its name heads the page while the rest is asked for. */
    val opening: Issue? = null
)

/** Where the page sends the person, once. */
sealed interface PageEvent {
    /** The issue is gone from where it was: leave its page. */
    data object Leave : PageEvent

    data class Open(val issueId: String) : PageEvent

    /** An attached file, at an address the system can open. */
    data class Browse(val address: String) : PageEvent
}

/** What can be said on the page: comments and reactions. */
interface CommentingActions {
    fun writeComment(words: String)
    fun reply(to: Comment?)

    /** Rewrite one's own comment in the bar, or with null stop doing so. */
    fun rewriteComment(comment: Comment?)
    fun mention(person: Person)
    fun deleteComment(commentId: String)
    fun send()

    /** Put `emoji` on the issue or a comment, or take your own back. */
    fun react(commentId: String?, emoji: String)
}

/** Reporting what someone wrote, and blocking them. */
interface ModeratingActions {
    /** Open the report of the comment `commentId`, or of the issue when null. */
    fun askReport(commentId: String?, authorId: String)

    /** Ask whether to block this person. */
    fun askBlock(userId: String)

    /** What the open report says so far. */
    fun writeReport(reason: ReportReason?, note: String)
    fun sendReport()

    /** Block the person the open question is about. */
    fun block()
}

/** What can be done on the page. */
interface PageActions :
    CommentingActions,
    ModeratingActions {
    fun refresh()
    fun open(overlay: Overlay)
    fun close()
    fun edit(edit: IssueEdit)
    fun editTitle(title: String)

    /** The title was left: keep it if it changed and still says something. */
    fun saveTitle()

    /** File the sub-issue whose title the overlay holds. */
    fun addSubIssue()

    /** A sub-issue put at a place among the others, `index` of them before it. */
    fun moveChild(childId: String, index: Int) = Unit
    fun relate(other: Issue)
    fun unrelate(relationId: String)
    fun remind(at: Long, said: String)
    fun forgetReminder()
    fun duplicate()
    fun archive()
    fun delete()
    fun restore()
    fun openFile(attachmentId: String)
    fun attach(filename: String, bytes: ByteArray)
    fun announce(words: String)

    /** Keep the issue at hand, or let it go. */
    fun toggleFavorite()

    /** Follow the issue, or stop following it. */
    fun toggleSubscription()

    /** The address of the issue in the browser app, or null while it has none. */
    fun webAddress(): String?

    /** The git branch name of the issue; null while the server has not named it. */
    fun branchName(): String?
}

/** How long typing pauses before the server is searched. */
private const val PAUSE = 300L

/** How many issues are offered for a relation. */
private const val OFFERED = 20

/** The page of the issue `name`, an id or an identifier. */
@OptIn(ExperimentalCoroutinesApi::class, FlowPreview::class)
class IssuePageViewModel(private val name: String, private val from: PageSources) :
    ViewModel(),
    PageActions {
    private val doing = MutableStateFlow(Doing())
    private val looked = MutableStateFlow(Looked())
    private val asking = MutableStateFlow(Asking())
    private val events = Channel<PageEvent>(Channel.BUFFERED)

    /** Where the page sends the person; each is acted on once. */
    val leads = events.receiveAsFlow()

    private val shownPage = from.issues.detail(name)

    val state = combine(
        shownPage,
        from.directory.directory,
        doing,
        looked,
        asking
    ) { page, names, acts, found, asked ->
        IssuePageState(
            page = page,
            directory = names,
            doing = acts,
            looked = found,
            // Until something is kept, or asking for it failed: the answer reaches the database a
            // moment after the request ends.
            loading = page == null && asked.failure == null,
            refreshing = asked.refreshing,
            failure = asked.failure
        )
    }.combine(from.browse.favorites) { shown, kept ->
        val id = shown.page?.issue?.id
        shown.copy(favorite = kept.any { it.kind == FavoriteKind.Issue && it.id == id })
    }.combine(from.issues.known(listOf(name))) { shown, kept ->
        shown.copy(opening = kept[name])
    }.stateIn(viewModelScope, SharingStarted.WhileSubscribed(5_000), IssuePageState())

    init {
        // What was opened is offered again by search.
        viewModelScope.launch {
            val issue = shownPage.mapNotNull { it?.issue?.takeIf { issue -> issue.identifier.isNotEmpty() } }.first()
            val title = "${issue.identifier}: ${issue.title}"
            from.browse.viewed(Favorite(FavoriteKind.Issue, issue.id, title))
        }
        // A milestone's chip needs its name.
        viewModelScope.launch {
            shownPage.map { page -> page?.issue?.projectId?.takeIf { page.issue.milestoneId != null } }
                .distinctUntilChanged()
                .collectLatest { project -> if (project != null) lookMilestones(project) }
        }
        viewModelScope.launch {
            doing.map { (it.overlay as? Overlay.Related)?.words }
                .distinctUntilChanged()
                .collectLatest { words -> if (words != null) lookCandidates(words) }
        }
    }

    /** The page is in front: ask again if what is kept has aged. */
    fun shown() = ask(force = false)

    override fun refresh() {
        asking.update { it.copy(refreshing = true) }
        ask(force = true)
    }

    override fun open(overlay: Overlay) {
        doing.update { it.copy(overlay = overlay) }
        val issue = state.value.page?.issue ?: return
        if (overlay == Overlay.Property(IssueProperty.Milestone)) {
            issue.projectId?.let { viewModelScope.launch { lookMilestones(it) } }
        }
        if (overlay == Overlay.Remind) {
            looked.update { it.copy(reminder = null) }
            viewModelScope.launch {
                val reminder = attempted { from.actions.reminder(issue.id) }
                looked.update { it.copy(reminder = reminder) }
            }
        }
        if (overlay is Overlay.Version) viewModelScope.launch { lookVersion(issue.id, overlay.id) }
    }

    private suspend fun lookVersion(issueId: String, versionId: String) {
        looked.update { it.copy(version = VersionLook(versionId)) }
        val found = try {
            VersionLook(versionId, detail = from.actions.descriptionVersion(issueId, versionId))
        } catch (_: TrackletException) {
            // Only this sheet goes without it; the page stays as it was.
            VersionLook(versionId, failed = true)
        }
        looked.update { if (it.version?.id == versionId) it.copy(version = found) else it }
    }

    override fun close() = doing.update { it.copy(overlay = null) }

    override fun edit(edit: IssueEdit) = act { from.issues.edit(it.id, edit) }

    override fun editTitle(title: String) = doing.update { it.copy(title = title.replace("\n", " ")) }

    override fun saveTitle() {
        val typed = doing.value.title?.trim() ?: return
        doing.update { it.copy(title = null) }
        val issue = state.value.page?.issue ?: return
        if (typed.isNotEmpty() && typed != issue.title) edit(IssueEdit.Title(typed))
    }

    override fun writeComment(words: String) = doing.update { it.copy(comment = words) }

    override fun reply(to: Comment?) = doing.update {
        // Leaving a rewrite also leaves its words.
        it.copy(replyTo = to, rewriting = null, comment = if (it.rewriting == null) it.comment else "")
    }

    override fun rewriteComment(comment: Comment?) = doing.update {
        it.copy(
            overlay = null,
            rewriting = comment,
            replyTo = null,
            comment = comment?.lines?.asDraft().orEmpty(),
            mentions = emptyList()
        )
    }

    override fun mention(person: Person) = doing.update {
        it.copy(mentions = (it.mentions + Mention(person.name, person.id)).distinct())
    }

    override fun deleteComment(commentId: String) {
        close()
        if (doing.value.rewriting?.id == commentId) rewriteComment(null)
        act { from.issues.deleteComment(it.id, commentId) }
    }

    override fun send() {
        val now = doing.value
        if (now.comment.isBlank() || state.value.page == null) return
        // Cleared at once: the comment shows in the page, marked until the server has it.
        doing.update { it.copy(comment = "", replyTo = null, rewriting = null, mentions = emptyList()) }
        val rewritten = now.rewriting
        val lines = mentioning(rewrite(rewritten?.lines.orEmpty(), now.comment), now.mentions)
        if (rewritten == null) {
            // A reply to a reply answers the thread.
            act { from.issues.comment(it.id, lines, now.replyTo?.parentId ?: now.replyTo?.id) }
        } else if (lines != rewritten.lines) {
            act { from.issues.editComment(it.id, rewritten.id, lines) }
        }
    }

    override fun react(commentId: String?, emoji: String) {
        val page = state.value.page ?: return
        val reactions = if (commentId == null) {
            page.reactions
        } else {
            page.comments.firstOrNull { it.id == commentId }?.reactions.orEmpty()
        }
        val mine = reactions.any { it.emoji == emoji && it.mine }
        close()
        act { from.issues.react(it.id, emoji, !mine, commentId) }
    }

    override fun askReport(commentId: String?, authorId: String) = open(Overlay.Report(commentId, authorId))

    override fun askBlock(userId: String) = open(Overlay.Block(userId))

    override fun writeReport(reason: ReportReason?, note: String) = reporting {
        it.copy(reason = reason, note = note.take(REPORT_NOTE_LIMIT), failure = null)
    }

    override fun sendReport() {
        val report = doing.value.overlay as? Overlay.Report ?: return
        val reason = report.reason ?: return
        val issue = state.value.page?.issue ?: return
        if (report.busy) return
        reporting { it.copy(busy = true, failure = null) }
        viewModelScope.launch {
            try {
                from.moderation.report(issue.id, report.commentId, reason, report.note)
                reporting { it.copy(busy = false, sent = true) }
            } catch (failed: TrackletException) {
                reporting { it.copy(busy = false, failure = failed.failure) }
            }
        }
    }

    override fun block() {
        val asked = doing.value.overlay as? Overlay.Block ?: return
        if (asked.busy) return
        blocking { it.copy(busy = true, failure = null) }
        viewModelScope.launch {
            try {
                from.moderation.setBlocked(asked.userId, true)
                doing.update { if (it.overlay is Overlay.Block) it.copy(overlay = null) else it }
            } catch (failed: TrackletException) {
                blocking { it.copy(busy = false, failure = failed.failure) }
            }
        }
    }

    /** Change the report if it is still the one on the page. */
    private fun reporting(change: (Overlay.Report) -> Overlay.Report) = doing.update {
        val report = it.overlay as? Overlay.Report ?: return@update it
        it.copy(overlay = change(report))
    }

    private fun blocking(change: (Overlay.Block) -> Overlay.Block) = doing.update {
        val asked = it.overlay as? Overlay.Block ?: return@update it
        it.copy(overlay = change(asked))
    }

    override fun addSubIssue() {
        val title = (doing.value.overlay as? Overlay.SubIssue)?.title?.trim().orEmpty()
        if (title.isEmpty()) return
        close()
        act { parent ->
            from.issues.create(
                NewIssue(parent.teamId, title, projectId = parent.projectId, parentId = parent.id)
            )
        }
    }

    override fun moveChild(childId: String, index: Int) {
        val children = state.value.page?.children?.map { it.id } ?: return
        if (childId !in children) return
        val others = children - childId
        viewModelScope.launch {
            attempted { from.actions.place(childId, others, index.coerceIn(0, others.size)) }
            refresh()
        }
    }

    override fun relate(other: Issue) {
        val kind = (doing.value.overlay as? Overlay.Related)?.kind ?: return
        close()
        val link = IssueLink(other.id, other.identifier, other.title, other.stateId)
        act { from.actions.relate(it.id, kind, link) }
    }

    override fun unrelate(relationId: String) {
        close()
        act { from.actions.unrelate(it.id, relationId) }
    }

    override fun remind(at: Long, said: String) {
        close()
        act {
            from.actions.remind(it.id, at)
            announce(SharedWords.pageReminderSet(said.lowercase()))
        }
    }

    override fun forgetReminder() {
        val reminder = looked.value.reminder ?: return
        close()
        act {
            from.actions.forgetReminder(it.id, reminder.id)
            announce(SharedWords.pageReminderRemoved)
        }
    }

    override fun duplicate() = act { issue ->
        val copy = attempted { from.actions.duplicate(issue.id) }
        if (copy != null) events.send(PageEvent.Open(copy))
    }

    override fun archive() = act { issue ->
        from.actions.archive(issue.id, true)
        from.announcements.say(
            Announcement(SharedWords.saidArchived(issue.identifier), SharedWords.saidUndo) {
                from.actions.archive(issue.id, false)
            }
        )
        events.send(PageEvent.Leave)
    }

    override fun delete() = act { issue ->
        from.actions.trash(issue.id, true)
        from.announcements.say(
            Announcement(SharedWords.saidDeleted(issue.identifier), SharedWords.saidUndo) {
                from.actions.trash(issue.id, false)
            }
        )
        events.send(PageEvent.Leave)
    }

    override fun restore() = act { from.actions.trash(it.id, false) }

    override fun openFile(attachmentId: String) {
        viewModelScope.launch {
            val address = from.media.address("attachment:$attachmentId")
            if (address == null) {
                announce(SharedWords.pageNoFileOffline)
            } else {
                events.send(PageEvent.Browse(address))
            }
        }
    }

    override fun attach(filename: String, bytes: ByteArray) = act { issue ->
        try {
            from.issues.attach(issue.id, filename, bytes)
        } catch (failed: TrackletException) {
            asking.update { it.copy(failure = failed.failure) }
        }
    }

    override fun announce(words: String) = from.announcements.say(Announcement(words))

    override fun toggleFavorite() = act { issue ->
        // The identifier first and a space after it, as the browser app writes and reads it.
        val name = "${issue.identifier} ${issue.title}"
        from.browse.toggleFavorite(Favorite(FavoriteKind.Issue, issue.id, name))
    }

    override fun toggleSubscription() {
        val page = state.value.page ?: return
        act { from.actions.subscribe(it.id, !page.subscribed) }
    }

    override fun webAddress(): String? {
        val issue = state.value.page?.issue?.takeIf { it.identifier.isNotEmpty() } ?: return null
        val workspace = from.session.workspaceSlug ?: return null
        return "${from.session.server}/app/$workspace/issue/${issue.identifier}"
    }

    override fun branchName(): String? {
        val issue = state.value.page?.issue?.takeIf { it.identifier.isNotEmpty() } ?: return null
        val me = state.value.directory?.let { it.person(it.myId) }?.name.orEmpty()
        return gitBranch(me, issue.identifier, issue.title)
    }

    /** Do something to the issue of the page, if it is known. */
    private fun act(what: suspend (Issue) -> Unit) {
        val issue = state.value.page?.issue ?: return
        viewModelScope.launch { what(issue) }
    }

    /** What needs the server now: its failure is said, and gives nothing. */
    private suspend fun <T> attempted(request: suspend () -> T): T? = try {
        request()
    } catch (failed: TrackletException) {
        asking.update { it.copy(failure = failed.failure) }
        null
    }

    private suspend fun lookMilestones(project: String) {
        val found = try {
            from.actions.milestones(project)
        } catch (_: TrackletException) {
            // Without them the chip and the card say less; nothing else is lost.
            emptyList()
        }
        looked.update { it.copy(milestones = found) }
    }

    private suspend fun lookCandidates(words: String) {
        val kept = from.issues.searchKept(words)
        offer(kept)
        if (words.isBlank()) return
        delay(PAUSE)
        try {
            offer(from.issues.search(words))
        } catch (_: TrackletException) {
            // What the phone keeps is offered.
        }
    }

    private fun offer(found: List<Issue>) {
        val page = state.value.page
        val taken = page?.relations.orEmpty().mapTo(mutableSetOf()) { it.issue.id }
        page?.issue?.id?.let(taken::add)
        looked.update { it.copy(candidates = found.filterNot { issue -> issue.id in taken }.take(OFFERED)) }
    }

    private fun ask(force: Boolean) {
        viewModelScope.launch {
            val failure = try {
                from.issues.refreshDetail(name, force)
                null
            } catch (failed: TrackletException) {
                failed.failure
            }
            asking.value = Asking(refreshing = false, failure = failure)
        }
    }
}
