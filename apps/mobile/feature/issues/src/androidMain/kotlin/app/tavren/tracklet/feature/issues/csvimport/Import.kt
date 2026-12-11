/** Importing issues from a CSV file on a wide window: the file, its columns, the dry run, the report. */
package app.tavren.tracklet.feature.issues.csvimport

import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.verticalScroll
import androidx.compose.material3.DropdownMenu
import androidx.compose.material3.DropdownMenuItem
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.semantics.heading
import androidx.compose.ui.semantics.semantics
import androidx.lifecycle.compose.collectAsStateWithLifecycle
import app.tavren.tracklet.designsystem.CapsuleChoice
import app.tavren.tracklet.designsystem.DesktopButton
import app.tavren.tracklet.designsystem.LocalLook
import app.tavren.tracklet.designsystem.Look
import app.tavren.tracklet.designsystem.Notice
import app.tavren.tracklet.designsystem.PrimaryButton
import app.tavren.tracklet.designsystem.Screen
import app.tavren.tracklet.designsystem.ScreenHeader
import app.tavren.tracklet.designsystem.Space
import app.tavren.tracklet.designsystem.Tracklet
import app.tavren.tracklet.designsystem.WordButton
import app.tavren.tracklet.designsystem.generated.TrackletIcons
import app.tavren.tracklet.designsystem.readingColumn
import app.tavren.tracklet.model.Failure
import app.tavren.tracklet.model.ImportColumn
import app.tavren.tracklet.model.ImportReport
import app.tavren.tracklet.presentation.SharedWords
import app.tavren.tracklet.presentation.label
import app.tavren.tracklet.presentation.message
import org.koin.compose.viewmodel.koinViewModel

/** What the import page asks of its model. */
internal data class ImportActions(
    val pickFile: () -> Unit = {},
    val chooseTeam: (String) -> Unit = {},
    val setColumn: (Int, ImportColumn?) -> Unit = { _, _ -> },
    val run: () -> Unit = {},
    val undo: () -> Unit = {},
    val again: () -> Unit = {}
)

@Composable
fun ImportScreen(model: ImportViewModel = koinViewModel()) {
    val state by model.state.collectAsStateWithLifecycle()
    val actions = remember(model) {
        ImportActions(model::pickFile, model::chooseTeam, model::setColumn, model::run, model::undo, model::again)
    }
    ImportContent(state, actions)
}

@Composable
internal fun ImportContent(state: ImportState, actions: ImportActions) {
    Screen {
        Column(Modifier.fillMaxSize()) {
            ScreenHeader(SharedWords.navImport, TrackletIcons.Import) {
                if (state.teams.size > 1 && state.stage != ImportStage.Done) {
                    CapsuleChoice(state.teams.map { it.id to it.name }, state.team.orEmpty(), actions.chooseTeam)
                }
            }
            val report = state.report
            when {
                state.team == null -> Notice(SharedWords.triageNoTeam)

                state.stage == ImportStage.Pick -> Pick(state.failure, actions)

                state.stage == ImportStage.Reading -> Notice(
                    SharedWords.importReading(state.file.orEmpty()),
                    loading = true
                )

                state.stage == ImportStage.Running -> Notice(SharedWords.importRunning, loading = true)

                report == null -> Notice(SharedWords.importNothing)

                state.stage == ImportStage.Done -> Done(report, state.undone, actions)

                else -> Mapping(state, report, actions)
            }
        }
    }
}

@Composable
private fun Pick(failure: Failure?, actions: ImportActions) {
    Notice(
        SharedWords.importFromCsv,
        failure?.message() ?: SharedWords.importFromCsvHint,
        glyph = null
    ) {
        if (LocalLook.current == Look.Desktop) {
            DesktopButton(
                actions.pickFile,
                label = SharedWords.importChooseFile,
                glyph = TrackletIcons.Import,
                chosen = true
            )
        } else {
            PrimaryButton(SharedWords.importChooseFile, actions.pickFile)
        }
    }
}

@Composable
private fun Mapping(state: ImportState, report: ImportReport, actions: ImportActions) {
    Column(
        Modifier
            .fillMaxSize()
            .verticalScroll(rememberScrollState())
            .readingColumn()
            .padding(horizontal = Space.screen),
        verticalArrangement = Arrangement.spacedBy(Space.sm)
    ) {
        Text(
            SharedWords.importSummary(state.file.orEmpty(), report.rows, report.ready),
            style = Tracklet.type.body,
            color = Tracklet.colors.text
        )
        Heading(SharedWords.importColumns)
        report.headers.forEachIndexed { index, header ->
            Row(
                Modifier.fillMaxWidth(),
                horizontalArrangement = Arrangement.spacedBy(Space.md),
                verticalAlignment = Alignment.CenterVertically
            ) {
                Text(header, Modifier.weight(1f), style = Tracklet.type.secondary, color = Tracklet.colors.text)
                ColumnChoice(state.columns.getOrNull(index)) { actions.setColumn(index, it) }
            }
        }
        if (ImportColumn.Title !in state.columns) {
            Text(SharedWords.importChooseTitleColumn, style = Tracklet.type.caption, color = Tracklet.colors.warn)
        }
        if (report.newLabels.isNotEmpty()) {
            Text(
                SharedWords.importNewLabels(report.newLabels.joinToString(", ")),
                style = Tracklet.type.caption,
                color = Tracklet.colors.textSecondary
            )
        }
        if (report.preview.isNotEmpty()) {
            Heading(SharedWords.importFirstRows)
            report.preview.take(PREVIEWED).forEach {
                Text(it, style = Tracklet.type.secondary, color = Tracklet.colors.textSecondary, maxLines = 1)
            }
        }
        if (report.problems.isNotEmpty()) {
            Heading(SharedWords.importRowsWithProblem(report.problems.size))
            report.problems.take(PROBLEMS).forEach {
                Text(
                    SharedWords.importRowProblem(it.row, it.message),
                    style = Tracklet.type.caption,
                    color = Tracklet.colors.danger
                )
            }
        }
        state.failure?.let { Text(it.message(), style = Tracklet.type.caption, color = Tracklet.colors.danger) }
        PrimaryButton(SharedWords.importRun(report.ready), actions.run, enabled = state.canRun)
    }
}

@Composable
private fun ColumnChoice(chosen: ImportColumn?, onChoose: (ImportColumn?) -> Unit) {
    var open by remember { mutableStateOf(false) }
    Box {
        WordButton(chosen?.label() ?: SharedWords.importSkip, { open = true }, quiet = chosen == null)
        DropdownMenu(open, { open = false }) {
            DropdownMenuItem(
                text = { Text(SharedWords.importSkip) },
                onClick = {
                    open = false
                    onChoose(null)
                }
            )
            ImportColumn.entries.forEach { column ->
                DropdownMenuItem(
                    text = { Text(column.label()) },
                    onClick = {
                        open = false
                        onChoose(column)
                    }
                )
            }
        }
    }
}

@Composable
private fun Done(report: ImportReport, undone: Boolean, actions: ImportActions) {
    Column(
        Modifier.fillMaxSize().padding(horizontal = Space.screen),
        verticalArrangement = Arrangement.spacedBy(Space.sm)
    ) {
        val made = report.created.size
        Text(
            if (undone) SharedWords.importDeletedAgain(made) else SharedWords.importImported(made),
            style = Tracklet.type.body,
            color = Tracklet.colors.text
        )
        if (report.problems.isNotEmpty()) {
            Text(
                SharedWords.importLeftOut(report.problems.size),
                style = Tracklet.type.secondary,
                color = Tracklet.colors.textSecondary
            )
        }
        Row(horizontalArrangement = Arrangement.spacedBy(Space.sm)) {
            if (!undone && made > 0) WordButton(SharedWords.noticeUndo, actions.undo)
            WordButton(SharedWords.importAgain, actions.again, quiet = true)
        }
    }
}

@Composable
private fun Heading(text: String) {
    Text(
        text,
        Modifier.padding(top = Space.sm).semantics { heading() },
        style = Tracklet.type.bodyStrong,
        color = Tracklet.colors.text
    )
}

private const val PREVIEWED = 5
private const val PROBLEMS = 5
