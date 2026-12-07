/**
 * The controls of a laptop's pages ([Look.Desktop]), in the measures of the large-screen design
 * (`prototypes/large-screens/index.html`): a 44 bar over each page, 28 high chips and tabs, and
 * a fill under the pointer on whatever can be pressed.
 */
package app.tavren.tracklet.designsystem

import androidx.compose.foundation.BorderStroke
import androidx.compose.foundation.background
import androidx.compose.foundation.clickable
import androidx.compose.foundation.interaction.MutableInteractionSource
import androidx.compose.foundation.interaction.collectIsHoveredAsState
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.PaddingValues
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.RowScope
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.layout.widthIn
import androidx.compose.foundation.layout.wrapContentWidth
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.material3.ButtonDefaults
import androidx.compose.material3.ExperimentalMaterial3Api
import androidx.compose.material3.ExperimentalMaterial3ExpressiveApi
import androidx.compose.material3.FilledTonalButton
import androidx.compose.material3.Icon
import androidx.compose.material3.IconButton
import androidx.compose.material3.IconButtonDefaults
import androidx.compose.material3.LocalMinimumInteractiveComponentSize
import androidx.compose.material3.OutlinedButton
import androidx.compose.material3.PlainTooltip
import androidx.compose.material3.Text
import androidx.compose.material3.TextButton
import androidx.compose.material3.TooltipAnchorPosition
import androidx.compose.material3.TooltipBox
import androidx.compose.material3.TooltipDefaults
import androidx.compose.material3.rememberTooltipState
import androidx.compose.runtime.Composable
import androidx.compose.runtime.CompositionLocalProvider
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
import androidx.compose.ui.unit.Dp
import androidx.compose.ui.unit.dp

/** The corners of a laptop's controls. */
val DesktopShape = RoundedCornerShape(8.dp)

private val BarHeight = 44.dp
private val ChipHeight = 32.dp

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
 * A small button: a glyph, a word or both, as Material's extra small buttons, which change shape
 * while pressed. A chosen one is tonal, an `outlined` one has its border, the rest are bare. One
 * with only a glyph says its `name` in a tooltip.
 */
@OptIn(ExperimentalMaterial3ExpressiveApi::class)
@Composable
fun DesktopButton(
    onClick: () -> Unit,
    label: String? = null,
    glyph: ImageVector? = null,
    name: String? = null,
    chosen: Boolean = false,
    modifier: Modifier = Modifier,
    /** No taller than it is drawn: inside a card, where the bar's target would pad it. */
    compact: Boolean = false,
    outlined: Boolean = false
) {
    val colors = Tracklet.colors
    val ink = if (chosen) colors.text else colors.textSecondary
    val named = modifier
        .pointerHoverIcon(PointerIcon.Hand)
        .semantics { if (name != null) contentDescription = name }
    val icon: @Composable () -> Unit = {
        if (glyph != null) Icon(glyph, contentDescription = null, modifier = Modifier.size(16.dp))
    }
    val words: @Composable RowScope.() -> Unit = {
        icon()
        if (glyph != null && label != null) Spacer(Modifier.width(6.dp))
        if (label != null) Text(label, style = Tracklet.type.caption, maxLines = 1)
    }
    val padding = PaddingValues(horizontal = 12.dp)
    val sized = named.height(ChipHeight)
    CompositionLocalProvider(
        LocalMinimumInteractiveComponentSize provides if (compact) Dp.Unspecified else BarHeight
    ) {
        when {
            label == null -> Hinted(name) {
                IconButton(
                    onClick = onClick,
                    shapes = IconButtonDefaults.shapes(),
                    modifier = named.size(ChipHeight),
                    colors = IconButtonDefaults.iconButtonColors(contentColor = ink),
                    content = icon
                )
            }

            chosen -> FilledTonalButton(
                onClick = onClick,
                shapes = ButtonDefaults.shapes(),
                modifier = sized,
                colors = ButtonDefaults.filledTonalButtonColors(
                    containerColor = colors.controlActive,
                    contentColor = ink
                ),
                contentPadding = padding,
                content = words
            )

            outlined -> OutlinedButton(
                onClick = onClick,
                shapes = ButtonDefaults.shapes(),
                modifier = sized,
                colors = ButtonDefaults.outlinedButtonColors(contentColor = ink),
                border = BorderStroke(1.dp, colors.borderStrong),
                contentPadding = padding,
                content = words
            )

            else -> TextButton(
                onClick = onClick,
                shapes = ButtonDefaults.shapes(),
                modifier = sized,
                colors = ButtonDefaults.textButtonColors(contentColor = ink),
                contentPadding = padding,
                content = words
            )
        }
    }
}

/** Material's plain tooltip over what the pointer rests on. */
@OptIn(ExperimentalMaterial3Api::class)
@Composable
private fun Hinted(words: String?, content: @Composable () -> Unit) {
    if (words == null) {
        content()
        return
    }
    TooltipBox(
        positionProvider = TooltipDefaults.rememberTooltipPositionProvider(TooltipAnchorPosition.Above),
        tooltip = { PlainTooltip { Text(words, style = Tracklet.type.caption) } },
        state = rememberTooltipState(),
        content = content
    )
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
