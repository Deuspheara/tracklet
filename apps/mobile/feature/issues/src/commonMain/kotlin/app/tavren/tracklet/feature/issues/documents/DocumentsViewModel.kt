package app.tavren.tracklet.feature.issues.documents

import androidx.lifecycle.ViewModel
import androidx.lifecycle.viewModelScope
import app.tavren.tracklet.data.Announcement
import app.tavren.tracklet.data.Announcements
import app.tavren.tracklet.data.DirectoryRepository
import app.tavren.tracklet.data.DocumentsRepository
import app.tavren.tracklet.model.Document
import app.tavren.tracklet.model.DocumentComment
import app.tavren.tracklet.model.DocumentVersion
import app.tavren.tracklet.model.Failure
import app.tavren.tracklet.model.Mention
import app.tavren.tracklet.model.Person
import app.tavren.tracklet.model.TrackletException
import app.tavren.tracklet.model.asDraft
import app.tavren.tracklet.model.mentioning
import app.tavren.tracklet.model.rewrite
import app.tavren.tracklet.presentation.SharedWords
import app.tavren.tracklet.presentation.now
import app.tavren.tracklet.presentation.said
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

/** What the page shows beside the text. */
enum class DocPanel { Comments, Versions }

/** A comment on a passage and the replies to it, the oldest first. */
data class DocThread(val root: DocumentComment, val replies: List<DocumentComment>)

/** A passage of the text, as a comment can be about it. */
data class Passage(val quote: String, val offset: Long)

/** A comment being written: about a passage, or a reply to the thread `parent`. */
data class Composing(val parent: String? = null, val passage: Passage? = null)

/** The passages of a document, a line each, with where each began in its plain text. */
fun Document.passages(): List<Passage> {
    var offset = 0L
    return text.lines.mapNotNull { line ->
        val words = line.spans.joinToString("") { it.text }
        val passage = Passage(words.take(QUOTE_MAX), offset).takeIf { words.isNotBlank() }
        offset += words.length + 1
        passage
    }
}

private const val QUOTE_MAX = 500

/** The filter that lists only the documents no team has. */
const val WORKSPACE_ONLY = ""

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
    val edit: DocumentEdit? = null,
    val panel: DocPanel? = null,
    val comments: List<DocumentComment> = emptyList(),
    val versions: List<DocumentVersion> = emptyList(),
    /** The version whose text is shown in place of the document's. */
    val previewing: String? = null,
    val composing: Composing? = null,
    /** The panel's list is being asked for. */
    val panelLoading: Boolean = false
) {
    val threads: List<DocThread>
        get() = comments.filter { it.parentId == null }.map { root ->
            DocThread(root, comments.filter { it.parentId == root.id })
        }

    val preview: DocumentVersion? get() = versions.firstOrNull { it.id == previewing }

    val opened: Document? get() = documents.firstOrNull { it.id == open }

    /** What is listed: the documents, then the templates. */
    val listed: List<Document>
        get() = documents
            .filter { team == null || it.teamId.orEmpty() == team }
            .sortedBy { it.template }

    /** Who wrote something, by name. */
    fun author(id: String): String = people.firstOrNull { it.id == id }?.name ?: SharedWords.noticeSomeone

    /** Where a document lives, in words. */
    fun place(document: Document): String = teams[document.teamId] ?: SharedWords.navWorkspace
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

    fun show(id: String?) = shown.update {
        it.copy(
            open = id,
            edit = null,
            panel = null,
            comments = emptyList(),
            versions = emptyList(),
            previewing = null,
            composing = null
        )
    }

    /** Show a panel beside the text, asking for what it lists; the same one again closes it. */
    fun panel(which: DocPanel?) {
        val id = shown.value.open ?: return
        val next = which.takeIf { it != shown.value.panel }
        shown.update { it.copy(panel = next, previewing = null, composing = null, panelLoading = next != null) }
        if (next != null) viewModelScope.launch { loadPanel(id, next) }
    }

    private suspend fun loadPanel(id: String, panel: DocPanel) {
        try {
            when (panel) {
                DocPanel.Comments -> documents.comments(id).let { all -> shown.update { it.copy(comments = all) } }
                DocPanel.Versions -> documents.versions(id).let { all -> shown.update { it.copy(versions = all) } }
            }
        } catch (_: TrackletException) {
            announcements.say(Announcement(SharedWords.documentsListNotLoaded))
        }
        shown.update { it.copy(panelLoading = false) }
    }

    /** Begin a comment about `passage`, or a reply to the thread `parent`. */
    fun compose(passage: Passage?, parent: String? = null) =
        shown.update { it.copy(composing = Composing(parent, passage)) }

    fun cancelComposing() = shown.update { it.copy(composing = null) }

    fun send(body: String) {
        val document = shown.value.opened ?: return
        val writing = shown.value.composing ?: return
        val words = body.trim().ifEmpty { return }
        shown.update { it.copy(composing = null) }
        viewModelScope.launch {
            try {
                val passage = writing.passage
                documents.comment(
                    document,
                    writing.parent,
                    passage?.quote.orEmpty(),
                    passage?.offset ?: 0,
                    words,
                    now()
                )
                loadPanel(document.id, DocPanel.Comments)
            } catch (refused: TrackletException) {
                announcements.say(Announcement(refused.failure.said(SharedWords.documentsCommentNotSent)))
            }
        }
    }

    fun resolve(commentId: String, settled: Boolean) {
        val id = shown.value.open ?: return
        viewModelScope.launch {
            try {
                documents.resolve(commentId, if (settled) now() else null)
                loadPanel(id, DocPanel.Comments)
            } catch (refused: TrackletException) {
                announcements.say(Announcement(refused.failure.said(SharedWords.documentsThreadNotChanged)))
            }
        }
    }

    /** Show the text of a version in place of the document's; null goes back. */
    fun preview(version: String?) = shown.update { it.copy(previewing = version) }

    /** Give the document the title and text of the version being looked at. */
    fun restore() {
        val document = shown.value.opened ?: return
        val version = shown.value.preview ?: return
        shown.update { it.copy(previewing = null) }
        viewModelScope.launch {
            try {
                documents.save(document.id, version.title, version.text.lines, document.text.version)
                load()
                loadPanel(document.id, DocPanel.Versions)
            } catch (refused: TrackletException) {
                announcements.say(Announcement(refused.failure.said(SharedWords.documentsVersionNotRestored)))
            }
        }
    }

    /** Make an empty document on the team being looked at, and begin writing it. */
    fun create() {
        viewModelScope.launch {
            try {
                val id = documents.create(shown.value.team, now())
                load()
                shown.update { it.copy(open = id) }
                edit()
            } catch (_: TrackletException) {
                announcements.say(Announcement(SharedWords.documentsNotMade))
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
            } catch (refused: TrackletException) {
                announcements.say(Announcement(refused.failure.said(SharedWords.documentsNotArchived)))
            }
        }
    }

    private fun change(how: (DocumentEdit) -> DocumentEdit) = shown.update { now ->
        now.copy(edit = now.edit?.let(how))
    }
}
