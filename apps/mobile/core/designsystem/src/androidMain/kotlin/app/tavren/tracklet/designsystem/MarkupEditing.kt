/** What the editor does to the words being typed, in a Compose field. */
package app.tavren.tracklet.designsystem

import androidx.compose.ui.text.TextRange
import androidx.compose.ui.text.input.TextFieldValue
import app.tavren.tracklet.model.LineKind
import app.tavren.tracklet.presentation.Typing
import app.tavren.tracklet.presentation.named
import app.tavren.tracklet.presentation.namedAt
import app.tavren.tracklet.presentation.toggled

private fun TextFieldValue.typing() = Typing(text, selection.start)

private fun Typing.value() = TextFieldValue(text, TextRange(caret))

internal fun toggled(value: TextFieldValue, kind: LineKind): TextFieldValue = toggled(value.typing(), kind).value()

/** The name being typed after an `@` just before the caret, or null when none is. */
internal fun namedAt(value: TextFieldValue): String? = if (value.selection.collapsed) namedAt(value.typing()) else null

internal fun named(value: TextFieldValue, written: String): TextFieldValue =
    if (namedAt(value) == null) value else named(value.typing(), written).value()
