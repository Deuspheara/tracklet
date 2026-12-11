package app.tavren.tracklet.feature.issues.cycles

import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableIntStateOf
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.saveable.rememberSaveable
import androidx.compose.runtime.setValue
import app.tavren.tracklet.designsystem.DesktopField
import app.tavren.tracklet.designsystem.FormChoice
import app.tavren.tracklet.designsystem.FormDay
import app.tavren.tracklet.designsystem.FormDialog
import app.tavren.tracklet.designsystem.FormRow
import app.tavren.tracklet.model.NewCycle
import app.tavren.tracklet.presentation.SharedWords
import app.tavren.tracklet.presentation.cycleEnd
import app.tavren.tracklet.presentation.formatDay
import app.tavren.tracklet.presentation.nextCycleNumber
import app.tavren.tracklet.presentation.nextCycleStart
import app.tavren.tracklet.presentation.overlappedCycle

/** A new cycle of one of the person's teams, starting after its last. */
@Composable
internal fun NewCycleDialog(state: CyclesState, onCreate: (NewCycle) -> Unit, onClose: () -> Unit) {
    var team by rememberSaveable { mutableStateOf(state.teams.keys.firstOrNull().orEmpty()) }
    var name by rememberSaveable { mutableStateOf("") }
    var description by rememberSaveable { mutableStateOf("") }
    var chosen by rememberSaveable { mutableStateOf<Long?>(null) }
    var weeks by rememberSaveable { mutableIntStateOf(2) }
    val start = chosen ?: nextCycleStart(state.cycles, team, state.today)
    val end = cycleEnd(start, weeks)
    val overlap = overlappedCycle(state.cycles, team, start, end)
    FormDialog(
        SharedWords.cyclesNew,
        SharedWords.cyclesCreateCycle,
        onClose,
        {
            val number = nextCycleNumber(state.cycles, team)
            onCreate(NewCycle(team, number, name.trim(), description.trim(), start, end))
            onClose()
        },
        enabled = team.isNotEmpty() && overlap == null,
        error = overlap?.let {
            SharedWords.cyclesOverlaps(it.title, formatDay(it.startsOn, state.today), formatDay(it.endsOn, state.today))
        }
    ) {
        DesktopField(name, { name = it }, SharedWords.cyclesName)
        DesktopField(description, { description = it }, SharedWords.cyclesDescription)
        FormRow {
            if (state.teams.size > 1) {
                FormChoice(SharedWords.cyclesTeam, state.teams.toList(), team) {
                    team = it
                    chosen = null
                }
            }
            FormDay(SharedWords.cyclesStarts, start, formatDay(start, state.today), state.today) { chosen = it }
            FormChoice(SharedWords.cyclesLength, (1..4).map { it to SharedWords.cyclesWeeks(it) }, weeks) { weeks = it }
        }
    }
}
