package app.tavren.tracklet.feature.issues.initiatives

import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.saveable.rememberSaveable
import androidx.compose.runtime.setValue
import app.tavren.tracklet.designsystem.DesktopField
import app.tavren.tracklet.designsystem.FormChoice
import app.tavren.tracklet.designsystem.FormColors
import app.tavren.tracklet.designsystem.FormDay
import app.tavren.tracklet.designsystem.FormDialog
import app.tavren.tracklet.designsystem.FormRow
import app.tavren.tracklet.model.Directory
import app.tavren.tracklet.model.InitiativeStatus
import app.tavren.tracklet.model.NewInitiative
import app.tavren.tracklet.model.PlanColors
import app.tavren.tracklet.presentation.SharedWords
import app.tavren.tracklet.presentation.formatDay
import app.tavren.tracklet.presentation.label

@Composable
internal fun NewInitiativeDialog(
    directory: Directory?,
    today: Long,
    onCreate: (NewInitiative) -> Unit,
    onClose: () -> Unit
) {
    var name by rememberSaveable { mutableStateOf("") }
    var summary by rememberSaveable { mutableStateOf("") }
    var status by rememberSaveable { mutableStateOf(InitiativeStatus.Planned) }
    var owner by rememberSaveable { mutableStateOf(directory?.myId) }
    var target by rememberSaveable { mutableStateOf<Long?>(null) }
    var color by rememberSaveable { mutableStateOf(PlanColors[6]) }
    FormDialog(
        SharedWords.initiativesNew,
        SharedWords.initiativesCreate,
        onClose,
        {
            onCreate(NewInitiative(name.trim(), summary.trim(), status, owner, target, color))
            onClose()
        },
        enabled = name.isNotBlank()
    ) {
        DesktopField(name, { name = it }, SharedWords.browseName)
        DesktopField(summary, { summary = it }, SharedWords.browseSummary)
        FormRow {
            FormChoice(SharedWords.propertyStatus, InitiativeStatus.entries.map { it to it.label() }, status) {
                status =
                    it
            }
            val people = directory?.members().orEmpty().map { it.id to it.name }
            FormChoice<String?>(SharedWords.initiativesOwner, listOf(null to SharedWords.chooseNone) + people, owner) {
                owner =
                    it
            }
            FormDay(SharedWords.browseTarget, target, target?.let { formatDay(it, today) }, today) { target = it }
        }
        FormColors(PlanColors, color) { color = it }
    }
}
