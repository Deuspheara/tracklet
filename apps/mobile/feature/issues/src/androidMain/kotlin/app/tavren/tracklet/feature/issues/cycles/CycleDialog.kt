package app.tavren.tracklet.feature.issues.cycles

import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableIntStateOf
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.saveable.rememberSaveable
import androidx.compose.runtime.setValue
import app.tavren.tracklet.designsystem.DesktopField
import app.tavren.tracklet.designsystem.FormChoice
import app.tavren.tracklet.designsystem.FormDay
import app.tavren.tracklet.designsystem.FormDialog
import app.tavren.tracklet.designsystem.FormRow
import app.tavren.tracklet.model.CycleEdit
import app.tavren.tracklet.model.CycleSummary
import app.tavren.tracklet.model.NewCycle
import app.tavren.tracklet.presentation.SharedWords
import app.tavren.tracklet.presentation.cycleEnd
import app.tavren.tracklet.presentation.cycleWeeks
import app.tavren.tracklet.presentation.editedCycleEnd
import app.tavren.tracklet.presentation.formatDay
import app.tavren.tracklet.presentation.nextCycleNumber
import app.tavren.tracklet.presentation.nextCycleStart
import app.tavren.tracklet.presentation.overlappedCycle

/**
 * A cycle to make in one of the person's teams, starting after its last, or the one being changed.
 * It stays until the server has taken it, so that nothing typed is lost to a refusal.
 */
@Composable
internal fun CycleDialog(
    state: CyclesState,
    onClose: () -> Unit,
    editing: CycleSummary? = null,
    onCreate: (NewCycle) -> Unit = {},
    onEdit: (String, CycleEdit) -> Unit = { _, _ -> }
) {
    var team by rememberSaveable { mutableStateOf(editing?.teamId ?: state.teams.keys.firstOrNull().orEmpty()) }
    var name by rememberSaveable { mutableStateOf(editing?.name.orEmpty()) }
    var description by rememberSaveable { mutableStateOf(editing?.description.orEmpty()) }
    var chosen by rememberSaveable { mutableStateOf(editing?.startsOn) }
    var weeks by rememberSaveable { mutableIntStateOf(editing?.let(::cycleWeeks) ?: 2) }
    val start = chosen ?: nextCycleStart(state.cycles, team, state.today)
    val end = editing?.let { editedCycleEnd(it, start, weeks) } ?: cycleEnd(start, weeks)
    val overlap = overlappedCycle(state.cycles, team, start, end, editing?.id)
    val before = remember { state.saved }
    LaunchedEffect(state.saved) { if (state.saved != before) onClose() }
    val refusal = if (editing == null) SharedWords.cyclesNotCreated else SharedWords.cyclesNotSaved
    FormDialog(
        if (editing == null) SharedWords.cyclesNew else SharedWords.cyclesEdit,
        if (editing == null) SharedWords.cyclesCreateCycle else SharedWords.cyclesSave,
        onClose,
        {
            val told = description.trim()
            if (editing == null) {
                val number = nextCycleNumber(state.cycles, team)
                onCreate(NewCycle(team, number, name.trim(), told, start, end))
            } else {
                val changed = told.takeIf { it != editing.description }
                onEdit(editing.id, CycleEdit(name.trim(), start, end, changed))
            }
        },
        enabled = !state.busy && team.isNotEmpty() && overlap == null,
        error = overlap?.let {
            SharedWords.cyclesOverlaps(it.title, formatDay(it.startsOn, state.today), formatDay(it.endsOn, state.today))
        } ?: refusal.takeIf { state.refused }
    ) {
        DesktopField(name, { name = it }, SharedWords.cyclesName)
        DesktopField(description, { description = it }, SharedWords.cyclesDescription)
        FormRow {
            if (editing == null && state.teams.size > 1) {
                FormChoice(SharedWords.cyclesTeam, state.teams.toList(), team) {
                    team = it
                    chosen = null
                }
            }
            FormDay(SharedWords.cyclesStarts, start, formatDay(start, state.today), state.today) { chosen = it }
            val lengths = (1..maxOf(4, weeks)).map { it to SharedWords.cyclesWeeks(it) }
            FormChoice(SharedWords.cyclesLength, lengths, weeks) { weeks = it }
        }
    }
}
