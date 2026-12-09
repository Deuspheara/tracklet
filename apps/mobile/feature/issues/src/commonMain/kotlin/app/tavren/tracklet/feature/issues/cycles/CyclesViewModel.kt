package app.tavren.tracklet.feature.issues.cycles

import androidx.lifecycle.ViewModel
import androidx.lifecycle.viewModelScope
import app.tavren.tracklet.data.Announcement
import app.tavren.tracklet.data.Announcements
import app.tavren.tracklet.data.CyclesRepository
import app.tavren.tracklet.data.DirectoryRepository
import app.tavren.tracklet.data.IssueRepository
import app.tavren.tracklet.model.CycleSummary
import app.tavren.tracklet.model.Directory
import app.tavren.tracklet.model.Failure
import app.tavren.tracklet.model.Issue
import app.tavren.tracklet.model.IssueEdit
import app.tavren.tracklet.model.IssueQuery
import app.tavren.tracklet.model.NewCycle
import app.tavren.tracklet.model.StateKind
import app.tavren.tracklet.model.TrackletException
import app.tavren.tracklet.presentation.CycleSection
import app.tavren.tracklet.presentation.WallClock
import app.tavren.tracklet.presentation.cycleSections
import kotlinx.coroutines.ExperimentalCoroutinesApi
import kotlinx.coroutines.flow.Flow
import kotlinx.coroutines.flow.MutableStateFlow
import kotlinx.coroutines.flow.SharingStarted
import kotlinx.coroutines.flow.combine
import kotlinx.coroutines.flow.filterNotNull
import kotlinx.coroutines.flow.first
import kotlinx.coroutines.flow.flatMapLatest
import kotlinx.coroutines.flow.flowOf
import kotlinx.coroutines.flow.map
import kotlinx.coroutines.flow.stateIn
import kotlinx.coroutines.flow.update
import kotlinx.coroutines.launch

/** A cycle in the list, with the team it is of. */
data class CycleRow(val cycle: CycleSummary, val team: String)

data class CyclesState(
    val sections: List<CycleSection> = emptyList(),
    val teams: Map<String, String> = emptyMap(),
    /** The day it is, counted since 1970-01-01. */
    val today: Long = 0,
    /** Nothing has arrived yet. */
    val loading: Boolean = true,
    val failure: Failure? = null,
    /** A change to a cycle is being made. */
    val busy: Boolean = false,
    /** The cycle whose page is open. */
    val open: String? = null,
    /** The issues of the open cycle's team that could join it, while they are being chosen. */
    val addable: List<Issue>? = null,
    val directory: Directory? = null
) {
    val cycles: List<CycleSummary> get() = sections.flatMap { it.cycles }

    val opened: CycleSummary? get() = cycles.firstOrNull { it.id == open }

    fun row(cycle: CycleSummary) = CycleRow(cycle, teams[cycle.teamId].orEmpty())
}

private data class Loaded(
    val cycles: List<CycleSummary> = emptyList(),
    val loading: Boolean = true,
    val failure: Failure? = null
)

/** The cycles of the teams the person is in: their list, a page for each, and what is done to them. */
@OptIn(ExperimentalCoroutinesApi::class)
class CyclesViewModel(
    private val cycles: CyclesRepository,
    directory: DirectoryRepository,
    private val issues: IssueRepository,
    private val announcements: Announcements,
    private val clock: WallClock = WallClock()
) : ViewModel() {
    private val names = directory.directory
    private val loaded = MutableStateFlow(Loaded())
    private val busy = MutableStateFlow(false)
    private val open = MutableStateFlow<String?>(null)
    private val adding = MutableStateFlow(false)

    private val mine: Flow<List<Pair<String, String>>> = names.map { found ->
        found?.teams?.filter { found.myId in it.memberIds }?.map { it.id to it.name }.orEmpty()
    }

    /** The issues that could join the open cycle: its team's, in no cycle, not finished. */
    private val addable: Flow<List<Issue>?> = combine(adding, open, loaded, names) { on, id, all, found ->
        val team = all.cycles.firstOrNull { it.id == id }?.teamId
        if (on && team != null) team to found else null
    }.flatMapLatest { asked ->
        if (asked == null) {
            flowOf(null)
        } else {
            val (team, found) = asked
            issues.list(IssueQuery(team = team)).map { list ->
                list.issues.filter { it.cycleId == null && found?.state(it.stateId)?.kind !in FINISHED }
            }
        }
    }

    val state = combine(loaded, mine, names, busy, open) { all, teams, found, working, id ->
        val today = clock.today()
        CyclesState(
            sections = cycleSections(all.cycles, today),
            teams = teams.toMap(),
            today = today,
            loading = all.loading,
            failure = all.failure,
            busy = working,
            open = id,
            directory = found
        )
    }.let { shown ->
        combine(shown, addable) { now, issues -> now.copy(addable = issues) }
    }.stateIn(viewModelScope, SharingStarted.WhileSubscribed(5_000), CyclesState())

    init {
        refresh()
    }

    /** Ask for the cycles again. */
    fun refresh() {
        loaded.update { it.copy(failure = null) }
        viewModelScope.launch {
            val found = names.filterNotNull().first()
            val teams = found.teams.filter { found.myId in it.memberIds }.map { it.id }
            loaded.value = try {
                Loaded(cycles.cycles(teams), loading = false)
            } catch (failed: TrackletException) {
                loaded.value.copy(loading = false, failure = failed.failure)
            }
        }
    }

    fun show(cycleId: String?) {
        adding.value = false
        open.value = cycleId
    }

    fun adding(on: Boolean) {
        adding.value = on
    }

    /** Put an issue in the open cycle. */
    fun add(issueId: String) {
        val cycle = open.value ?: return
        viewModelScope.launch {
            issues.edit(issueId, IssueEdit.InCycle(cycle))
            // The counts are the server's: they are asked for again once the change has gone.
            refresh()
        }
    }

    /** Make a cycle; its number follows the team's last. */
    fun create(cycle: NewCycle) = change("Cycle created", "The cycle was not created") { cycles.create(cycle) }

    /** Start an upcoming cycle today. */
    fun start(cycleId: String) = change("Cycle started", "The cycle was not started") {
        cycles.start(cycleId, clock.today())
    }

    /** Move what is left of a cycle into the next. */
    fun rollOver(cycleId: String) = change(null, "Nothing was rolled over") {
        val moved = cycles.rollOver(cycleId)
        announcements.say(Announcement("${moved.moved} issues moved to ${moved.name}"))
    }

    private fun change(done: String?, failed: String, request: suspend () -> Unit) {
        if (busy.value) return
        busy.value = true
        viewModelScope.launch {
            val said = try {
                request()
                done
            } catch (_: TrackletException) {
                failed
            }
            busy.value = false
            said?.let { announcements.say(Announcement(it)) }
            refresh()
        }
    }

    private companion object {
        val FINISHED = setOf(StateKind.Done, StateKind.Canceled)
    }
}
