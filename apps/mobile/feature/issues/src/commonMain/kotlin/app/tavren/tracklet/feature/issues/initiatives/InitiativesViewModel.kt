package app.tavren.tracklet.feature.issues.initiatives

import androidx.lifecycle.ViewModel
import androidx.lifecycle.viewModelScope
import app.tavren.tracklet.data.Announcement
import app.tavren.tracklet.data.Announcements
import app.tavren.tracklet.data.BrowseRepository
import app.tavren.tracklet.data.DirectoryRepository
import app.tavren.tracklet.data.InitiativesRepository
import app.tavren.tracklet.model.Directory
import app.tavren.tracklet.model.Failure
import app.tavren.tracklet.model.Health
import app.tavren.tracklet.model.Initiative
import app.tavren.tracklet.model.InitiativeStatus
import app.tavren.tracklet.model.NewInitiative
import app.tavren.tracklet.model.ProjectInfo
import app.tavren.tracklet.model.TrackletException
import app.tavren.tracklet.presentation.InitiativeSection
import app.tavren.tracklet.presentation.SharedWords
import app.tavren.tracklet.presentation.initiativeSections
import app.tavren.tracklet.presentation.now
import app.tavren.tracklet.presentation.said
import app.tavren.tracklet.presentation.subInitiatives
import app.tavren.tracklet.presentation.today
import kotlinx.coroutines.flow.MutableStateFlow
import kotlinx.coroutines.flow.SharingStarted
import kotlinx.coroutines.flow.combine
import kotlinx.coroutines.flow.stateIn
import kotlinx.coroutines.flow.update
import kotlinx.coroutines.launch

data class InitiativesState(
    val sections: List<InitiativeSection> = emptyList(),
    val initiatives: List<Initiative> = emptyList(),
    val projects: Map<String, ProjectInfo> = emptyMap(),
    val directory: Directory? = null,
    val today: Long = 0,
    /** Nothing has arrived yet. */
    val loading: Boolean = true,
    val failure: Failure? = null,
    /** A change is being made. */
    val busy: Boolean = false,
    /** The initiative whose page is open. */
    val open: String? = null,
    /** An update is being written. */
    val writing: Boolean = false
) {
    val opened: Initiative? get() = initiatives.firstOrNull { it.id == open }

    fun parent(initiative: Initiative): Initiative? = initiatives.firstOrNull { it.id == initiative.parentId }

    fun children(initiative: Initiative): List<Initiative> = subInitiatives(initiatives, initiative.id)
}

private data class Loaded(
    val initiatives: List<Initiative> = emptyList(),
    val loading: Boolean = true,
    val failure: Failure? = null
)

private data class Working(val loaded: Loaded, val busy: Boolean, val open: String?, val writing: Boolean)

/** The initiatives of the workspace: their list, a page for each, and what is written on them. */
class InitiativesViewModel(
    private val initiatives: InitiativesRepository,
    directory: DirectoryRepository,
    private val browse: BrowseRepository,
    private val announcements: Announcements
) : ViewModel() {
    private val loaded = MutableStateFlow(Loaded())
    private val busy = MutableStateFlow(false)
    private val open = MutableStateFlow<String?>(null)
    private val writing = MutableStateFlow(false)

    val state = combine(
        combine(loaded, busy, open, writing, ::Working),
        browse.projects,
        directory.directory
    ) { own, projects, names ->
        val all = own.loaded
        InitiativesState(
            sections = initiativeSections(all.initiatives),
            initiatives = all.initiatives,
            projects = projects.orEmpty().associateBy { it.id },
            directory = names,
            today = today(),
            loading = all.loading,
            failure = all.failure,
            busy = own.busy,
            open = own.open,
            writing = own.writing
        )
    }.stateIn(viewModelScope, SharingStarted.WhileSubscribed(5_000), InitiativesState())

    init {
        refresh()
    }

    /** Ask for the initiatives, and for the projects they hold, again. */
    fun refresh() {
        loaded.update { it.copy(failure = null) }
        viewModelScope.launch {
            loaded.value = try {
                browse.refreshProjects(force = true)
                Loaded(initiatives.initiatives(), loading = false)
            } catch (failed: TrackletException) {
                loaded.value.copy(loading = false, failure = failed.failure)
            }
        }
    }

    fun create(initiative: NewInitiative) = change(SharedWords.initiativesCreated, SharedWords.initiativesNotCreated) {
        initiatives.create(initiative, now())
    }

    fun show(id: String?) {
        writing.value = false
        open.value = id
    }

    fun writing(on: Boolean) {
        writing.value = on
    }

    /** Write how the open initiative goes. */
    fun postUpdate(health: Health, body: String) {
        val id = open.value ?: return
        val words = body.trim()
        if (words.isEmpty()) return
        writing.value = false
        change(SharedWords.projectSaidPosted, SharedWords.initiativesUpdateNotPosted) {
            initiatives.postUpdate(id, health, words, now())
        }
    }

    fun setStatus(status: InitiativeStatus) {
        val id = open.value ?: return
        change(null, SharedWords.projectSaidStatusKept) { initiatives.setStatus(id, status) }
    }

    /** Set the open initiative aside and go back to the list. */
    fun archive() {
        val id = open.value ?: return
        open.value = null
        change(SharedWords.initiativesArchived, SharedWords.initiativesNotArchived) { initiatives.archive(id, now()) }
    }

    private fun change(done: String?, failed: String, request: suspend () -> Unit) {
        if (busy.value) return
        busy.value = true
        viewModelScope.launch {
            val said = try {
                request()
                done
            } catch (refused: TrackletException) {
                refused.failure.said(failed)
            }
            busy.value = false
            said?.let { announcements.say(Announcement(it)) }
            refresh()
        }
    }
}
