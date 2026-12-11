package app.tavren.tracklet.designsystem

import androidx.compose.foundation.background
import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.widthIn
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.material3.Icon
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.dp
import app.tavren.tracklet.designsystem.generated.TrackletIcons
import app.tavren.tracklet.presentation.SharedWords

/** One filter in force: what it is of, what it is set to, and how to take it off. */
class Narrowing(val field: String, val values: String, val remove: () -> Unit)

/**
 * The filters in force as chips under a header, as the desktop shows them: each says what it is
 * set to, opens the filter menu when pressed, and has a cross that takes it off. The word at the
 * end clears them all.
 */
@Composable
fun NarrowingBar(chips: List<Narrowing>, onOpen: () -> Unit, onClear: () -> Unit) {
    if (chips.isEmpty()) return
    Row(
        Modifier.fillMaxWidth().padding(horizontal = Space.md),
        horizontalArrangement = Arrangement.spacedBy(Space.sm),
        verticalAlignment = Alignment.CenterVertically
    ) {
        chips.forEach { NarrowingChip(it, onOpen) }
        WordButton(SharedWords.listClear, onClear, quiet = true)
    }
}

@Composable
private fun NarrowingChip(chip: Narrowing, onOpen: () -> Unit) {
    val colors = Tracklet.colors
    val shape = RoundedCornerShape(22.dp)
    Row(
        Modifier.widthIn(max = 320.dp).background(colors.controlActive, shape),
        verticalAlignment = Alignment.CenterVertically
    ) {
        Box(
            Modifier
                .weight(1f, fill = false)
                .heightIn(min = 44.dp)
                .clickable(role = Role.Button, onClick = onOpen)
                .padding(start = Space.md, end = Space.xs),
            contentAlignment = Alignment.CenterStart
        ) {
            Text(
                SharedWords.controlFilterIs(chip.field, chip.values),
                style = Tracklet.type.caption,
                color = colors.text,
                maxLines = 1,
                overflow = TextOverflow.Ellipsis
            )
        }
        Box(
            Modifier
                .size(44.dp)
                .clickable(role = Role.Button, onClick = chip.remove)
                .semantics { contentDescription = SharedWords.controlRemoveFilter(chip.field) },
            contentAlignment = Alignment.Center
        ) {
            Icon(
                TrackletIcons.Close,
                contentDescription = null,
                tint = colors.textTertiary,
                modifier = Modifier.size(14.dp)
            )
        }
    }
}
