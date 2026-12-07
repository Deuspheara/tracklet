/**
 * The buttons screens share, in Material's expressive shapes, and the look of the one piece that
 * floats: the bar at the foot of the app.
 */
package app.tavren.tracklet.designsystem

import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.horizontalScroll
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.PaddingValues
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.selection.selectableGroup
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.material3.ButtonGroupDefaults
import androidx.compose.material3.ExperimentalMaterial3ExpressiveApi
import androidx.compose.material3.FilledTonalIconButton
import androidx.compose.material3.Icon
import androidx.compose.material3.IconButton
import androidx.compose.material3.IconButtonDefaults
import androidx.compose.material3.LocalMinimumInteractiveComponentSize
import androidx.compose.material3.SegmentedButton
import androidx.compose.material3.SegmentedButtonDefaults
import androidx.compose.material3.SingleChoiceSegmentedButtonRow
import androidx.compose.material3.Text
import androidx.compose.material3.ToggleButton
import androidx.compose.material3.ToggleButtonDefaults
import androidx.compose.runtime.Composable
import androidx.compose.runtime.CompositionLocalProvider
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.draw.shadow
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.Shape
import androidx.compose.ui.graphics.vector.ImageVector
import androidx.compose.ui.input.pointer.PointerIcon
import androidx.compose.ui.input.pointer.pointerHoverIcon
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.role
import androidx.compose.ui.semantics.selected
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.unit.dp

private val RaisedShadow = Color(0x33000000)

/** The look of a piece that floats over the screen. */
@Composable
fun Modifier.floating(shape: Shape = CircleShape): Modifier = this
    .shadow(8.dp, shape, ambientColor = RaisedShadow, spotColor = RaisedShadow)
    .background(Tracklet.colors.popover, shape)
    .border(0.5.dp, Tracklet.colors.borderSubtle, shape)
    .clip(shape)

/** A glyph that can be pressed, without a surface of its own. `name` is what is read aloud. */
@OptIn(ExperimentalMaterial3ExpressiveApi::class)
@Composable
fun GlyphButton(
    image: ImageVector,
    name: String,
    onClick: () -> Unit,
    enabled: Boolean = true,
    tint: Color = Tracklet.colors.text
) {
    IconButton(
        onClick = onClick,
        shapes = IconButtonDefaults.shapes(),
        modifier = Modifier.size(Space.touch).semantics { contentDescription = name },
        enabled = enabled,
        colors = IconButtonDefaults.iconButtonColors(
            contentColor = tint,
            disabledContentColor = Tracklet.colors.textQuaternary
        )
    ) {
        Icon(image, contentDescription = null, modifier = Modifier.size(22.dp))
    }
}

/** A round button on a tonal fill: back, close, filter. Pressing it squares its corners. */
@OptIn(ExperimentalMaterial3ExpressiveApi::class)
@Composable
fun CircleButton(image: ImageVector, name: String, onClick: () -> Unit, enabled: Boolean = true) {
    FilledTonalIconButton(
        onClick = onClick,
        shapes = IconButtonDefaults.shapes(),
        modifier = Modifier.size(Space.touch).semantics { contentDescription = name },
        enabled = enabled,
        colors = IconButtonDefaults.filledTonalIconButtonColors(
            containerColor = Tracklet.colors.controlActive,
            contentColor = Tracklet.colors.text,
            disabledContainerColor = Tracklet.colors.controlActive,
            disabledContentColor = Tracklet.colors.textQuaternary
        )
    ) {
        Icon(image, contentDescription = null, modifier = Modifier.size(22.dp))
    }
}

/** One of a few lists of a screen, chosen in a group of connected buttons under its title. */
@OptIn(ExperimentalMaterial3ExpressiveApi::class)
@Composable
fun <T> CapsuleChoice(options: List<Pair<T, String>>, selected: T, onSelect: (T) -> Unit) {
    if (LocalLook.current == Look.Material) return SegmentedChoice(options, selected, onSelect)
    if (LocalLook.current == Look.Desktop) return DesktopTabs(options, selected, onSelect)
    // With large text the buttons no longer fit side by side: the row scrolls.
    Row(
        Modifier
            .horizontalScroll(rememberScrollState())
            .padding(horizontal = Space.lg, vertical = Space.xs)
            .selectableGroup(),
        horizontalArrangement = Arrangement.spacedBy(ButtonGroupDefaults.ConnectedSpaceBetween)
    ) {
        options.forEachIndexed { index, (value, label) ->
            val chosen = value == selected
            ToggleButton(
                checked = chosen,
                // Choosing the chosen one again keeps it.
                onCheckedChange = { onSelect(value) },
                modifier = Modifier.semantics {
                    role = Role.Tab
                    this.selected = chosen
                },
                shapes = when (index) {
                    0 -> ButtonGroupDefaults.connectedLeadingButtonShapes()
                    options.lastIndex -> ButtonGroupDefaults.connectedTrailingButtonShapes()
                    else -> ButtonGroupDefaults.connectedMiddleButtonShapes()
                },
                colors = ToggleButtonDefaults.colors(
                    containerColor = Tracklet.colors.controlActive,
                    contentColor = Tracklet.colors.textSecondary,
                    checkedContainerColor = Tracklet.colors.accent,
                    checkedContentColor = Tracklet.colors.accentFg
                )
            ) {
                Text(label, style = Tracklet.type.secondary, maxLines = 1)
            }
        }
    }
}

/** A tablet's choice: Material 3's outlined segmented button, the chosen one ticked. */
@Composable
private fun <T> SegmentedChoice(options: List<Pair<T, String>>, selected: T, onSelect: (T) -> Unit) {
    val tones = materialTones()
    SingleChoiceSegmentedButtonRow(
        Modifier.horizontalScroll(rememberScrollState()).padding(horizontal = Space.lg, vertical = Space.xs)
    ) {
        options.forEachIndexed { index, (value, label) ->
            val chosen = value == selected
            SegmentedButton(
                selected = chosen,
                onClick = { onSelect(value) },
                shape = SegmentedButtonDefaults.itemShape(index, options.size),
                modifier = Modifier.semantics {
                    role = Role.Tab
                    this.selected = chosen
                },
                colors = SegmentedButtonDefaults.colors(
                    activeContainerColor = tones.secondary,
                    activeContentColor = tones.onSecondary,
                    activeBorderColor = tones.outline,
                    inactiveContainerColor = Color.Transparent,
                    inactiveContentColor = Tracklet.colors.textSecondary,
                    inactiveBorderColor = tones.outline
                )
            ) {
                Text(label, style = Tracklet.type.caption.copy(fontWeight = FontWeight.Medium), maxLines = 1)
            }
        }
    }
}

/** A laptop's: Material's connected button group at its extra small height. */
@OptIn(ExperimentalMaterial3ExpressiveApi::class)
@Composable
private fun <T> DesktopTabs(options: List<Pair<T, String>>, selected: T, onSelect: (T) -> Unit) {
    CompositionLocalProvider(LocalMinimumInteractiveComponentSize provides 44.dp) {
        Row(
            Modifier.horizontalScroll(rememberScrollState()).selectableGroup(),
            horizontalArrangement = Arrangement.spacedBy(ButtonGroupDefaults.ConnectedSpaceBetween)
        ) {
            options.forEachIndexed { index, (value, label) ->
                val chosen = value == selected
                ToggleButton(
                    checked = chosen,
                    onCheckedChange = { onSelect(value) },
                    modifier = Modifier
                        .height(32.dp)
                        .pointerHoverIcon(PointerIcon.Hand)
                        .semantics {
                            role = Role.Tab
                            this.selected = chosen
                        },
                    shapes = when (index) {
                        0 -> ButtonGroupDefaults.connectedLeadingButtonShapes()
                        options.lastIndex -> ButtonGroupDefaults.connectedTrailingButtonShapes()
                        else -> ButtonGroupDefaults.connectedMiddleButtonShapes()
                    },
                    colors = ToggleButtonDefaults.colors(
                        containerColor = Tracklet.colors.controlActive,
                        contentColor = Tracklet.colors.textSecondary,
                        checkedContainerColor = Tracklet.colors.accent,
                        checkedContentColor = Tracklet.colors.accentFg
                    ),
                    contentPadding = PaddingValues(horizontal = 12.dp)
                ) {
                    Text(label, style = Tracklet.type.caption, maxLines = 1)
                }
            }
        }
    }
}
