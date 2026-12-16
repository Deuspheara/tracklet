package app.tavren.tracklet.designsystem

import androidx.compose.foundation.background
import androidx.compose.foundation.horizontalScroll
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.offset
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.foundation.text.BasicTextField
import androidx.compose.foundation.text.KeyboardOptions
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.graphics.SolidColor
import androidx.compose.ui.graphics.vector.ImageVector
import androidx.compose.ui.semantics.clearAndSetSemantics
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.text.input.KeyboardCapitalization
import androidx.compose.ui.unit.dp
import app.tavren.tracklet.designsystem.generated.TrackletIcons
import app.tavren.tracklet.model.LineKind
import app.tavren.tracklet.model.Person
import app.tavren.tracklet.presentation.formatKinds
import app.tavren.tracklet.presentation.said

/** How many people are formatKinds for a name being typed. */
private const val SUGGESTED = 4

private fun LineKind.glyph(): ImageVector = when (this) {
    LineKind.Heading2 -> TrackletIcons.Heading
    LineKind.Bullet -> TrackletIcons.List
    LineKind.Numbered -> TrackletIcons.ListNumbered
    LineKind.Todo -> TrackletIcons.ListChecks
    LineKind.Quote -> TrackletIcons.Quote
    else -> TrackletIcons.Code
}

/**
 * Words that become rich text: typed with a mark at the start of a line for its kind, which the
 * bar under the field puts there, and with `@` for naming one of `people`, who are formatKinds as the
 * name is typed. The field takes the room the modifier gives; what is formatKinds and the bar stand
 * under it.
 */
@Composable
fun MarkupEditor(
    text: String,
    onChange: (String) -> Unit,
    placeholder: String,
    people: List<Person>,
    onMention: (Person) -> Unit,
    modifier: Modifier = Modifier,
    fieldModifier: Modifier = Modifier,
    formatting: Boolean = true,
    /** For a field at the foot of a screen: who is formatKinds stands over it. */
    choicesAbove: Boolean = false,
    /** For a one-line pill: its line stands in the middle of the height the pill keeps. */
    centered: Boolean = false
) {
    val typed = rememberTyped(text, onChange)
    val choices: @Composable () -> Unit = {
        MentionChoices(namedAt(typed.value), people) { person ->
            typed.edit(named(typed.value, "@${person.name}"))
            onMention(person)
        }
    }
    Column(modifier) {
        if (choicesAbove) choices()
        BasicTextField(
            value = typed.value,
            onValueChange = typed.edit,
            modifier = fieldModifier.fillMaxWidth().semantics {
                if (typed.value.text.isEmpty()) contentDescription = placeholder
            },
            textStyle = Tracklet.type.body.copy(color = Tracklet.colors.text),
            cursorBrush = SolidColor(Tracklet.colors.accent),
            keyboardOptions = KeyboardOptions(capitalization = KeyboardCapitalization.Sentences),
            decorationBox = { field ->
                Box(contentAlignment = if (centered) Alignment.CenterStart else Alignment.TopStart) {
                    if (typed.value.text.isEmpty()) {
                        Text(
                            placeholder,
                            style = Tracklet.type.body,
                            color = Tracklet.colors.textQuaternary,
                            modifier = Modifier.clearAndSetSemantics {}
                        )
                    }
                    field()
                }
            }
        )
        if (!choicesAbove) choices()
        if (formatting) {
            // Pulled out by what a button keeps round its glyph, so that the first stands under the text.
            Row(Modifier.fillMaxWidth().offset(x = -Space.lg).horizontalScroll(rememberScrollState())) {
                formatKinds.forEach { kind ->
                    GlyphButton(kind.glyph(), kind.said(), { typed.edit(toggled(typed.value, kind)) })
                }
            }
        }
    }
}

/** The people whose name holds what is being typed after an `@`. */
@Composable
fun MentionChoices(typed: String?, people: List<Person>, onChoose: (Person) -> Unit) {
    if (typed == null) return
    val found = people.filter { it.name.contains(typed, ignoreCase = true) }.take(SUGGESTED)
    if (found.isEmpty()) return
    Column(
        Modifier
            .fillMaxWidth()
            .padding(vertical = Space.xs)
            .background(Tracklet.colors.popover, RoundedCornerShape(14.dp))
    ) {
        found.forEach { person ->
            PickerRow(person.name, false, { onChoose(person) }, { Avatar(person, size = 22.dp) })
        }
    }
}
