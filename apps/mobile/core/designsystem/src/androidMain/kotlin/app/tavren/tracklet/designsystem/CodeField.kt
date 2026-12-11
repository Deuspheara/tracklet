package app.tavren.tracklet.designsystem

import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.interaction.MutableInteractionSource
import androidx.compose.foundation.interaction.collectIsFocusedAsState
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.foundation.text.BasicTextField
import androidx.compose.foundation.text.KeyboardOptions
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.remember
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.alpha
import androidx.compose.ui.focus.FocusRequester
import androidx.compose.ui.focus.focusRequester
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.SolidColor
import androidx.compose.ui.semantics.clearAndSetSemantics
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.contentType
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.text.TextRange
import androidx.compose.ui.text.TextStyle
import androidx.compose.ui.text.input.KeyboardType
import androidx.compose.ui.unit.dp
import app.tavren.tracklet.presentation.SharedWords

/**
 * A mailed code of [length] digits, one box each. One real field lies under the boxes, so that
 * pasting, autofill and screen readers work on the whole code. [refused] outlines the boxes; [name] is what a
 * screen reader calls the field.
 */
@Composable
fun CodeField(
    code: String,
    onChange: (String) -> Unit,
    focus: FocusRequester,
    refused: Boolean = false,
    enabled: Boolean = true,
    length: Int = 6,
    name: String = SharedWords.controlSignInCode
) {
    val colors = Tracklet.colors
    val interaction = remember { MutableInteractionSource() }
    val focused by interaction.collectIsFocusedAsState()
    // A pasted "123 456" is the code too.
    val typed = rememberTyped(code, onChange) { words -> words.filter { it in '0'..'9' }.take(length) }
    val digits = typed.value.text
    BasicTextField(
        // The caret stays after the last digit: the boxes show no other.
        value = typed.value.copy(selection = TextRange(digits.length)),
        onValueChange = typed.edit,
        modifier = Modifier
            .fillMaxWidth()
            .focusRequester(focus)
            .semantics {
                contentDescription = name
                contentType = contentTypeOf(Autofill.EmailCode)
            },
        enabled = enabled,
        textStyle = TextStyle(color = Color.Transparent),
        cursorBrush = SolidColor(Color.Transparent),
        keyboardOptions = KeyboardOptions(autoCorrectEnabled = false, keyboardType = KeyboardType.Number),
        singleLine = true,
        interactionSource = interaction,
        decorationBox = { field ->
            Box {
                Box(Modifier.matchParentSize().alpha(0f)) { field() }
                Row(
                    Modifier.fillMaxWidth().clearAndSetSemantics {},
                    horizontalArrangement = Arrangement.spacedBy(Space.sm)
                ) {
                    repeat(length) { place ->
                        val next = focused && enabled && place == digits.length
                        val shape = RoundedCornerShape(12.dp)
                        Box(
                            Modifier
                                .weight(1f)
                                .height(58.dp)
                                .background(colors.input, shape)
                                .border(
                                    if (next || refused) 1.5.dp else 1.dp,
                                    when {
                                        refused -> colors.danger
                                        next -> colors.accent
                                        else -> colors.borderStrong
                                    },
                                    shape
                                ),
                            contentAlignment = Alignment.Center
                        ) {
                            val digit = digits.getOrNull(place)
                            if (digit != null) {
                                Text(digit.toString(), style = Tracklet.type.largeTitle, color = colors.text)
                            } else if (next) {
                                Box(Modifier.size(width = 2.dp, height = 26.dp).background(colors.accent))
                            }
                        }
                    }
                }
            }
        }
    )
}
