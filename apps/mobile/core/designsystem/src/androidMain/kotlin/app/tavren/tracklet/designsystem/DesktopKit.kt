/**
 * The controls of a laptop's pages ([Look.Desktop]), in the measures of the large-screen design
 * (`prototypes/large-screens/index.html`): a 44 bar over each page, 28 high chips and tabs, and
 * a fill under the pointer on whatever can be pressed.
 */
package app.tavren.tracklet.designsystem

import androidx.compose.foundation.background
import androidx.compose.foundation.clickable
import androidx.compose.foundation.interaction.MutableInteractionSource
import androidx.compose.foundation.interaction.collectIsHoveredAsState
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.RowScope
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.widthIn
import androidx.compose.foundation.layout.wrapContentWidth
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.material3.Icon
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.remember
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.drawBehind
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.graphics.Shape
import androidx.compose.ui.graphics.vector.ImageVector
import androidx.compose.ui.input.pointer.PointerIcon
import androidx.compose.ui.input.pointer.pointerHoverIcon
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.unit.dp

/** The corners of a laptop's controls. */
val DesktopShape = RoundedCornerShape(8.dp)

private val BarHeight = 44.dp
private val ChipHeight = 28.dp

/**
 * What shows that the pointer is over something that can be pressed: a hand, and the hover fill
 * while the pointer, not the keyboard, is in use. `interactions` must be the pressable's own.
 */
@Composable
fun Modifier.desktopHover(interactions: MutableInteractionSource, shape: Shape = DesktopShape): Modifier {
    val hovered by interactions.collectIsHoveredAsState()
    val lit = hovered && !LocalInputModality.current.keyboard
    val fill = Tracklet.colors.rowHover
    return pointerHoverIcon(PointerIcon.Hand).then(if (lit) Modifier.background(fill, shape) else Modifier)
}

/** A bar across the top of a page, closed by a hairline. */
@Composable
fun DesktopBar(content: @Composable RowScope.() -> Unit) {
    val line = Tracklet.colors.borderSubtle
    Row(
        Modifier
            .fillMaxWidth()
            .heightIn(min = BarHeight)
            .drawBehind { drawLine(line, Offset(0f, size.height), Offset(size.width, size.height), 1.dp.toPx()) }
            .padding(horizontal = Space.md),
        horizontalArrangement = Arrangement.spacedBy(Space.sm),
        verticalAlignment = Alignment.CenterVertically,
        content = content
    )
}

/**
 * A small button: a glyph, a word or both, drawn 28 high in a target of the bar's 44. `name` is
 * what is read of one that has no word.
 */
@Composable
fun DesktopButton(
    onClick: () -> Unit,
    label: String? = null,
    glyph: ImageVector? = null,
    name: String? = null,
    chosen: Boolean = false,
    modifier: Modifier = Modifier,
    /** No taller than it is drawn: inside a card, where the bar's target would pad it. */
    compact: Boolean = false
) {
    val interactions = remember { MutableInteractionSource() }
    val colors = Tracklet.colors
    Box(
        modifier
            .heightIn(min = if (compact) ChipHeight else BarHeight)
            .widthIn(min = ChipHeight)
            .clickable(interactions, indication = null, role = Role.Button, onClick = onClick)
            .semantics(mergeDescendants = true) { if (name != null) contentDescription = name },
        contentAlignment = Alignment.Center
    ) {
        Row(
            Modifier
                .heightIn(min = ChipHeight)
                .widthIn(min = ChipHeight)
                .then(if (chosen) Modifier.background(colors.controlActive, DesktopShape) else Modifier)
                .desktopHover(interactions)
                .padding(horizontal = if (label == null) 0.dp else 10.dp),
            horizontalArrangement = Arrangement.spacedBy(6.dp, Alignment.CenterHorizontally),
            verticalAlignment = Alignment.CenterVertically
        ) {
            if (glyph != null) {
                Icon(glyph, contentDescription = null, tint = colors.textSecondary, modifier = Modifier.size(14.dp))
            }
            if (label != null) {
                Text(
                    label,
                    style = Tracklet.type.caption,
                    color = if (chosen) colors.text else colors.textSecondary,
                    maxLines = 1
                )
            }
        }
    }
}

/** How wide a laptop reads a page: the column and its margins. */
val ReadingWidth = 720.dp

/** On a laptop, no wider than the reading column and in the middle; elsewhere as it was. */
@Composable
fun Modifier.readingColumn(): Modifier = if (LocalLook.current == Look.Desktop) {
    wrapContentWidth(Alignment.CenterHorizontally).widthIn(max = ReadingWidth).fillMaxWidth()
} else {
    this
}
