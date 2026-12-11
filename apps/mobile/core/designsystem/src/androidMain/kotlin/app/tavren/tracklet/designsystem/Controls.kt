package app.tavren.tracklet.designsystem

import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.foundation.text.BasicTextField
import androidx.compose.foundation.text.KeyboardActions
import androidx.compose.foundation.text.KeyboardOptions
import androidx.compose.material3.Button
import androidx.compose.material3.ButtonColors
import androidx.compose.material3.ButtonDefaults
import androidx.compose.material3.ExperimentalMaterial3ExpressiveApi
import androidx.compose.material3.Text
import androidx.compose.material3.TextButton
import androidx.compose.runtime.Composable
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.graphics.SolidColor
import androidx.compose.ui.semantics.clearAndSetSemantics
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.contentType
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.text.TextStyle
import androidx.compose.ui.unit.dp
import app.tavren.tracklet.presentation.SharedWords

/** The screen's main action. */
@OptIn(ExperimentalMaterial3ExpressiveApi::class)
@Composable
fun PrimaryButton(
    label: String,
    onClick: () -> Unit,
    enabled: Boolean = true,
    busy: Boolean = false,
    colors: ButtonColors = ButtonDefaults.buttonColors(
        disabledContainerColor = Tracklet.colors.controlActive,
        disabledContentColor = Tracklet.colors.textQuaternary
    )
) {
    Button(
        onClick = onClick,
        shapes = ButtonDefaults.shapes(),
        enabled = enabled && !busy,
        modifier = Modifier
            .fillMaxWidth()
            .heightIn(min = ButtonDefaults.MediumContainerHeight)
            // The indicator takes the label's place: the button keeps saying what it is doing.
            .then(
                if (busy) {
                    Modifier.semantics {
                        contentDescription = SharedWords.controlWorkingLabel(label)
                    }
                } else {
                    Modifier
                }
            ),
        colors = colors
    ) {
        if (busy) {
            Loading(SharedWords.controlWorking, color = Tracklet.colors.textTertiary)
        } else {
            Text(label, style = Tracklet.type.bodyStrong)
        }
    }
}

/** The other action of a screen, on a quiet fill. */
@Composable
fun SecondaryButton(label: String, onClick: () -> Unit, enabled: Boolean = true, busy: Boolean = false) {
    PrimaryButton(
        label,
        onClick,
        enabled,
        busy,
        colors = ButtonDefaults.buttonColors(
            containerColor = Tracklet.colors.controlActive,
            contentColor = Tracklet.colors.text,
            disabledContainerColor = Tracklet.colors.controlActive,
            disabledContentColor = Tracklet.colors.textQuaternary
        )
    )
}

/** A quieter action, as a word; [quiet] for one that most people never need. */
@OptIn(ExperimentalMaterial3ExpressiveApi::class)
@Composable
fun WordButton(label: String, onClick: () -> Unit, enabled: Boolean = true, quiet: Boolean = false) {
    TextButton(
        onClick = onClick,
        shapes = ButtonDefaults.shapes(),
        enabled = enabled,
        modifier = Modifier.heightIn(min = Space.touch),
        colors = if (quiet) {
            ButtonDefaults.textButtonColors(contentColor = Tracklet.colors.textTertiary)
        } else {
            ButtonDefaults.textButtonColors()
        }
    ) {
        Text(label, style = Tracklet.type.body)
    }
}

/** A text field with a box around it, for forms. */
@Composable
fun FormField(
    value: String,
    onChange: (String) -> Unit,
    label: String,
    keyboard: KeyboardOptions = KeyboardOptions.Default,
    autofill: Autofill? = null,
    modifier: Modifier = Modifier,
    actions: KeyboardActions = KeyboardActions.Default
) {
    PlainField(
        value = value,
        onChange = onChange,
        placeholder = label,
        style = Tracklet.type.body,
        keyboard = keyboard,
        singleLine = true,
        autofill = autofill,
        actions = actions,
        modifier = modifier
            .fillMaxWidth()
            .background(Tracklet.colors.input, RoundedCornerShape(12.dp))
            .border(1.dp, Tracklet.colors.borderStrong, RoundedCornerShape(12.dp))
            .heightIn(min = Space.touch)
            .padding(horizontal = Space.lg, vertical = Space.md)
    )
}

/** A text field with nothing around it, as a title or a description is written. */
@Composable
fun PlainField(
    value: String,
    onChange: (String) -> Unit,
    placeholder: String,
    style: TextStyle,
    modifier: Modifier = Modifier,
    keyboard: KeyboardOptions = KeyboardOptions.Default,
    singleLine: Boolean = false,
    autofill: Autofill? = null,
    actions: KeyboardActions = KeyboardActions.Default
) {
    val typed = rememberTyped(value, onChange)
    BasicTextField(
        value = typed.value,
        onValueChange = typed.edit,
        // An empty field is named by its placeholder; a filled one is read as what it holds.
        modifier = modifier.semantics {
            if (typed.value.text.isEmpty()) contentDescription = placeholder
            if (autofill != null) contentType = contentTypeOf(autofill)
        },
        textStyle = style.copy(color = Tracklet.colors.text),
        cursorBrush = SolidColor(Tracklet.colors.accent),
        keyboardOptions = keyboard,
        keyboardActions = actions,
        singleLine = singleLine,
        decorationBox = { field ->
            Box(contentAlignment = Alignment.TopStart) {
                if (typed.value.text.isEmpty()) {
                    Text(
                        placeholder,
                        style = style,
                        color = Tracklet.colors.textQuaternary,
                        modifier = Modifier.clearAndSetSemantics {}
                    )
                }
                field()
            }
        }
    )
}
