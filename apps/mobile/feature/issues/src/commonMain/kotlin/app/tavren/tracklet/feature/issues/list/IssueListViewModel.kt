package app.tavren.tracklet.feature.issues.list

import androidx.lifecycle.ViewModel
import androidx.lifecycle.viewModelScope
import app.tavren.tracklet.data.BrowseRepository
import app.tavren.tracklet.data.DirectoryRepository
import app.tavren.tracklet.data.IssueRepository
import app.tavren.tracklet.data.SessionRepository
import app.tavren.tracklet.data.SessionState
import app.tavren.tracklet.model.Directory
import app.tavren.tracklet.model.Failure
import app.tavren.tracklet.model.Favorite
import app.tavren.tracklet.model.FavoriteKind
import app.tavren.tracklet.model.Issue
import app.tavren.tracklet.model.IssueEdit
import app.tavren.tracklet.model.IssueQuery
import app.tavren.tracklet.model.ListChoice
import app.tavren.tracklet.model.MyIssuesFilter
import app.tavren.tracklet.model.TrackletException
import app.tavren.tracklet.presentation.IssueProperty
import app.tavren.tracklet.presentation.IssueSection
import app.tavren.tracklet.presentation.issueSections
import kotlinx.coroutines.ExperimentalCoroutinesApi
import kotlinx.coroutines.flow.Flow
import kotlinx.coroutines.flow.MutableStateFlow
import kotlinx.coroutines.flow.SharingStarted
import kotlinx.coroutines.flow.combine
import kotlinx.coroutines.flow.distinctUntilChanged
import kotlinx.coroutines.flow.filterNotNull
import kotlinx.coroutines.flow.first
import kotlinx.coroutines.flow.flatMapLatest
import kotlinx.coroutines.flow.flowOf
import kotlinx.coroutines.flow.map
import kotlinx.coroutines.flow.mapNotNull
import kotlinx.coroutines.flow.stateIn
import kotlinx.coroutines.flow.update
import kotlinx.coroutines.launch

/** What lies over the list. */
sealed interface ListOverlay {
    /** How the list is laid out. */
    data object Display : ListOverlay

    /** What narrows it. */
    data object Filter : ListOverlay

    /** What can be done to one issue. */
    data class Actions(val issueId: String) : ListOverlay

    /** The choices of one property of one issue. */
    data class Property(val issueId: String, val property: IssueProperty) : ListOverlay
}

data class IssueListState(
    /** What the list is called: a team's or a view's name, say. */
    val title: String = "",
    /** Which of the three lists, for one's own. */
    val filter: MyIssuesFilter = MyIssuesFilter.Assigned,
    val choice: ListChoice = ListChoice(),
    val sections: List<IssueSection> = emptyList(),
    /** Nothing is kept and nothing has arrived yet. */
    val loading: Boolean = true,
    /** The person pulled to ask again, and the answer is awaited. */
    val refreshing: Boolean = false,
    val loadingMore: Boolean = false,
    val hasMore: Boolean = false,
    val failure: Failure? = null,
    val overlay: ListOverlay? = null,
    /** The issue the overlay is about. */
    val acting: Issue? = null,
    val directory: Directory? = null,
    /** Whether the person narrows this list: a saved view narrows itself. */
    val narrows: Boolean = true,
    /** The view this list is of is no longer there. */
    val missing: Boolean = false,
    val favorite: Boolean = false
)

/** What is being asked of the server, and how it went. */
private data class Asking(
    val refreshing: Boolean = false,
    val loadingMore: Boolean = false,
    val failure: Failure? = null
)

/** One list, as the person chose to see it. */
private data class Chosen(val source: ListSource, val choice: ListChoice) {
    val query: IssueQuery get() = source.asked(choice)
}

/** What a list is read from. */
class ListSources(
    val issues: IssueRepository,
    val directory: DirectoryRepository,
    val session: SessionRepository,
    val browse: BrowseRepository
)

class IssueListViewModel(private val subject: ListSubject, private val from: ListSources) : ViewModel() {
    private val me = (from.session.state.value as? SessionState.SignedIn)?.account?.id.orEmpty()
    private val which = MutableStateFlow(MyIssuesFilter.Assigned)
    private val asking = MutableStateFlow(Asking())
    private val overlay = MutableStateFlow<ListOverlay?>(null)
    private val names = from.directory.directory

    /** Null while there is no knowing what the list is of; `missing` says it never will be. */
    private val source: Flow<ListSource?> = when (subject) {
        ListSubject.Mine -> which.map { mine(it, me) }

        is ListSubject.Team -> names.map { directory ->
            val name = directory?.team(subject.id)?.name.orEmpty()
            ListSource("team.${subject.id}", name, IssueQuery(team = subject.id))
        }

        is ListSubject.Project -> names.map { directory ->
            val name = directory?.projects?.firstOrNull { it.id == subject.id }?.name.orEmpty()
            ListSource("project.${subject.id}", name, IssueQuery(project = subject.id))
        }

        is ListSubject.View -> from.browse.views.map { views ->
            views?.firstOrNull { it.id == subject.id }?.let(::saved)
        }
    }

    private val missing: Flow<Boolean> = if (subject is ListSubject.View) {
        from.browse.views.map { views -> views != null && views.none { it.id == subject.id } }
    } else {
        flowOf(false)
    }

    /** Null until the phone has said how the list was last seen. */
    @OptIn(ExperimentalCoroutinesApi::class)
    private val chosen = source
        .distinctUntilChanged()
        .flatMapLatest { source ->
            if (source == null) {
                flowOf(null)
            } else {
                from.issues.choice(source.name, source.usual).map { Chosen(source, it) }
            }
        }
        .distinctUntilChanged()
        .stateIn(viewModelScope, SharingStarted.Eagerly, null)

    @OptIn(ExperimentalCoroutinesApi::class)
    private val listed = chosen.flatMapLatest { chosen ->
        if (chosen == null) flowOf(null) else from.issues.list(chosen.query).map { chosen to it }
    }

    private val kept: Flow<Boolean> = from.browse.favorites.map { all ->
        val own = favorite()
        own != null && all.any { it.kind == own.kind && it.id == own.id }
    }

    private val shownList = combine(listed, names, asking, overlay) { listed, directory, asked, over ->
        if (listed == null) return@combine IssueListState(directory = directory, failure = asked.failure)
        val (chosen, list) = listed
        val sections = issueSections(
            list.issues,
            list.groups,
            directory,
            list.waiting,
            chosen.choice.view.grouping
        )
        val about = when (over) {
            is ListOverlay.Actions -> over.issueId
            is ListOverlay.Property -> over.issueId
            else -> null
        }
        IssueListState(
            title = chosen.source.title,
            filter = chosen.source.mine,
            choice = chosen.choice,
            sections = sections,
            loading = !list.loaded && asked.failure == null && sections.isEmpty(),
            refreshing = asked.refreshing,
            loadingMore = asked.loadingMore,
            hasMore = list.hasMore,
            failure = asked.failure,
            overlay = over,
            acting = list.issues.firstOrNull { it.id == about },
            directory = directory,
            narrows = chosen.source.asks.saved == null
        )
    }

    val state = combine(shownList, missing, kept) { list, gone, favorite ->
        list.copy(missing = gone, loading = list.loading && !gone, favorite = favorite)
    }.stateIn(viewModelScope, SharingStarted.WhileSubscribed(5_000), IssueListState())

    init {
        // Every list, and every way of seeing it, is asked for when it is first shown.
        viewModelScope.launch { chosen.filterNotNull().collect { ask(it, force = false) } }
        if (subject is ListSubject.View) askViews(force = false)
        remember()
    }

    /** A team or a view opened is offered again by search. */
    private fun remember() {
        val own = favorite() ?: return
        viewModelScope.launch {
            val name = chosen.mapNotNull { it?.source?.title?.takeIf(String::isNotEmpty) }.first()
            from.browse.viewed(own.copy(name = name))
        }
    }

    /** Another of the three lists: the rows of the one before are not shown under its name. */
    fun choose(list: MyIssuesFilter) {
        if (list == which.value) return
        asking.value = Asking()
        overlay.value = null
        which.value = list
    }

    /** The screen is in front: ask again if what is kept has aged. */
    fun shown() {
        chosen.value?.let { ask(it, force = false) }
    }

    /** The person asks for the latest. */
    fun refresh() {
        if (subject is ListSubject.View) askViews(force = true)
        val chosen = chosen.value ?: return
        asking.update { it.copy(refreshing = true) }
        ask(chosen, force = true)
    }

    /** The next page, when the end of the list is near. One request at a time. */
    fun loadMore() {
        val asked = chosen.value ?: return
        if (asking.value.loadingMore || !state.value.hasMore) return
        asking.update { it.copy(loadingMore = true, failure = null) }
        viewModelScope.launch {
            val failure = attempt { from.issues.loadMore(asked.query) }
            if (chosen.value == asked) asking.update { it.copy(loadingMore = false, failure = failure) }
        }
    }

    fun open(what: ListOverlay) {
        overlay.value = what
    }

    fun close() {
        overlay.value = null
    }

    /** See this list another way, which is remembered. */
    fun see(choice: ListChoice) {
        val chosen = chosen.value ?: return
        if (choice == chosen.choice) return
        asking.value = Asking()
        viewModelScope.launch { from.issues.choose(chosen.source.name, choice) }
    }

    /** Change the issue the overlay is about. */
    fun edit(edit: IssueEdit) {
        val issue = state.value.acting ?: return
        viewModelScope.launch { from.issues.edit(issue.id, edit) }
    }

    /** Keep this team or view at hand, or let it go. */
    fun toggleFavorite() {
        val own = favorite() ?: return
        viewModelScope.launch { from.browse.toggleFavorite(own.copy(name = state.value.title)) }
    }

    /** What this list is kept at hand as; one's own lists and a project's are not. */
    private fun favorite(): Favorite? = when (subject) {
        is ListSubject.Team -> Favorite(FavoriteKind.Team, subject.id, "")
        is ListSubject.View -> Favorite(FavoriteKind.View, subject.id, "")
        ListSubject.Mine, is ListSubject.Project -> null
    }

    private fun askViews(force: Boolean) {
        viewModelScope.launch {
            val failure = attempt { from.browse.refreshViews(force) }
            asking.update { it.copy(failure = failure) }
        }
    }

    private fun ask(asked: Chosen, force: Boolean) {
        viewModelScope.launch {
            val failure = attempt { from.issues.refresh(asked.query, force) }
            if (chosen.value == asked) {
                asking.update { it.copy(refreshing = false, failure = failure) }
            }
        }
    }

    private suspend fun attempt(request: suspend () -> Unit): Failure? = try {
        request()
        null
    } catch (failed: TrackletException) {
        failed.failure
    }
}
