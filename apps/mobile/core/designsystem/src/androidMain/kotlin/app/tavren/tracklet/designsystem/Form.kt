package app.tavren.tracklet.designsystem

import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.ExperimentalLayoutApi
import androidx.compose.foundation.layout.FlowRow
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.foundation.verticalScroll
import androidx.compose.material3.Button
import androidx.compose.material3.ButtonDefaults
import androidx.compose.material3.ExperimentalMaterial3ExpressiveApi
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.heading
import androidx.compose.ui.semantics.selected
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.unit.dp
import app.tavren.tracklet.presentation.SharedWords

/**
 * A laptop's dialog for making something: a title, the fields, why it cannot be made yet, and the
 * two words at its foot. It stays open on a press outside, as it holds what was typed.
 */
@OptIn(ExperimentalMaterial3ExpressiveApi::class)
@Composable
fun FormDialog(
    title: String,
    action: String,
    onClose: () -> Unit,
    onSubmit: () -> Unit,
    enabled: Boolean,
    error: String? = null,
    fields: @Composable () -> Unit
) {
    ModalCard(title, onClose, width = 560.dp, scrimCloses = false) {
        Column(
            Modifier
                .weight(1f, fill = false)
                .verticalScroll(rememberScrollState())
                .padding(start = Space.xl, end = Space.xl, top = Space.xl),
            verticalArrangement = Arrangement.spacedBy(Space.md)
        ) {
            Text(
                title,
                Modifier.semantics { heading() },
                style = Tracklet.type.bodyStrong,
                color = Tracklet.colors.text
            )
            fields()
            if (error != null) Text(error, style = Tracklet.type.caption, color = Tracklet.colors.danger)
        }
        val colors = ButtonDefaults.buttonColors(
            disabledContainerColor = Tracklet.colors.controlActive,
            disabledContentColor = Tracklet.colors.textQuaternary
        )
        Row(
            Modifier.fillMaxWidth().padding(horizontal = Space.xl, vertical = Space.lg),
            horizontalArrangement = Arrangement.spacedBy(Space.sm, Alignment.End),
            verticalAlignment = Alignment.CenterVertically
        ) {
            DialogButton(SharedWords.viewCancel, onClose)
            // Material's usual height, level with Cancel; the page-wide PrimaryButton is taller.
            Button(onSubmit, ButtonDefaults.shapes(), enabled = enabled, colors = colors) {
                Text(action, style = Tracklet.type.bodyStrong)
            }
        }
    }
}

/** The chips of a form, side by side and wrapping. */
@OptIn(ExperimentalLayoutApi::class)
@Composable
fun FormRow(content: @Composable () -> Unit) {
    FlowRow(horizontalArrangement = Arrangement.spacedBy(Space.sm)) { content() }
}

/** One of several, said as "Name: value" and chosen from a menu. */
@Composable
fun <T> FormChoice(name: String, choices: List<Pair<T, String>>, chosen: T, onPick: (T) -> Unit) {
    var open by remember { mutableStateOf(false) }
    val words = choices.firstOrNull { it.first == chosen }?.second ?: SharedWords.chooseNone
    DesktopButton({ open = true }, label = SharedWords.controlField(name, words), outlined = true)
    if (open) {
        PickerCard(name, { open = false }) {
            items(choices.size) { index ->
                val (value, label) = choices[index]
                PickerRow(label, value == chosen, {
                    open = false
                    onPick(value)
                })
            }
        }
    }
}

/** A day, or none, chosen on a calendar. `shown` is how the day is said. */
@Composable
fun FormDay(name: String, day: Long?, shown: String?, today: Long, onPick: (Long) -> Unit) {
    var open by remember { mutableStateOf(false) }
    DesktopButton({
        open = true
    }, label = SharedWords.controlField(name, shown ?: SharedWords.chooseNone), outlined = true)
    if (open) {
        DateCard(day ?: today, {
            open = false
            onPick(it)
        }) { open = false }
    }
}

/** The colours something can have, as `#rrggbb`. */
@OptIn(ExperimentalLayoutApi::class)
@Composable
fun FormColors(choices: List<String>, chosen: String, onPick: (String) -> Unit) {
    FlowRow {
        choices.forEachIndexed { index, hex ->
            val on = hex == chosen
            Box(
                Modifier
                    .size(32.dp)
                    .clip(CircleShape)
                    .clickable(role = Role.RadioButton) { onPick(hex) }
                    .semantics {
                        contentDescription = SharedWords.controlColour(index + 1)
                        selected = on
                    },
                contentAlignment = Alignment.Center
            ) {
                Box(
                    Modifier
                        .size(22.dp)
                        .border(2.dp, if (on) Tracklet.colors.text else Color.Transparent, CircleShape)
                        .padding(4.dp)
                        .background(Color(0xFF000000 or hex.removePrefix("#").toLong(16)), CircleShape)
                )
            }
        }
    }
}
