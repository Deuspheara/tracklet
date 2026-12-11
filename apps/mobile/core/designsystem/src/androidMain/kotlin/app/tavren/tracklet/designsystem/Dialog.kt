/**
 * What a wide window draws in the middle: a dialog over a scrim, as the web and the desktop do,
 * in place of the phone's sheet from the bottom. The phone keeps its sheets.
 */
package app.tavren.tracklet.designsystem

import androidx.compose.foundation.background
import androidx.compose.foundation.clickable
import androidx.compose.foundation.focusGroup
import androidx.compose.foundation.gestures.detectTapGestures
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.ColumnScope
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxHeight
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.safeDrawingPadding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.widthIn
import androidx.compose.foundation.lazy.LazyListScope
import androidx.compose.material3.ButtonDefaults
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Text
import androidx.compose.material3.TextButton
import androidx.compose.runtime.Composable
import androidx.compose.runtime.CompositionLocalProvider
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberUpdatedState
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.focus.FocusRequester
import androidx.compose.ui.focus.focusRequester
import androidx.compose.ui.input.key.Key
import androidx.compose.ui.input.key.KeyEventType
import androidx.compose.ui.input.key.key
import androidx.compose.ui.input.key.onPreviewKeyEvent
import androidx.compose.ui.input.key.type
import androidx.compose.ui.input.pointer.pointerInput
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.semantics.clearAndSetSemantics
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.heading
import androidx.compose.ui.semantics.isTraversalGroup
import androidx.compose.ui.semantics.paneTitle
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.unit.Dp
import androidx.compose.ui.unit.dp
import app.tavren.tracklet.designsystem.generated.TrackletIcons
import app.tavren.tracklet.presentation.SharedWords

/**
 * A card in the middle of the window over a scrim, `width` wide at most and `height` tall when it
 * is given one. Closed by Escape and by the back gesture, and by a press on the scrim unless
 * `scrimCloses` is false (for a form that holds what someone has typed). Choices opened from
 * inside it open where they were asked for in it.
 */
@Composable
fun ModalCard(
    title: String,
    onClose: () -> Unit,
    width: Dp,
    height: Dp? = null,
    scrimCloses: Boolean = true,
    content: @Composable ColumnScope.() -> Unit
) {
    val look = LocalLook.current
    // A laptop's dialog has Material's dialog corners, not a menu's.
    val style = popoverStyle(look).let { if (look == Look.Desktop) it.copy(radius = 28.dp) else it }
    val close by rememberUpdatedState(onClose)
    val back = backShrinks(onBack = onClose)
    val anchor = remember { MenuAnchor() }
    // What opens inside the card covers the card, not the screen behind it.
    val inside = remember { Covers() }
    val focus = remember { FocusRequester() }
    CoversScreen(modal = true)
    LaunchedEffect(Unit) { runCatching { focus.requestFocus() } }
    Box(
        Modifier
            .fillMaxSize()
            .background(MaterialTheme.colorScheme.scrim.copy(alpha = 0.4f))
            // Plain touch handling: a clickable here would read the whole card as one button.
            .pointerInput(scrimCloses) { detectTapGestures { if (scrimCloses) close() } }
            // A tall card stays clear of the status bar and of the keyboard.
            .safeDrawingPadding(),
        contentAlignment = Alignment.Center
    ) {
        CompositionLocalProvider(LocalMenuAnchor provides anchor, LocalCovers provides inside) {
            Column(
                back
                    .padding(Space.lg)
                    .widthIn(max = width)
                    .fillMaxWidth()
                    .then(if (height != null) Modifier.fillMaxHeight().heightIn(max = height) else Modifier)
                    .popoverSurface(style)
                    .menuAnchoring(anchor)
                    .pointerInput(Unit) { detectTapGestures {} }
                    .onPreviewKeyEvent {
                        val escape = it.key == Key.Escape && it.type == KeyEventType.KeyDown
                        if (escape) close()
                        escape
                    }
                    .semantics {
                        paneTitle = title
                        isTraversalGroup = true
                    }
                    .focusRequester(focus)
                    .focusGroup(),
                content = content
            )
        }
    }
}

/** A word that acts at the foot of a dialog; `danger` for one that cannot be taken back. */
@Composable
fun DialogButton(label: String, onClick: () -> Unit, danger: Boolean = false) {
    TextButton(
        onClick = onClick,
        modifier = Modifier.heightIn(min = Space.touch),
        colors = ButtonDefaults.textButtonColors(
            contentColor = if (danger) Tracklet.colors.danger else Tracklet.colors.text
        )
    ) {
        Text(label, style = Tracklet.type.bodyStrong)
    }
}

/**
 * A question with two answers. A phone's is a sheet of two rows; a wide window's is a small
 * dialog in the middle, with `keep` and `confirm` as words at its foot.
 */
@Composable
fun ConfirmCard(
    title: String,
    message: String?,
    confirm: String,
    onConfirm: () -> Unit,
    onClose: () -> Unit,
    keep: String = SharedWords.viewCancel,
    danger: Boolean = true
) {
    if (LocalLook.current == Look.Phone) {
        PickerCard(title, onClose) {
            item(key = "confirm") { PickerRow(confirm, false, onConfirm) }
            item(key = "keep") { PickerRow(keep, false, onClose) }
        }
        return
    }
    ModalCard(title, onClose, width = 400.dp) {
        Column(Modifier.padding(horizontal = Space.xl).padding(top = Space.xl)) {
            Text(
                title,
                style = Tracklet.type.bodyStrong,
                color = Tracklet.colors.text,
                modifier = Modifier.semantics {
                    heading()
                }
            )
            if (message != null) {
                Text(
                    message,
                    style = Tracklet.type.secondary,
                    color = Tracklet.colors.textSecondary,
                    modifier = Modifier.padding(top = Space.sm)
                )
            }
        }
        Row(
            Modifier.fillMaxWidth().padding(Space.md),
            horizontalArrangement = Arrangement.spacedBy(Space.sm, Alignment.End),
            verticalAlignment = Alignment.CenterVertically
        ) {
            DialogButton(keep, onClose)
            DialogButton(confirm, onConfirm, danger)
        }
    }
}

/**
 * Options that a phone lifts as a sheet and a wide window shows as a dialog of `width`, under its
 * own title: for what is too big or too rare for a popover, such as a reminder or a version.
 */
@Composable
fun ChoiceDialog(title: String, onClose: () -> Unit, width: Dp = 420.dp, options: LazyListScope.() -> Unit) {
    if (LocalLook.current == Look.Phone) {
        PickerCard(title, onClose, options = options)
        return
    }
    ModalCard(title, onClose, width) {
        Row(
            Modifier.fillMaxWidth().padding(start = Space.xl, end = Space.sm, top = Space.sm),
            horizontalArrangement = Arrangement.SpaceBetween,
            verticalAlignment = Alignment.CenterVertically
        ) {
            Text(
                title,
                style = Tracklet.type.bodyStrong,
                color = Tracklet.colors.text,
                modifier = Modifier.semantics {
                    heading()
                }
            )
            GlyphButton(TrackletIcons.Close, SharedWords.viewClose, onClose)
        }
        PopoverList(options = options)
    }
}

/**
 * A few emoji to choose from: a phone's are rows with their names; a wide window's a strip in a
 * popover where the person acted, as the desktop has it.
 */
@Composable
fun EmojiStrip(title: String, choices: List<Pair<String, String>>, onPick: (String) -> Unit, onClose: () -> Unit) {
    if (LocalLook.current == Look.Phone) {
        PickerCard(title, onClose) {
            items(choices.size, key = { choices[it].first }) { index ->
                val (emoji, name) = choices[index]
                PickerRow(name, false, { onPick(emoji) }, { Text(emoji, style = Tracklet.type.body) })
            }
        }
        return
    }
    PopoverFrame(title, onClose, width = (choices.size * Space.touch.value + 2 * Space.xs.value).dp) {
        Row(Modifier.padding(Space.xs)) {
            choices.forEach { (emoji, name) ->
                Box(
                    Modifier
                        .size(Space.touch)
                        .semantics { contentDescription = name }
                        .clickable(role = Role.Button) { onPick(emoji) },
                    contentAlignment = Alignment.Center
                ) {
                    Text(emoji, style = Tracklet.type.title, modifier = Modifier.clearAndSetSemantics {})
                }
            }
        }
    }
}
