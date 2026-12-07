package app.tavren.tracklet.feature.issues.documents

import androidx.lifecycle.ViewModel
import androidx.lifecycle.viewModelScope
import app.tavren.tracklet.data.Announcement
import app.tavren.tracklet.data.Announcements
import app.tavren.tracklet.data.DirectoryRepository
import app.tavren.tracklet.data.DocumentsRepository
import app.tavren.tracklet.model.Document
import app.tavren.tracklet.model.Failure
import app.tavren.tracklet.model.Mention
import app.tavren.tracklet.model.Person
import app.tavren.tracklet.model.TrackletException
import app.tavren.tracklet.model.asDraft
import app.tavren.tracklet.model.mentioning
import app.tavren.tracklet.model.rewrite
import app.tavren.tracklet.presentation.now
import kotlinx.coroutines.flow.MutableStateFlow
import kotlinx.coroutines.flow.StateFlow
import kotlinx.coroutines.flow.filterNotNull
import kotlinx.coroutines.flow.update
import kotlinx.coroutines.launch

/** A document being rewritten. */
data class DocumentEdit(
    val title: String,
    val text: String,
    /** The document as the edit began, or as it read when someone else's change was seen. */
    val from: Document,
    val saving: Boolean = false,
    val failure: Failure? = null,
    /** Someone changed the text since the edit began: saving again replaces their change. */
    val conflict: Boolean = false
)

data class DocumentsState(
    val documents: List<Document> = emptyList(),
    /** The names of the teams, by id. */
    val teams: Map<String, String> = emptyMap(),
    val people: List<Person> = emptyList(),
    /** Nothing has arrived yet. */
    val loading: Boolean = true,
    val failure: Failure? = null,
    /** The team whose documents are listed; none lists all. */
    val team: String? = null,
    val open: String? = null,
    val edit: DocumentEdit? = null
) {
    val opened: Document? get() = documents.firstOrNull { it.id == open }

    /** What is listed: the documents, then the templates. */
    val listed: List<Document> get() = documents.filter { team == null || it.teamId == team }.sortedBy { it.template }

    /** Where a document lives, in words. */
    fun place(document: Document): String = teams[document.teamId] ?: "Workspace"
}

/** The documents of the workspace: a list, a page for each, and their writing. */
class DocumentsViewModel(
    private val documents: DocumentsRepository,
    directory: DirectoryRepository,
    private val announcements: Announcements
) : ViewModel() {
    private val shown = MutableStateFlow(DocumentsState())
    val state: StateFlow<DocumentsState> = shown
    private var mentions = emptyList<Mention>()

    init {
        viewModelScope.launch {
            directory.directory.filterNotNull().collect { known ->
                shown.update {
                    it.copy(teams = known.teams.associate { team -> team.id to team.name }, people = known.people)
                }
            }
        }
        refresh()
    }

    fun refresh() {
        shown.update { it.copy(failure = null) }
        viewModelScope.launch {
            try {
                load()
            } catch (failed: TrackletException) {
                shown.update { it.copy(loading = false, failure = failed.failure) }
            }
        }
    }

    private suspend fun load() {
        val all = documents.documents()
        shown.update { now ->
            now.copy(
                documents = all,
                loading = false,
                open = now.open.takeIf { id ->
                    all.any {
                        it.id ==
                            id
                    }
                }
            )
        }
    }

    fun filter(team: String?) = shown.update { it.copy(team = team) }

    fun show(id: String?) = shown.update { it.copy(open = id, edit = null) }

    /** Make an empty document on the team being looked at, and begin writing it. */
    fun create() {
        viewModelScope.launch {
            try {
                val id = documents.create(shown.value.team, now())
                load()
                shown.update { it.copy(open = id) }
                edit()
            } catch (_: TrackletException) {
                announcements.say(Announcement("The document was not made"))
            }
        }
    }

    fun edit() {
        val document = shown.value.opened ?: return
        mentions = emptyList()
        shown.update { it.copy(edit = DocumentEdit(document.title, document.text.lines.asDraft(), document)) }
    }

    fun retitle(title: String) = change { it.copy(title = title, failure = null) }

    fun type(text: String) = change { it.copy(text = text, failure = null) }

    fun mention(person: Person) {
        mentions = (mentions + Mention(person.name, person.id)).distinct()
    }

    fun cancel() = shown.update { it.copy(edit = null) }

    /** Keep what is written; if someone else changed the text meanwhile, the next save replaces theirs. */
    fun save() {
        val writing = shown.value.edit ?: return
        if (writing.saving) return
        val title = writing.title.trim().takeIf { it != writing.from.title }
        val text = writing.text.takeIf { it != writing.from.text.lines.asDraft() }
        if (title == null && text == null) return cancel()
        change { it.copy(saving = true, failure = null) }
        viewModelScope.launch {
            try {
                val lines = text?.let { mentioning(rewrite(writing.from.text.lines, it), mentions) }
                documents.save(writing.from.id, title, lines, writing.from.text.version)
                load()
                shown.update { it.copy(edit = null) }
            } catch (failed: TrackletException) {
                if (failed.failure is Failure.Conflict) {
                    conflicted(writing)
                } else {
                    change { it.copy(saving = false, failure = failed.failure) }
                }
            }
        }
    }

    /** Ask for the text again; what is written stays, over what is there now. */
    private suspend fun conflicted(writing: DocumentEdit) {
        val now = try {
            documents.documents().also { all -> shown.update { it.copy(documents = all) } }
                .firstOrNull { it.id == writing.from.id }
        } catch (_: TrackletException) {
            null
        }
        change { it.copy(saving = false, conflict = true, from = now ?: it.from) }
    }

    /** Set the open document aside. */
    fun archive() {
        val id = shown.value.open ?: return
        show(null)
        viewModelScope.launch {
            try {
                documents.archive(id, now())
                load()
            } catch (_: TrackletException) {
                announcements.say(Announcement("The document was not archived"))
            }
        }
    }

    private fun change(how: (DocumentEdit) -> DocumentEdit) = shown.update { now ->
        now.copy(edit = now.edit?.let(how))
    }
}
