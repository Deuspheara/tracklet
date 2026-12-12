package app.tavren.tracklet.feature.browse

import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.saveable.rememberSaveable
import androidx.compose.runtime.setValue
import app.tavren.tracklet.designsystem.DesktopField
import app.tavren.tracklet.designsystem.FormChoice
import app.tavren.tracklet.designsystem.FormColors
import app.tavren.tracklet.designsystem.FormDay
import app.tavren.tracklet.designsystem.FormDialog
import app.tavren.tracklet.designsystem.FormRow
import app.tavren.tracklet.model.Directory
import app.tavren.tracklet.model.NewProject
import app.tavren.tracklet.model.PlanColors
import app.tavren.tracklet.model.ProjectStatus
import app.tavren.tracklet.model.ViewDraft
import app.tavren.tracklet.model.ViewScope
import app.tavren.tracklet.presentation.SharedWords
import app.tavren.tracklet.presentation.formatDay
import app.tavren.tracklet.presentation.label
import app.tavren.tracklet.presentation.today

@Composable
internal fun NewProjectDialog(
    directory: Directory?,
    onCreate: (NewProject) -> Unit,
    onClose: () -> Unit,
    now: Long = remember { today() }
) {
    var name by rememberSaveable { mutableStateOf("") }
    var summary by rememberSaveable { mutableStateOf("") }
    var status by rememberSaveable { mutableStateOf(ProjectStatus.Planned) }
    var lead by rememberSaveable { mutableStateOf<String?>(null) }
    var start by rememberSaveable { mutableStateOf<Long?>(now) }
    var target by rememberSaveable { mutableStateOf<Long?>(null) }
    var color by rememberSaveable { mutableStateOf(PlanColors[6]) }
    val backwards = start.let { from -> target?.let { from != null && it < from } == true }
    FormDialog(
        SharedWords.browseNewProject,
        SharedWords.browseCreateProject,
        onClose,
        {
            onCreate(NewProject(name.trim(), summary.trim(), status, lead, start, target, color))
            onClose()
        },
        enabled = name.isNotBlank() && !backwards,
        error = SharedWords.projectSaidDatesOrder.takeIf { backwards }
    ) {
        DesktopField(name, { name = it }, SharedWords.browseName)
        DesktopField(summary, { summary = it }, SharedWords.browseSummary)
        FormRow {
            FormChoice(
                SharedWords.propertyStatus,
                ProjectStatus.entries.map { it to it.label() },
                status
            ) { status = it }
            val people = directory?.members().orEmpty().map { it.id to it.name }
            FormChoice<String?>(SharedWords.browseLead, listOf(null to SharedWords.chooseNone) + people, lead) {
                lead =
                    it
            }
            FormDay(SharedWords.browseStart, start, start?.let { formatDay(it, now) }, now) { start = it }
            FormDay(SharedWords.browseTarget, target, target?.let { formatDay(it, now) }, now) { target = it }
        }
        FormColors(PlanColors, color) { color = it }
    }
}

@Composable
internal fun NewViewDialog(directory: Directory?, onCreate: (ViewDraft) -> Unit, onClose: () -> Unit) {
    val teams = directory?.myTeams.orEmpty()
    var name by rememberSaveable { mutableStateOf("") }
    var scope by rememberSaveable { mutableStateOf(ViewScope.Me) }
    var team by rememberSaveable { mutableStateOf(teams.firstOrNull()?.id) }
    FormDialog(
        SharedWords.browseNewView,
        SharedWords.browseCreateView,
        onClose,
        {
            val kept = team.takeIf { scope == ViewScope.Team }
            onCreate(ViewDraft(null, name.trim(), kept, shared = scope != ViewScope.Me))
            onClose()
        },
        enabled = name.isNotBlank() && (scope != ViewScope.Team || team != null)
    ) {
        DesktopField(name, { name = it }, SharedWords.browseName)
        FormRow {
            FormChoice(
                SharedWords.browseVisibleTo,
                listOf(
                    ViewScope.Me to SharedWords.browseOnlyMine,
                    ViewScope.Team to SharedWords.chooseTeam,
                    ViewScope.Everyone to SharedWords.navWorkspace
                ),
                scope
            ) { scope = it }
            if (scope == ViewScope.Team) {
                FormChoice<String?>(SharedWords.chooseTeam, teams.map { it.id to it.name }, team) { team = it }
            }
        }
    }
}
