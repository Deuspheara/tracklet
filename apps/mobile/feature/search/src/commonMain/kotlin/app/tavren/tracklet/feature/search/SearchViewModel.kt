package app.tavren.tracklet.feature.search

import androidx.lifecycle.ViewModel
import androidx.lifecycle.viewModelScope
import app.tavren.tracklet.data.BrowseRepository
import app.tavren.tracklet.data.DirectoryRepository
import app.tavren.tracklet.data.IssueRepository
import app.tavren.tracklet.model.Directory
import app.tavren.tracklet.model.Failure
import app.tavren.tracklet.model.Favorite
import app.tavren.tracklet.model.FavoriteKind
import app.tavren.tracklet.model.Issue
import app.tavren.tracklet.model.SavedView
import app.tavren.tracklet.model.StateKind
import app.tavren.tracklet.model.TrackletException
import app.tavren.tracklet.presentation.SharedWords
import kotlinx.coroutines.ExperimentalCoroutinesApi
import kotlinx.coroutines.delay
import kotlinx.coroutines.flow.MutableStateFlow
import kotlinx.coroutines.flow.SharingStarted
import kotlinx.coroutines.flow.collectLatest
import kotlinx.coroutines.flow.combine
import kotlinx.coroutines.flow.distinctUntilChanged
import kotlinx.coroutines.flow.flatMapLatest
import kotlinx.coroutines.flow.map
import kotlinx.coroutines.flow.stateIn
import kotlinx.coroutines.flow.update
import kotlinx.coroutines.launch

/** How long typing must pause before the server is asked. */
internal const val PAUSE = 300L

/** Which things are looked for. */
enum class SearchType(val kind: FavoriteKind?) {
    All(null),
    Issues(FavoriteKind.Issue),
    Projects(FavoriteKind.Project),
    Views(FavoriteKind.View),
    Teams(FavoriteKind.Team);

    fun admits(other: FavoriteKind) = kind == null || kind == other
}

/** What a way of narrowing the search is called. */
fun SearchType.label(): String = when (this) {
    SearchType.All -> SharedWords.foundAll
    SearchType.Issues -> SharedWords.foundIssues
    SearchType.Projects -> SharedWords.foundProjects
    SearchType.Views -> SharedWords.foundViews
    SearchType.Teams -> SharedWords.foundTeams
}

/** An issue's status, which stands for it in a row. */
data class IssueStatus(val kind: StateKind, val name: String)

/** Something found, or seen lately. */
data class Hit(
    val target: Favorite,
    /** `#rrggbb`, or empty. */
    val color: String = "",
    /** For an issue. */
    val status: IssueStatus? = null
)

data class SearchState(
    val words: String = "",
    val type: SearchType = SearchType.All,
    /** What matches the words; what was seen lately while there are none. */
    val hits: List<Hit> = emptyList(),
    val searching: Boolean = false,
    /** The server was not reached: only what the phone keeps is listed. */
    val failure: Failure? = null
)

/** What the field holds and which things it looks for. */
private data class Asked(val words: String = "", val type: SearchType = SearchType.All) {
    /** The words the server is to be asked about issues; none when it is not. */
    val forIssues: String get() = if (type.admits(FavoriteKind.Issue)) words.trim() else ""
}

private data class Found(
    val words: String = "",
    val issues: List<Issue> = emptyList(),
    val searching: Boolean = false,
    val failure: Failure? = null
)

/** What the phone knows by name, to be searched or shown as seen lately. */
private data class Known(
    val directory: Directory?,
    val views: List<SavedView>,
    val recent: List<Favorite>,
    val recentIssues: Map<String, Issue>
)

private fun Issue.hit(directory: Directory?): Hit {
    val state = directory?.state(stateId)
    val name = if (identifier.isEmpty()) title else "$identifier: $title"
    return Hit(
        Favorite(FavoriteKind.Issue, id, name),
        status = IssueStatus(state?.kind ?: StateKind.Backlog, state?.name.orEmpty())
    )
}

/** Projects, views and teams, under the names they have now. */
private fun Known.others(): List<Hit> = directory?.projects.orEmpty().map {
    Hit(Favorite(FavoriteKind.Project, it.id, it.name), it.color)
} + views.map {
    Hit(Favorite(FavoriteKind.View, it.id, it.name))
} + directory?.teams.orEmpty().map {
    Hit(Favorite(FavoriteKind.Team, it.id, it.name), it.color.orEmpty())
}

private fun Known.seen(type: SearchType): List<Hit> {
    val named = others().associateBy { it.target.kind to it.target.id }
    return recent.filter { type.admits(it.kind) }.map { seen ->
        if (seen.kind == FavoriteKind.Issue) {
            recentIssues[seen.id]?.hit(directory) ?: Hit(seen)
        } else {
            named[seen.kind to seen.id] ?: Hit(seen)
        }
    }
}

private fun present(asked: Asked, found: Found, known: Known): SearchState {
    val words = asked.words.trim()
    val hits = if (words.isEmpty()) {
        known.seen(asked.type)
    } else {
        // The few that go by a name come first, above however many issues there are.
        val named = known.others().filter {
            asked.type.admits(it.target.kind) && it.target.name.contains(words, ignoreCase = true)
        }
        val issues = if (asked.forIssues.isEmpty()) emptyList() else found.issues.map { it.hit(known.directory) }
        named + issues
    }
    return SearchState(
        words = asked.words,
        type = asked.type,
        hits = hits,
        // Until the answer to what is typed now has come.
        searching = asked.forIssues.isNotEmpty() && (found.searching || found.words != asked.forIssues),
        failure = found.failure.takeIf { asked.forIssues.isNotEmpty() }
    )
}

class SearchViewModel(private val issues: IssueRepository, directory: DirectoryRepository, browse: BrowseRepository) :
    ViewModel() {
    private val asked = MutableStateFlow(Asked())
    private val found = MutableStateFlow(Found())

    @OptIn(ExperimentalCoroutinesApi::class)
    private val recentIssues = browse.recent.flatMapLatest { recent ->
        val ids = recent.filter { it.kind == FavoriteKind.Issue }.map { it.id }
        issues.known(ids).map { recent to it }
    }

    private val known = combine(directory.directory, browse.views, recentIssues) { names, views, (recent, kept) ->
        Known(names, views.orEmpty(), recent, kept)
    }

    val state = combine(asked, found, known, ::present)
        .stateIn(viewModelScope, SharingStarted.WhileSubscribed(5_000), SearchState())

    init {
        viewModelScope.launch {
            // A new word cancels the search before it: at most one request is under way.
            asked.map { it.forIssues }.distinctUntilChanged().collectLatest(::search)
        }
        // So that a view can be found by its name.
        viewModelScope.launch { attempt { browse.refreshViews() } }
    }

    fun type(words: String) = asked.update { it.copy(words = words.replace("\n", " ")) }

    fun look(type: SearchType) = asked.update { it.copy(type = type) }

    private suspend fun search(words: String) {
        if (words.isEmpty()) {
            found.value = Found()
            return
        }
        // What the phone keeps answers at once.
        val kept = attempt { issues.searchKept(words) }.first.orEmpty()
        found.value = Found(words, kept, searching = true)
        delay(PAUSE)
        val (answer, failure) = attempt { issues.search(words) }
        found.update {
            // The server also looks in descriptions and comments, so its answer replaces ours.
            it.copy(issues = answer ?: it.issues, searching = false, failure = failure)
        }
    }

    private suspend fun <T> attempt(request: suspend () -> T): Pair<T?, Failure?> = try {
        request() to null
    } catch (failed: TrackletException) {
        null to failed.failure
    }
}
