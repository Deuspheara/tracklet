/** A laptop's field for a short form. */
package app.tavren.tracklet.designsystem

import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.material3.OutlinedTextField
import androidx.compose.material3.OutlinedTextFieldDefaults
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.ui.Modifier

/** Material's outlined field in the app's colours; `hint` is shown while it is empty. */
@Composable
fun DesktopField(
    value: String,
    onChange: (String) -> Unit,
    hint: String,
    modifier: Modifier = Modifier,
    singleLine: Boolean = true
) {
    OutlinedTextField(
        value = value,
        onValueChange = onChange,
        modifier = modifier.fillMaxWidth(),
        placeholder = { Text(hint, style = Tracklet.type.body) },
        singleLine = singleLine,
        textStyle = Tracklet.type.body,
        colors = OutlinedTextFieldDefaults.colors(
            focusedBorderColor = Tracklet.colors.accent,
            unfocusedBorderColor = Tracklet.colors.borderStrong,
            focusedTextColor = Tracklet.colors.text,
            unfocusedTextColor = Tracklet.colors.text,
            cursorColor = Tracklet.colors.accent
        )
    )
}
