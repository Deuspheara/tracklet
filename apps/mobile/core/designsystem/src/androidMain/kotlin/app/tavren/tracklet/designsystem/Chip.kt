package app.tavren.tracklet.designsystem

import androidx.compose.foundation.background
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.PaddingValues
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.material3.Button
import androidx.compose.material3.ButtonDefaults
import androidx.compose.material3.ExperimentalMaterial3ExpressiveApi
import androidx.compose.material3.LocalMinimumInteractiveComponentSize
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.CompositionLocalProvider
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.semantics.clearAndSetSemantics
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.Dp
import androidx.compose.ui.unit.dp

/**
 * A property of an issue: what stands for it, and its value as words. `quiet` for one that is not
 * set. `name` is read aloud in place of the words, to say which property this is. With a null
 * `onClick` it only says how things stand.
 */
@OptIn(ExperimentalMaterial3ExpressiveApi::class)
@Composable
fun Chip(
    name: String,
    onClick: (() -> Unit)?,
    label: String? = null,
    quiet: Boolean = false,
    leading: (@Composable () -> Unit)? = null
) {
    val words: @Composable () -> Unit = {
        // `name` already says what is shown here.
        Row(
            Modifier.clearAndSetSemantics {},
            horizontalArrangement = Arrangement.spacedBy(Space.sm),
            verticalAlignment = Alignment.CenterVertically
        ) {
            leading?.invoke()
            if (label != null) {
                Text(
                    label,
                    style = Tracklet.type.secondary,
                    color = if (quiet) Tracklet.colors.textTertiary else Tracklet.colors.text,
                    maxLines = 1,
                    overflow = TextOverflow.Ellipsis
                )
            }
        }
    }
    if (onClick == null) {
        Box(
            Modifier
                .background(Tracklet.colors.controlActive, CircleShape)
                .semantics { contentDescription = name }
                .heightIn(min = ChipHeight)
                .padding(horizontal = Space.md),
            contentAlignment = Alignment.Center
        ) { words() }
    } else {
        // The rows of chips stay close; the finger is still given its room around each.
        CompositionLocalProvider(LocalMinimumInteractiveComponentSize provides Dp.Unspecified) {
            Button(
                onClick = onClick,
                // Round at rest, squarer under the finger.
                shapes = ButtonDefaults.shapes(shape = CircleShape, pressedShape = RoundedCornerShape(Space.sm)),
                modifier = Modifier.heightIn(min = ChipHeight).semantics { contentDescription = name },
                colors = ButtonDefaults.filledTonalButtonColors(containerColor = Tracklet.colors.controlActive),
                contentPadding = PaddingValues(horizontal = Space.md)
            ) { words() }
        }
    }
}

/** Smaller than a finger's target to look at; the room around it makes up for it. */
private val ChipHeight = 38.dp
