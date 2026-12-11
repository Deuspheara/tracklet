package app.tavren.tracklet.designsystem

import androidx.compose.animation.core.animateFloatAsState
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.width
import androidx.compose.material3.ButtonDefaults
import androidx.compose.material3.CheckableDropdownMenuItem
import androidx.compose.material3.DropdownMenuGroup
import androidx.compose.material3.DropdownMenuItem
import androidx.compose.material3.DropdownMenuPopup
import androidx.compose.material3.ExperimentalMaterial3ExpressiveApi
import androidx.compose.material3.FilledTonalIconButton
import androidx.compose.material3.Icon
import androidx.compose.material3.IconButton
import androidx.compose.material3.IconButtonDefaults
import androidx.compose.material3.LocalMinimumInteractiveComponentSize
import androidx.compose.material3.MenuDefaults
import androidx.compose.material3.MenuItemShapes
import androidx.compose.material3.SplitButtonDefaults
import androidx.compose.material3.SplitButtonLayout
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.CompositionLocalProvider
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.rotate
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.vector.ImageVector
import androidx.compose.ui.input.pointer.PointerIcon
import androidx.compose.ui.input.pointer.pointerHoverIcon
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.semantics.stateDescription
import androidx.compose.ui.semantics.toggleableState
import androidx.compose.ui.state.ToggleableState
import androidx.compose.ui.unit.dp
import app.tavren.tracklet.designsystem.generated.TrackletIcons
import app.tavren.tracklet.presentation.SharedWords

/** Something a screen can do from its top right corner. The main one has a glyph. */
class ScreenAction(
    val label: String,
    val run: () -> Unit,
    val glyph: ImageVector? = null,
    /** For a menu entry that is on or off: whether it is on. */
    val checked: Boolean? = null,
    /** It begins a group of its own in the menu. */
    val startsGroup: Boolean = false,
    /** It removes something, and says so in red. */
    val destructive: Boolean = false,
    /** The word on a laptop's button, where the bar says enough for a shorter one. */
    val short: String? = null
)

/**
 * A menu in Material's expressive form: each group on a rounded surface of its own, an entry that
 * is on filled and checked. Each entry closes the menu as it is chosen.
 */
@OptIn(ExperimentalMaterial3ExpressiveApi::class)
@Composable
fun ActionMenu(menu: List<ScreenAction>, open: Boolean, onClose: () -> Unit) {
    DropdownMenuPopup(expanded = open, onDismissRequest = onClose) {
        val groups = grouped(menu)
        groups.forEachIndexed { index, group ->
            if (index > 0) Spacer(Modifier.height(MenuDefaults.GroupSpacing))
            DropdownMenuGroup(
                shapes = MenuDefaults.groupShape(index, groups.size),
                containerColor = Tracklet.colors.menu
            ) {
                group.forEachIndexed { place, action ->
                    Entry(action, MenuDefaults.itemShape(place, group.size), onClose)
                }
            }
        }
    }
}

/** The entries, cut where one begins a group. */
private fun grouped(menu: List<ScreenAction>): List<List<ScreenAction>> = menu.fold(emptyList()) { groups, action ->
    if (groups.isEmpty() || action.startsGroup) {
        groups + listOf(listOf(action))
    } else {
        groups.dropLast(1) + listOf(groups.last() + action)
    }
}

@OptIn(ExperimentalMaterial3ExpressiveApi::class)
@Composable
private fun Entry(action: ScreenAction, shapes: MenuItemShapes, onClose: () -> Unit) {
    val choose = {
        onClose()
        action.run()
    }
    val label: @Composable () -> Unit = { Text(action.label, style = Tracklet.type.body) }
    val glyph: (@Composable () -> Unit)? = action.glyph?.let { image ->
        { Icon(image, contentDescription = null, modifier = Modifier.size(20.dp)) }
    }
    val on = action.checked
    if (on == null) {
        val tint = if (action.destructive) Tracklet.colors.danger else Color.Unspecified
        DropdownMenuItem(
            onClick = choose,
            text = label,
            shape = shapes.shape,
            leadingIcon = glyph,
            colors = if (action.destructive) {
                MenuDefaults.itemColors().copy(textColor = tint, leadingIconColor = tint)
            } else {
                MenuDefaults.itemColors()
            }
        )
    } else {
        CheckableDropdownMenuItem(
            checked = on,
            onCheckedChange = { choose() },
            text = label,
            shapes = shapes,
            modifier = Modifier.semantics { toggleableState = ToggleableState(on) },
            // Room for the mark, so that the names line up whether an entry is on or not.
            leadingIcon = glyph ?: { Box(Modifier.size(20.dp)) },
            checkedLeadingIcon = {
                Icon(TrackletIcons.Check, contentDescription = null, modifier = Modifier.size(20.dp))
            }
        )
    }
}

/**
 * A screen's actions at its top right: a Material split button whose second half opens `menu`.
 * `primary` must have a glyph.
 */
@OptIn(ExperimentalMaterial3ExpressiveApi::class)
@Composable
fun ScreenActions(primary: ScreenAction, menu: List<ScreenAction> = emptyList()) {
    val glyph = requireNotNull(primary.glyph)
    if (LocalLook.current == Look.Material) return PlainActions(primary, glyph, menu)
    if (LocalLook.current == Look.Desktop) return SmallActions(primary, glyph, menu)
    // Material's shapes and behaviour in our solid colours.
    val container = Tracklet.colors.controlActive
    val content = Tracklet.colors.text
    if (menu.isEmpty()) {
        FilledTonalIconButton(
            onClick = primary.run,
            modifier = Modifier.size(Space.touch),
            colors = IconButtonDefaults.filledTonalIconButtonColors(containerColor = container, contentColor = content)
        ) {
            Icon(glyph, contentDescription = primary.label, modifier = Modifier.size(22.dp))
        }
        return
    }
    var open by remember { mutableStateOf(false) }
    val turn by animateFloatAsState(if (open) 180f else 0f, label = "menu arrow")
    val colors = ButtonDefaults.filledTonalButtonColors(containerColor = container, contentColor = content)
    Box {
        SplitButtonLayout(
            leadingButton = {
                SplitButtonDefaults.TonalLeadingButton(
                    onClick = primary.run,
                    modifier = Modifier.semantics { contentDescription = primary.label },
                    colors = colors
                ) {
                    Icon(glyph, contentDescription = null, modifier = Modifier.size(22.dp))
                }
            },
            trailingButton = {
                SplitButtonDefaults.TonalTrailingButton(
                    checked = open,
                    onCheckedChange = { open = it },
                    modifier = Modifier.semantics {
                        contentDescription = SharedWords.pageMoreOptions
                        stateDescription = if (open) SharedWords.controlOpened else SharedWords.controlClosed
                    },
                    colors = colors
                ) {
                    Icon(
                        TrackletIcons.ChevronDown,
                        contentDescription = null,
                        modifier = Modifier.size(22.dp).rotate(turn)
                    )
                }
            }
        )
        ActionMenu(menu, open) { open = false }
    }
}

/**
 * A laptop's: the main action as a word on a small chip. With a menu, Material's split button at
 * its extra small size, so that it fits the page's bar.
 */
@OptIn(ExperimentalMaterial3ExpressiveApi::class)
@Composable
private fun SmallActions(primary: ScreenAction, glyph: ImageVector, menu: List<ScreenAction>) {
    val word = primary.short ?: primary.label
    val image = if (primary.short == null) glyph else TrackletIcons.Plus
    if (menu.isEmpty()) {
        DesktopButton(primary.run, label = word, glyph = image, name = primary.label.takeIf { primary.short != null })
        return
    }
    var open by remember { mutableStateOf(false) }
    val turn by animateFloatAsState(if (open) 180f else 0f, label = "menu arrow")
    val height = SplitButtonDefaults.ExtraSmallContainerHeight
    val colors = ButtonDefaults.filledTonalButtonColors(
        containerColor = Tracklet.colors.controlActive,
        contentColor = Tracklet.colors.text
    )
    // The bar is 44 high: Material's own 48 point target would stretch it.
    CompositionLocalProvider(LocalMinimumInteractiveComponentSize provides 44.dp) {
        Box {
            SplitButtonLayout(
                leadingButton = {
                    SplitButtonDefaults.TonalLeadingButton(
                        onClick = primary.run,
                        modifier = Modifier
                            .height(height)
                            .pointerHoverIcon(PointerIcon.Hand)
                            .semantics { contentDescription = primary.label },
                        shapes = SplitButtonDefaults.leadingButtonShapesFor(height),
                        contentPadding = SplitButtonDefaults.leadingButtonContentPaddingFor(height),
                        colors = colors
                    ) {
                        Icon(image, contentDescription = null, modifier = Modifier.size(14.dp))
                        Spacer(Modifier.width(6.dp))
                        Text(word, style = Tracklet.type.caption, maxLines = 1)
                    }
                },
                trailingButton = {
                    SplitButtonDefaults.TonalTrailingButton(
                        checked = open,
                        onCheckedChange = { open = it },
                        modifier = Modifier
                            .height(height)
                            .pointerHoverIcon(PointerIcon.Hand)
                            .semantics {
                                contentDescription = SharedWords.pageMoreOptions
                                stateDescription = if (open) SharedWords.controlOpened else SharedWords.controlClosed
                            },
                        shapes = SplitButtonDefaults.trailingButtonShapesFor(height),
                        contentPadding = SplitButtonDefaults.trailingButtonContentPaddingFor(height),
                        colors = colors
                    ) {
                        Icon(
                            TrackletIcons.ChevronDown,
                            contentDescription = null,
                            modifier = Modifier.size(16.dp).rotate(turn)
                        )
                    }
                }
            )
            ActionMenu(menu, open) { open = false }
        }
    }
}

/** A tablet's actions: Material 3's 40 point standard icon buttons, the menu behind the second. */
@Composable
private fun PlainActions(primary: ScreenAction, glyph: ImageVector, menu: List<ScreenAction>) {
    val ink = Tracklet.colors.textSecondary
    Row {
        IconButton(onClick = primary.run, modifier = Modifier.size(MaterialIconButton)) {
            Icon(glyph, contentDescription = primary.label, tint = ink, modifier = Modifier.size(20.dp))
        }
        if (menu.isNotEmpty()) {
            var open by remember { mutableStateOf(false) }
            Box {
                IconButton(
                    onClick = { open = true },
                    modifier = Modifier.size(MaterialIconButton).semantics {
                        stateDescription = if (open) SharedWords.controlOpened else SharedWords.controlClosed
                    }
                ) {
                    Icon(
                        TrackletIcons.More,
                        contentDescription = SharedWords.pageMoreOptions,
                        tint = ink,
                        modifier = Modifier.size(20.dp)
                    )
                }
                ActionMenu(menu, open) { open = false }
            }
        }
    }
}

private val MaterialIconButton = 40.dp
