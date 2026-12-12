package app.tavren.tracklet.feature.issues.describe

import androidx.lifecycle.ViewModel
import androidx.lifecycle.viewModelScope
import app.tavren.tracklet.data.DirectoryRepository
import app.tavren.tracklet.data.Drafts
import app.tavren.tracklet.data.IssueRepository
import app.tavren.tracklet.model.Description
import app.tavren.tracklet.model.Failure
import app.tavren.tracklet.model.Mention
import app.tavren.tracklet.model.Person
import app.tavren.tracklet.model.TextDraft
import app.tavren.tracklet.model.TrackletException
import app.tavren.tracklet.model.asDraft
import app.tavren.tracklet.model.mentioning
import app.tavren.tracklet.model.rewrite
import kotlinx.coroutines.Job
import kotlinx.coroutines.delay
import kotlinx.coroutines.flow.MutableStateFlow
import kotlinx.coroutines.flow.SharingStarted
import kotlinx.coroutines.flow.combine
import kotlinx.coroutines.flow.filterNotNull
import kotlinx.coroutines.flow.first
import kotlinx.coroutines.flow.map
import kotlinx.coroutines.flow.stateIn
import kotlinx.coroutines.flow.update
import kotlinx.coroutines.launch

data class DescriptionState(
    /** Null while the text is being opened. */
    val text: String? = null,
    val people: List<Person> = emptyList(),
    val saving: Boolean = false,
    val failure: Failure? = null,
    /** How the text reads now, when someone else changed it since this edit began. */
    val theirs: Description? = null,
    /** What is shown was written earlier and never saved. */
    val restored: Boolean = false,
    /** Nothing more to do: the editor closes. */
    val done: Boolean = false
)

/** What can be done in the editor. */
interface DescriptionActions {
    fun type(text: String)
    fun mention(person: Person)
    fun save()

    /** Save what is written here over what someone else saved meanwhile. */
    fun replaceTheirs()

    /** Give up what is written here and edit what someone else saved. */
    fun takeTheirs()

    /** Throw away what is written and not saved. */
    fun discard()

    /** Leave, keeping what is written for next time. */
    fun close()
}

/** How long typing pauses before the draft is written down. */
private const val KEEP_PAUSE = 300L

/** The description of the issue `name`, an id or an identifier, being rewritten. */
class DescriptionViewModel(
    private val name: String,
    private val issues: IssueRepository,
    private val drafts: Drafts,
    directory: DirectoryRepository
) : ViewModel(),
    DescriptionActions {
    private val editing = MutableStateFlow(DescriptionState())

    val state = combine(editing, directory.directory.map { it?.members().orEmpty() }) { now, people ->
        now.copy(people = people)
    }.stateIn(viewModelScope, SharingStarted.Eagerly, DescriptionState())

    private var issueId = ""

    /** The text the edit started from: what was not retyped keeps its look. */
    private var base = Description()

    /** The version a save replaces: the base's, until a conflict is settled. */
    private var replacing = ""
    private var mentions = emptyList<Mention>()
    private var keeping: Job? = null

    private val draftName get() = "description:$issueId"

    /** Begin editing, from what was left unsaved if there is any. */
    fun open() {
        editing.value = DescriptionState()
        viewModelScope.launch {
            val page = issues.detail(name).filterNotNull().first()
            issueId = page.issue.id
            base = page.description
            replacing = base.version
            val current = base.lines.asDraft()
            val draft = drafts.text(draftName)?.takeIf { it.text != current }
            mentions = draft?.mentions.orEmpty()
            editing.value = DescriptionState(
                text = draft?.text ?: current,
                restored = draft != null,
                theirs = base.takeIf { draft != null && draft.base != base.version }
            )
        }
    }

    override fun type(text: String) {
        editing.update { it.copy(text = text, failure = null) }
        keeping?.cancel()
        keeping = viewModelScope.launch {
            delay(KEEP_PAUSE)
            keep()
        }
    }

    override fun mention(person: Person) {
        mentions = (mentions + Mention(person.name, person.id)).distinct()
    }

    override fun save() {
        val text = editing.value.text ?: return
        if (editing.value.saving) return
        // Left as it was: there is nothing to say to the server.
        if (text == base.lines.asDraft() && replacing == base.version) return finish()
        editing.update { it.copy(saving = true, failure = null) }
        keeping?.cancel()
        viewModelScope.launch {
            keep()
            try {
                issues.saveDescription(issueId, mentioning(rewrite(base.lines, text), mentions), replacing)
                finish()
            } catch (failed: TrackletException) {
                val failure = failed.failure
                editing.update {
                    if (failure is Failure.Conflict) {
                        it.copy(saving = false, theirs = failure.current)
                    } else {
                        it.copy(saving = false, failure = failure)
                    }
                }
            }
        }
    }

    override fun replaceTheirs() {
        replacing = editing.value.theirs?.version ?: return
        editing.update { it.copy(theirs = null) }
        save()
    }

    override fun takeTheirs() {
        val theirs = editing.value.theirs ?: return
        base = theirs
        replacing = theirs.version
        mentions = emptyList()
        keeping?.cancel()
        editing.value = DescriptionState(text = theirs.lines.asDraft())
        viewModelScope.launch { drafts.keepText(draftName, null) }
    }

    override fun discard() = finish()

    override fun close() {
        keeping?.cancel()
        viewModelScope.launch {
            keep()
            editing.update { it.copy(done = true) }
        }
    }

    private fun finish() {
        keeping?.cancel()
        viewModelScope.launch {
            drafts.keepText(draftName, null)
            editing.update { it.copy(saving = false, done = true) }
        }
    }

    private suspend fun keep() {
        val text = editing.value.text ?: return
        // Words that say what is already saved are not a draft.
        val draft = TextDraft(text, base.version, mentions).takeIf { text != base.lines.asDraft() }
        drafts.keepText(draftName, draft)
    }
}
