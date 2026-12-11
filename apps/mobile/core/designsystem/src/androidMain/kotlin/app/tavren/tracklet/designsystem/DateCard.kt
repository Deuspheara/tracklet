package app.tavren.tracklet.designsystem

import androidx.compose.material3.DatePicker
import androidx.compose.material3.DatePickerDefaults
import androidx.compose.material3.DatePickerDialog
import androidx.compose.material3.ExperimentalMaterial3Api
import androidx.compose.material3.rememberDatePickerState
import androidx.compose.runtime.Composable
import app.tavren.tracklet.presentation.SharedWords

private const val DAY_MILLIS = 86_400_000L

/** A calendar over the screen. `day` and what is picked are days since 1970-01-01. */
@OptIn(ExperimentalMaterial3Api::class)
@Composable
fun DateCard(day: Long, onPick: (Long) -> Unit, onClose: () -> Unit) {
    CoversScreen()
    val state = rememberDatePickerState(initialSelectedDateMillis = day * DAY_MILLIS)
    val colors = DatePickerDefaults.colors(containerColor = Tracklet.colors.popover)
    DatePickerDialog(
        onDismissRequest = onClose,
        confirmButton = {
            WordButton(SharedWords.viewSetDate, {
                state.selectedDateMillis?.let { onPick(it / DAY_MILLIS) } ?: onClose()
            })
        },
        dismissButton = { WordButton(SharedWords.viewCancel, onClose, quiet = true) },
        colors = colors
    ) {
        DatePicker(state, colors = colors)
    }
}
