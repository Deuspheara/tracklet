package app.tavren.tracklet.feature.issues.archive

import androidx.lifecycle.ViewModel
import androidx.lifecycle.viewModelScope
import app.tavren.tracklet.data.Announcement
import app.tavren.tracklet.data.Announcements
import app.tavren.tracklet.data.ArchiveRepository
import app.tavren.tracklet.data.DirectoryRepository
import app.tavren.tracklet.feature.issues.triage.TeamChoice
import app.tavren.tracklet.model.Failure
import app.tavren.tracklet.model.TeamArchive
import app.tavren.tracklet.model.TrackletException
import app.tavren.tracklet.presentation.SharedWords
import app.tavren.tracklet.presentation.message
import kotlinx.coroutines.flow.MutableStateFlow
import kotlinx.coroutines.flow.StateFlow
import kotlinx.coroutines.flow.update
import kotlinx.coroutines.launch

data class ArchiveState(
    val teams: List<TeamChoice> = emptyList(),
    val team: String? = null,
    val archive: TeamArchive? = null,
    /** Nothing has arrived yet. */
    val loading: Boolean = true,
    val failure: Failure? = null
)

/** What a team deleted or archived, and bringing issues back. */
class ArchiveViewModel(
    private val archive: ArchiveRepository,
    private val directory: DirectoryRepository,
    private val announcements: Announcements
) : ViewModel() {
    private val shown = MutableStateFlow(ArchiveState())
    val state: StateFlow<ArchiveState> = shown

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
                            found == null || (it.archive == null && team != null)
                    )
                }
                if (team != before) load()
                if (found != null && team == null) shown.update { it.copy(loading = false) }
            }
        }
    }

    fun choose(team: String) {
        shown.update { it.copy(team = team, archive = null, loading = true, failure = null) }
        load()
    }

    fun refresh() {
        shown.update { it.copy(failure = null) }
        load()
    }

    /** Bring an archived issue back. */
    fun unarchive(issueId: String) = bringBack(SharedWords.archiveRestored) { archive.unarchive(issueId) }

    /** Bring a deleted issue back. */
    fun restore(issueId: String) = bringBack(SharedWords.archiveRestored) { archive.restore(issueId) }

    private fun bringBack(said: String, change: suspend () -> Unit) {
        viewModelScope.launch {
            try {
                change()
                announcements.say(Announcement(said))
            } catch (failed: TrackletException) {
                val why = (failed.failure as? Failure.Refused)?.message() ?: SharedWords.archiveNotRestored
                announcements.say(Announcement(why))
            }
            load()
        }
    }

    private fun load() {
        val team = shown.value.team ?: return
        viewModelScope.launch {
            try {
                val found = archive.archive(team)
                shown.update { if (it.team == team) it.copy(archive = found, loading = false, failure = null) else it }
            } catch (failed: TrackletException) {
                shown.update { if (it.team == team) it.copy(loading = false, failure = failed.failure) else it }
            }
        }
    }
}
