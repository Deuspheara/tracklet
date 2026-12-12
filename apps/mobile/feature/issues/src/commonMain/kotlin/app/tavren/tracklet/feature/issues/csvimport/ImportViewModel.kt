package app.tavren.tracklet.feature.issues.csvimport

import androidx.lifecycle.ViewModel
import androidx.lifecycle.viewModelScope
import app.tavren.tracklet.data.Announcement
import app.tavren.tracklet.data.Announcements
import app.tavren.tracklet.data.CsvFiles
import app.tavren.tracklet.data.DirectoryRepository
import app.tavren.tracklet.data.ImportRepository
import app.tavren.tracklet.feature.issues.triage.TeamChoice
import app.tavren.tracklet.model.Failure
import app.tavren.tracklet.model.ImportColumn
import app.tavren.tracklet.model.ImportReport
import app.tavren.tracklet.model.TrackletException
import app.tavren.tracklet.presentation.SharedWords
import app.tavren.tracklet.presentation.message
import kotlinx.coroutines.flow.MutableStateFlow
import kotlinx.coroutines.flow.StateFlow
import kotlinx.coroutines.flow.update
import kotlinx.coroutines.launch

/** Where an import stands. */
enum class ImportStage { Pick, Reading, Mapping, Running, Done }

data class ImportState(
    val teams: List<TeamChoice> = emptyList(),
    val team: String? = null,
    val stage: ImportStage = ImportStage.Pick,
    val file: String? = null,
    /** What the server made of the file, for the team and columns chosen. */
    val report: ImportReport? = null,
    /** The column each header was given, by the person or by the server. */
    val columns: List<ImportColumn?> = emptyList(),
    val failure: Failure? = null,
    /** The issues the import made were deleted again. */
    val undone: Boolean = false
) {
    /** The title column is the one thing a file needs. */
    val canRun: Boolean get() = stage == ImportStage.Mapping && ImportColumn.Title in columns &&
        (report?.ready ?: 0) > 0
}

/** Importing the rows of a CSV file as issues: the file, its columns read and fixed, the dry run, the report. */
class ImportViewModel(
    private val importer: ImportRepository,
    directory: DirectoryRepository,
    private val files: CsvFiles,
    private val announcements: Announcements
) : ViewModel() {
    private val shown = MutableStateFlow(ImportState())
    val state: StateFlow<ImportState> = shown
    private var csv = ""

    init {
        viewModelScope.launch {
            directory.directory.collect { found ->
                val mine = found?.teams?.filter { found.myId in it.memberIds }?.map { TeamChoice(it.id, it.name) }
                    .orEmpty()
                shown.update { now ->
                    val team = now.team?.takeIf { id -> mine.any { it.id == id } } ?: mine.firstOrNull()?.id
                    now.copy(teams = mine, team = team)
                }
            }
        }
        viewModelScope.launch {
            files.picked.collect { picked ->
                csv = picked.text
                shown.update {
                    it.copy(stage = ImportStage.Reading, file = picked.name, failure = null, undone = false)
                }
                plan(null)
            }
        }
    }

    /** Ask the window for a file. */
    fun pickFile() = files.ask()

    fun chooseTeam(team: String) {
        shown.update { it.copy(team = team) }
        if (csv.isNotEmpty() && shown.value.stage == ImportStage.Mapping) plan(shown.value.columns)
    }

    /** Give header `index` the column `column`, or none. */
    fun setColumn(index: Int, column: ImportColumn?) {
        val now = shown.value.columns.toMutableList()
        if (index !in now.indices) return
        // A column goes to one header only.
        if (column != null) now.indices.forEach { if (now[it] == column) now[it] = null }
        now[index] = column
        shown.update { it.copy(columns = now) }
        plan(now)
    }

    fun run() {
        val team = shown.value.team ?: return
        if (!shown.value.canRun) return
        shown.update { it.copy(stage = ImportStage.Running, failure = null) }
        viewModelScope.launch {
            try {
                val done = importer.run(team, csv, shown.value.columns)
                shown.update { it.copy(stage = ImportStage.Done, report = done) }
            } catch (failed: TrackletException) {
                shown.update { it.copy(stage = ImportStage.Mapping, failure = failed.failure) }
            }
        }
    }

    /** Delete what the import made. */
    fun undo() {
        val made = shown.value.report?.created.orEmpty()
        if (made.isEmpty()) return
        viewModelScope.launch {
            try {
                importer.undo(made)
                shown.update { it.copy(undone = true) }
                announcements.say(Announcement(SharedWords.importDeleted(made.size)))
            } catch (failed: TrackletException) {
                announcements.say(
                    Announcement((failed.failure as? Failure.Refused)?.message() ?: SharedWords.importNotDeleted)
                )
            }
        }
    }

    /** Back to choosing a file. */
    fun again() {
        csv = ""
        shown.update { ImportState(teams = it.teams, team = it.team) }
    }

    private fun plan(columns: List<ImportColumn?>?) {
        val team = shown.value.team ?: return
        viewModelScope.launch {
            try {
                val report = importer.plan(team, csv, columns)
                shown.update {
                    it.copy(stage = ImportStage.Mapping, report = report, columns = report.columns, failure = null)
                }
            } catch (failed: TrackletException) {
                // A file that cannot be read goes back to the first step, with the server's words.
                shown.update {
                    it.copy(
                        stage = if (it.report ==
                            null
                        ) {
                            ImportStage.Pick
                        } else {
                            ImportStage.Mapping
                        },
                        failure = failed.failure
                    )
                }
            }
        }
    }
}
