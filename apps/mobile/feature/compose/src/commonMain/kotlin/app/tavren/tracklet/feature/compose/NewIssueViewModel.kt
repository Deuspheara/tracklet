package app.tavren.tracklet.feature.compose

import androidx.lifecycle.ViewModel
import androidx.lifecycle.viewModelScope
import app.tavren.tracklet.data.Announcement
import app.tavren.tracklet.data.DirectoryRepository
import app.tavren.tracklet.data.IssueRepository
import app.tavren.tracklet.model.ATTACHMENT_BYTES_MAX
import app.tavren.tracklet.model.ATTACHMENT_REFUSED_EMPTY
import app.tavren.tracklet.model.ATTACHMENT_REFUSED_KIND
import app.tavren.tracklet.model.ATTACHMENT_REFUSED_SIZE
import app.tavren.tracklet.model.Directory
import app.tavren.tracklet.model.Failure
import app.tavren.tracklet.model.Issue
import app.tavren.tracklet.model.IssueEdit
import app.tavren.tracklet.model.Mention
import app.tavren.tracklet.model.NewIssue
import app.tavren.tracklet.model.Person
import app.tavren.tracklet.model.Priority
import app.tavren.tracklet.model.SharedContent
import app.tavren.tracklet.model.Team
import app.tavren.tracklet.model.TrackletException
import app.tavren.tracklet.model.applyTo
import app.tavren.tracklet.model.asIssue
import app.tavren.tracklet.model.contentTypeFor
import app.tavren.tracklet.model.mentioning
import app.tavren.tracklet.model.rewrite
import app.tavren.tracklet.presentation.IssueProperty
import app.tavren.tracklet.presentation.SharedWords
import kotlin.uuid.ExperimentalUuidApi
import kotlin.uuid.Uuid
import kotlinx.coroutines.Job
import kotlinx.coroutines.flow.MutableStateFlow
import kotlinx.coroutines.flow.SharingStarted
import kotlinx.coroutines.flow.combine
import kotlinx.coroutines.flow.stateIn
import kotlinx.coroutines.flow.update
import kotlinx.coroutines.launch

data class NewIssueState(
    val directory: Directory? = null,
    val teams: List<Team> = emptyList(),
    val team: Team? = null,
    /** The draft as an issue, which the pickers read. */
    val issue: Issue = blank,
    val description: String = "",
    val subIssues: List<String> = emptyList(),
    val files: List<DraftFile> = emptyList(),
    val picking: IssueProperty? = null,
    /** Choosing where a file comes from. */
    val attaching: Boolean = false,
    val busy: Boolean = false,
    val failure: Failure? = null,
    /** The issue was filed: close the sheet. */
    val created: Boolean = false
) {
    val title: String get() = issue.title
    val canCreate: Boolean get() = team != null && title.isNotBlank() && !busy && !created

    /** Something was written or chosen that discarding would lose. */
    val written: Boolean
        get() = title.isNotEmpty() || description.isNotEmpty() || subIssues.isNotEmpty() || files.isNotEmpty()
}

private val blank = Issue(
    id = "",
    identifier = "",
    title = "",
    teamId = "",
    stateId = "",
    priority = Priority.None
)

private data class Draft(
    val teamId: String? = null,
    val issue: Issue = blank,
    val description: String = "",
    val mentions: List<Mention> = emptyList(),
    val subIssues: List<String> = emptyList(),
    val files: List<DraftFile> = emptyList(),
    val picking: IssueProperty? = null,
    val attaching: Boolean = false,
    val busy: Boolean = false,
    val failure: Failure? = null,
    val created: Boolean = false
)

sealed interface NewIssueEvent {
    data class TeamChosen(val team: Team) : NewIssueEvent
    data class TitleChanged(val value: String) : NewIssueEvent
    data class DescriptionChanged(val value: String) : NewIssueEvent
    data class Mentioned(val person: Person) : NewIssueEvent
    data class Pick(val property: IssueProperty?) : NewIssueEvent
    data class Edit(val edit: IssueEdit) : NewIssueEvent
    data object SubIssueAdded : NewIssueEvent
    data class SubIssueChanged(val index: Int, val title: String) : NewIssueEvent
    data class SubIssueRemoved(val index: Int) : NewIssueEvent
    data class Attaching(val choosing: Boolean) : NewIssueEvent
    class FilePicked(val name: String, val bytes: ByteArray) : NewIssueEvent
    data class FileRemoved(val id: String) : NewIssueEvent

    /** Throw the draft away. */
    data object Discard : NewIssueEvent
    data object Create : NewIssueEvent
}

/**
 * The draft of a new issue. It is kept on the phone while it is written, so that closing the sheet
 * or the app loses nothing, and cleared once filed. Filing keeps it on the phone and sends it when
 * it can, so it works without a network.
 */
class NewIssueViewModel(
    private val issues: IssueRepository,
    directory: DirectoryRepository,
    private val kept: KeptDrafts
) : ViewModel() {
    private val draft = MutableStateFlow(Draft())
    private var keeping: Job? = null

    val state = combine(draft, directory.directory) { held, names ->
        val teams = names?.myTeams.orEmpty()
        val team = teams.firstOrNull { it.id == held.teamId } ?: teams.firstOrNull()
        val issue = held.issue.copy(
            teamId = team?.id.orEmpty(),
            stateId = held.issue.stateId.ifEmpty { team?.startingState?.id.orEmpty() }
        )
        NewIssueState(
            directory = names,
            teams = teams,
            team = team,
            issue = issue,
            description = held.description,
            subIssues = held.subIssues,
            files = held.files,
            picking = held.picking,
            attaching = held.attaching,
            busy = held.busy,
            failure = held.failure,
            created = held.created
        )
    }.stateIn(viewModelScope, SharingStarted.Eagerly, NewIssueState())

    init {
        viewModelScope.launch {
            val saved = kept.read()
            // Anything typed while it was being read is newer.
            if (saved != null) draft.update { if (it == Draft()) saved.asDraft() else it }
            // What was shared with the app goes into the draft, after what it already held.
            kept.shares.waiting.collect { waiting -> if (waiting.isNotEmpty()) kept.shares.take().forEach(::receive) }
        }
    }

    private fun receive(shared: SharedContent) {
        val (title, text) = shared.asIssue()
        write { held ->
            val untitled = held.issue.title.isBlank()
            // A second title has nowhere to go but the description.
            val added = listOf(title.takeIf { !untitled }.orEmpty(), text).filter { it.isNotBlank() }
            held.copy(
                issue = if (untitled) held.issue.copy(title = title) else held.issue,
                description = (listOf(held.description).filter { it.isNotBlank() } + added).joinToString("\n"),
                // A draft already filed is not added to: what arrives starts the next.
                created = false
            )
        }
        shared.files.forEach { pick(it.name, it.bytes) }
    }

    /** The sheet closed after filing: the next one starts empty, on the same team. */
    fun sent() {
        draft.update { Draft(teamId = it.teamId) }
    }

    /** What a picked file holds, for its thumbnail; null when it cannot be read. */
    suspend fun fileBytes(id: String): ByteArray? = try {
        kept.file(id)
    } catch (_: TrackletException) {
        null
    }

    fun on(event: NewIssueEvent) {
        when (event) {
            is NewIssueEvent.Pick -> draft.update { it.copy(picking = event.property) }
            is NewIssueEvent.Attaching -> draft.update { it.copy(attaching = event.choosing) }
            is NewIssueEvent.FilePicked -> pick(event.name, event.bytes)
            is NewIssueEvent.FileRemoved -> remove(event.id)
            NewIssueEvent.Discard -> discard()
            NewIssueEvent.Create -> create()
            else -> write { written(it, event) }
        }
    }

    /** `held` once the words or choices of `event` are in it. */
    private fun written(held: Draft, event: NewIssueEvent): Draft = when (event) {
        // Statuses, labels and cycles belong to a team: they do not come along.
        is NewIssueEvent.TeamChosen -> held.copy(
            teamId = event.team.id,
            issue = held.issue.copy(stateId = "", labelIds = emptyList(), cycleId = null, estimate = null)
        )

        is NewIssueEvent.TitleChanged ->
            held.copy(issue = held.issue.copy(title = event.value.replace("\n", " ")))

        is NewIssueEvent.DescriptionChanged -> held.copy(description = event.value)

        is NewIssueEvent.Mentioned ->
            held.copy(mentions = (held.mentions + Mention(event.person.name, event.person.id)).distinct())

        is NewIssueEvent.Edit -> held.copy(issue = event.edit.applyTo(held.issue))

        NewIssueEvent.SubIssueAdded -> held.copy(subIssues = held.subIssues + "")

        is NewIssueEvent.SubIssueChanged -> held.copy(
            subIssues = held.subIssues.mapIndexed { index, title ->
                if (index == event.index) event.title.replace("\n", " ") else title
            }
        )

        is NewIssueEvent.SubIssueRemoved ->
            held.copy(subIssues = held.subIssues.filterIndexed { index, _ -> index != event.index })

        else -> held
    }

    /** Change the draft, and write it down. */
    private fun write(change: (Draft) -> Draft) {
        draft.update(change)
        keeping?.cancel()
        keeping = viewModelScope.launch { kept.write(draft.value.asKept()) }
    }

    @OptIn(ExperimentalUuidApi::class)
    private fun pick(name: String, bytes: ByteArray) {
        val refusal = when {
            contentTypeFor(name) == null -> ATTACHMENT_REFUSED_KIND
            bytes.isEmpty() -> ATTACHMENT_REFUSED_EMPTY
            bytes.size > ATTACHMENT_BYTES_MAX -> ATTACHMENT_REFUSED_SIZE
            else -> null
        }
        if (refusal != null) {
            draft.update { it.copy(failure = Failure.Refused(refusal)) }
            return
        }
        val file = DraftFile(Uuid.random().toString(), name, bytes.size.toLong())
        viewModelScope.launch {
            attempt {
                kept.keepFile(file.id, bytes)
                write { it.copy(files = it.files + file, failure = null) }
            }
        }
    }

    private fun remove(id: String) {
        write { held -> held.copy(files = held.files.filterNot { it.id == id }) }
        viewModelScope.launch { attempt { kept.dropFile(id) } }
    }

    private fun discard() {
        val files = draft.value.files
        keeping?.cancel()
        draft.update { Draft(teamId = it.teamId) }
        viewModelScope.launch {
            attempt {
                files.forEach { kept.dropFile(it.id) }
                kept.write(null)
            }
        }
    }

    @OptIn(ExperimentalUuidApi::class)
    private fun create() {
        val now = state.value
        val team = now.team ?: return
        if (!now.canCreate) return
        val mentions = draft.value.mentions
        draft.update { it.copy(busy = true, failure = null) }
        viewModelScope.launch {
            val filed = attempt {
                val id = issues.create(now.toNewIssue(team, Uuid.random().toString(), mentions))
                // Queued after the issue, so that it exists when they arrive.
                now.files.forEach { file ->
                    kept.file(file.id)?.let { issues.attach(id, file.name, it) }
                    kept.dropFile(file.id)
                }
                keeping?.cancel()
                kept.write(null)
                kept.announcements.say(
                    Announcement(SharedWords.composeFiled, SharedWords.composeView) {
                        kept.links.show(id)
                    }
                )
            }
            draft.update { it.copy(busy = false, created = filed) }
        }
    }

    /** False when what was asked failed, which the sheet then says. */
    private suspend fun attempt(what: suspend () -> Unit): Boolean = try {
        what()
        true
    } catch (failed: TrackletException) {
        draft.update { it.copy(failure = failed.failure) }
        false
    }

    private fun NewIssueState.toNewIssue(team: Team, id: String, mentions: List<Mention>) = NewIssue(
        teamId = team.id,
        title = title.trim(),
        id = id,
        lines = mentioning(rewrite(emptyList(), description.trimEnd()), mentions),
        stateId = issue.stateId.ifEmpty { null },
        priority = issue.priority,
        assigneeId = issue.assigneeId,
        delegateId = issue.delegateId,
        labelIds = issue.labelIds,
        projectId = issue.projectId,
        estimate = issue.estimate,
        dueOn = issue.dueOn,
        subIssues = subIssues.map { it.trim() }.filter { it.isNotEmpty() }
    )

    private fun Draft.asKept() = KeptDraft(teamId, issue, description, mentions, subIssues, files)

    private fun KeptDraft.asDraft() = Draft(
        teamId = teamId,
        issue = issue,
        description = description,
        mentions = mentions,
        subIssues = subIssues,
        files = files
    )
}
