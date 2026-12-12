package app.tavren.tracklet.feature.issues.triage

import androidx.lifecycle.ViewModel
import androidx.lifecycle.viewModelScope
import app.tavren.tracklet.data.Announcement
import app.tavren.tracklet.data.Announcements
import app.tavren.tracklet.data.DirectoryRepository
import app.tavren.tracklet.data.TriageRepository
import app.tavren.tracklet.model.Failure
import app.tavren.tracklet.model.TrackletException
import app.tavren.tracklet.model.TriageQueue
import app.tavren.tracklet.model.TriageVerdict
import app.tavren.tracklet.presentation.SharedWords
import app.tavren.tracklet.presentation.message
import kotlinx.coroutines.flow.MutableStateFlow
import kotlinx.coroutines.flow.StateFlow
import kotlinx.coroutines.flow.update
import kotlinx.coroutines.launch

/** A team of the person's: its id and name. */
data class TeamChoice(val id: String, val name: String)

data class TriageState(
    val teams: List<TeamChoice> = emptyList(),
    val team: String? = null,
    val queue: TriageQueue? = null,
    val snoozedToo: Boolean = false,
    /** Nothing has arrived yet. */
    val loading: Boolean = true,
    val failure: Failure? = null,
    /** An issue is being decided. */
    val deciding: String? = null
)

/** The issues waiting in a team's triage queue, and what is decided about them. */
class TriageViewModel(
    private val triage: TriageRepository,
    private val directory: DirectoryRepository,
    private val announcements: Announcements
) : ViewModel() {
    private val shown = MutableStateFlow(TriageState())
    val state: StateFlow<TriageState> = shown

    init {
        viewModelScope.launch {
            directory.directory.collect { found ->
                val mine = found?.teams?.filter { found.myId in it.memberIds }?.map { TeamChoice(it.id, it.name) }
                    .orEmpty()
                val before = shown.value.team
                val team = before?.takeIf { id -> mine.any { it.id == id } } ?: mine.firstOrNull()?.id
                shown.update {
                    it.copy(
                        teams = mine,
                        team = team,
                        loading =
                            found == null || (it.queue == null && team != null)
                    )
                }
                if (team != before) load()
                if (found != null && team == null) shown.update { it.copy(loading = false) }
            }
        }
    }

    fun choose(team: String) {
        shown.update { it.copy(team = team, queue = null, loading = true, failure = null) }
        load()
    }

    fun showSnoozed(too: Boolean) {
        shown.update { it.copy(snoozedToo = too) }
        load()
    }

    fun refresh() {
        shown.update { it.copy(failure = null) }
        load()
    }

    /** Decide about one issue of the queue; `done` is what the queue says of it afterwards. */
    fun decide(issueId: String, verdict: TriageVerdict) {
        val done = when (verdict) {
            TriageVerdict.Accept -> SharedWords.triageAccepted
            TriageVerdict.Decline -> SharedWords.triageDeclined
            is TriageVerdict.Snooze -> SharedWords.triageSnoozed
        }
        // A queue that asks for a priority does not let an issue without one go, except to be put off.
        val queue = shown.value.queue
        val unset = queue?.waiting?.firstOrNull { it.id == issueId }?.priority == 0
        if (queue?.requirePriority == true && unset && verdict !is TriageVerdict.Snooze) {
            announcements.say(Announcement(SharedWords.triageNeedsPriority))
            return
        }
        shown.update { it.copy(deciding = issueId) }
        viewModelScope.launch {
            try {
                triage.decide(issueId, verdict)
                announcements.say(Announcement(done))
            } catch (failed: TrackletException) {
                val why = (failed.failure as? Failure.Refused)?.message() ?: SharedWords.triageNotDecided
                announcements.say(Announcement(why))
            }
            shown.update { it.copy(deciding = null) }
            load()
        }
    }

    private fun load() {
        val team = shown.value.team ?: return
        val snoozed = shown.value.snoozedToo
        viewModelScope.launch {
            try {
                val queue = triage.queue(team, snoozed)
                shown.update { if (it.team == team) it.copy(queue = queue, loading = false, failure = null) else it }
            } catch (failed: TrackletException) {
                shown.update { if (it.team == team) it.copy(loading = false, failure = failed.failure) else it }
            }
        }
    }
}
