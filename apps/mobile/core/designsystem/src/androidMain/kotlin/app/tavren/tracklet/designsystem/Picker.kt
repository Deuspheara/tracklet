/** A choice floating over the screen: a card of options, drawn solid. */
package app.tavren.tracklet.designsystem

import androidx.compose.animation.core.animateFloatAsState
import androidx.compose.foundation.background
import androidx.compose.foundation.gestures.detectTapGestures
import androidx.compose.foundation.hoverable
import androidx.compose.foundation.interaction.MutableInteractionSource
import androidx.compose.foundation.interaction.collectIsHoveredAsState
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.PaddingValues
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.WindowInsets
import androidx.compose.foundation.layout.WindowInsetsSides
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.only
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.safeDrawing
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.widthIn
import androidx.compose.foundation.layout.windowInsetsPadding
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.lazy.LazyListScope
import androidx.compose.foundation.selection.selectable
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.foundation.text.KeyboardOptions
import androidx.compose.material3.DropdownMenuItem
import androidx.compose.material3.ExperimentalMaterial3ExpressiveApi
import androidx.compose.material3.Icon
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberUpdatedState
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.input.pointer.PointerIcon
import androidx.compose.ui.input.pointer.pointerHoverIcon
import androidx.compose.ui.input.pointer.pointerInput
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.semantics.clearAndSetSemantics
import androidx.compose.ui.semantics.heading
import androidx.compose.ui.semantics.isTraversalGroup
import androidx.compose.ui.semantics.paneTitle
import androidx.compose.ui.semantics.selected
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.dp
import app.tavren.tracklet.designsystem.generated.TrackletIcons
import app.tavren.tracklet.presentation.SharedWords

private val SheetShape = RoundedCornerShape(topStart = 28.dp, topEnd = 28.dp)

/** Words typed to narrow the options. */
data class PickerSearch(val words: String, val onChange: (String) -> Unit, val hint: String)

/**
 * A card of options over everything, closed by its button, by the ground around it and by the
 * system's back gesture. Put it last in the screen, so that it covers the rest.
 */
@Composable
fun PickerCard(title: String, onClose: () -> Unit, search: PickerSearch? = null, options: LazyListScope.() -> Unit) {
    // A phone's choice rises from the bottom; a wide window's opens where the person acted.
    if (LocalLook.current == Look.Phone) {
        SheetCard(title, onClose, search, options)
    } else {
        PopoverCard(title, onClose, search, options)
    }
}

@Composable
private fun SheetCard(title: String, onClose: () -> Unit, search: PickerSearch?, options: LazyListScope.() -> Unit) {
    val back = backShrinks(onBack = onClose)
    CoversScreen(modal = true)
    val close by rememberUpdatedState(onClose)
    var shown by remember { mutableStateOf(false) }
    val shade by animateFloatAsState(if (shown) 0.4f else 0f, label = "picker shade")
    LaunchedEffect(Unit) { shown = true }
    Box(
        Modifier
            .fillMaxSize()
            .background(MaterialTheme.colorScheme.scrim.copy(alpha = shade))
            // Plain touch handling: a clickable here would read the whole card as one button.
            .pointerInput(Unit) { detectTapGestures { close() } },
        contentAlignment = Alignment.BottomCenter
    ) {
        Rising {
            Column(
                back
                    .windowInsetsPadding(WindowInsets.safeDrawing.only(WindowInsetsSides.Top))
                    .padding(top = Space.sm)
                    .widthIn(max = 640.dp)
                    .fillMaxWidth()
                    .background(Tracklet.colors.popover, SheetShape)
                    .clip(SheetShape)
                    // A touch on the card is not a touch on the ground behind it.
                    .pointerInput(Unit) { detectTapGestures {} }
                    .semantics {
                        paneTitle = title
                        isTraversalGroup = true
                    }
                    .windowInsetsPadding(
                        WindowInsets.safeDrawing.only(WindowInsetsSides.Horizontal + WindowInsetsSides.Bottom)
                    )
                    .padding(horizontal = Space.md)
                    .padding(bottom = Space.sm)
            ) {
                // The handle of a sheet.
                Box(
                    Modifier
                        .align(Alignment.CenterHorizontally)
                        .padding(vertical = Space.md)
                        .size(width = 32.dp, height = 4.dp)
                        .background(Tracklet.colors.borderStrong, CircleShape)
                )
                Row(
                    Modifier.fillMaxWidth().padding(start = Space.md),
                    horizontalArrangement = Arrangement.SpaceBetween,
                    verticalAlignment = Alignment.CenterVertically
                ) {
                    Text(
                        title,
                        style = Tracklet.type.bodyStrong,
                        color = Tracklet.colors.text,
                        modifier = Modifier.semantics { heading() }
                    )
                    GlyphButton(TrackletIcons.Close, SharedWords.viewClose, onClose)
                }
                if (search != null) {
                    Row(
                        Modifier
                            .fillMaxWidth()
                            .padding(horizontal = Space.xs, vertical = Space.xs)
                            .background(Tracklet.colors.controlActive, RoundedCornerShape(24.dp))
                            .heightIn(min = Space.touch)
                            .padding(horizontal = Space.lg),
                        horizontalArrangement = Arrangement.spacedBy(Space.sm),
                        verticalAlignment = Alignment.CenterVertically
                    ) {
                        Icon(
                            TrackletIcons.Search,
                            contentDescription = null,
                            tint = Tracklet.colors.textTertiary,
                            modifier = Modifier.size(20.dp)
                        )
                        PlainField(
                            search.words,
                            search.onChange,
                            search.hint,
                            style = Tracklet.type.body,
                            keyboard = KeyboardOptions(autoCorrectEnabled = false),
                            singleLine = true,
                            modifier = Modifier.weight(1f)
                        )
                    }
                }
                LazyColumn(Modifier.heightIn(max = 420.dp), content = options)
            }
        }
    }
}

/** The picture before a row that stands for an action. */
@Composable
internal fun RowGlyph(image: androidx.compose.ui.graphics.vector.ImageVector) {
    Icon(image, contentDescription = null, tint = Tracklet.colors.textTertiary, modifier = Modifier.size(20.dp))
}

/** One option: what stands for it, its name, and a check when it is the chosen one. */
@OptIn(ExperimentalMaterial3ExpressiveApi::class)
@Composable
fun PickerRow(
    label: String,
    selected: Boolean,
    onClick: () -> Unit,
    leading: @Composable () -> Unit = {},
    detail: String? = null,
    /** On a wide window the choice is a box before the line, ticked or not, for several at once. */
    checkbox: Boolean = false
) {
    val look = LocalLook.current
    val wide = look != Look.Phone
    val style = popoverStyle(look)
    val interactions = remember { MutableInteractionSource() }
    val hovered by interactions.collectIsHoveredAsState()
    val fill = when {
        // The chosen one stands out on a fill of the accent (a wide window's: its look's own).
        selected && !(wide && checkbox) -> if (wide) style.selected else MaterialTheme.colorScheme.tertiaryContainer

        hovered && wide -> style.hover

        else -> Color.Transparent
    }
    if (look == Look.Desktop) {
        // Material's menu item, which draws its own hover and focus.
        val on = selected
        DropdownMenuItem(
            onClick = onClick,
            text = { Text(label, style = Tracklet.type.body, maxLines = 1, overflow = TextOverflow.Ellipsis) },
            shape = RoundedCornerShape(style.rowRadius),
            contentPadding = PaddingValues(horizontal = 12.dp),
            modifier = Modifier
                .fillMaxWidth()
                .height(style.rowHeight)
                .pointerHoverIcon(PointerIcon.Hand)
                .background(if (on && !checkbox) style.selected else Color.Transparent, RoundedCornerShape(12.dp))
                .semantics { this.selected = on },
            leadingIcon = {
                Row(horizontalArrangement = Arrangement.spacedBy(Space.sm)) {
                    if (checkbox) CheckBox(on)
                    Box(Modifier.size(18.dp).clearAndSetSemantics {}, Alignment.Center) { leading() }
                }
            },
            trailingContent = {
                Row(horizontalArrangement = Arrangement.spacedBy(Space.sm)) {
                    if (detail != null) {
                        Text(detail, style = Tracklet.type.caption, color = Tracklet.colors.textTertiary)
                    }
                    if (on && !checkbox) {
                        Icon(TrackletIcons.Check, null, Modifier.size(18.dp), tint = style.check)
                    }
                }
            },
            interactionSource = interactions
        )
        return
    }
    Row(
        Modifier
            .fillMaxWidth()
            .padding(vertical = 1.dp)
            .clip(RoundedCornerShape(if (wide) style.rowRadius else 16.dp))
            .background(fill)
            .hoverable(interactions)
            .selectable(
                selected = selected,
                interactionSource = interactions,
                indication = null,
                role = Role.Button,
                onClick = onClick
            )
            .heightIn(min = if (wide) style.rowHeight else 52.dp)
            .padding(horizontal = if (wide) Space.md else Space.md),
        horizontalArrangement = Arrangement.spacedBy(if (wide) Space.md else Space.md),
        verticalAlignment = Alignment.CenterVertically
    ) {
        // The label says what the mark beside it shows.
        if (wide && checkbox) CheckBox(selected)
        Box(Modifier.size(22.dp).clearAndSetSemantics {}, contentAlignment = Alignment.Center) { leading() }
        Text(
            label,
            style = Tracklet.type.body,
            color = Tracklet.colors.text,
            maxLines = 1,
            overflow = TextOverflow.Ellipsis,
            modifier = Modifier.weight(1f)
        )
        if (detail != null) Text(detail, style = Tracklet.type.caption, color = Tracklet.colors.textTertiary)
        if (selected && !(wide && checkbox)) {
            Icon(
                TrackletIcons.Check,
                contentDescription = null,
                tint = if (wide) style.check else Tracklet.colors.text,
                modifier = Modifier.size(20.dp)
            )
        }
    }
}
