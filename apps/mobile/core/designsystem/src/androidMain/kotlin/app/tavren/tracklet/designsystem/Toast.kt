package app.tavren.tracklet.designsystem

import androidx.compose.foundation.background
import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.widthIn
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.material3.ButtonDefaults
import androidx.compose.material3.Snackbar
import androidx.compose.material3.Text
import androidx.compose.material3.TextButton
import androidx.compose.runtime.Composable
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.semantics.LiveRegionMode
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.semantics.liveRegion
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.unit.dp

/** How long a toast stays, in milliseconds; one with an action stays long enough to use it. */
const val TOAST_MILLIS = 5_000L

/** One that offers something to do stays long enough to be read and then pressed. */
const val ACTION_TOAST_MILLIS = 9_000L

/** What a toast offers to do about what it says, such as undoing it. */
data class ToastAction(val label: String, val run: () -> Unit)

/** A dark note above the bar, read aloud when it appears. */
@Composable
fun Toast(words: String, modifier: Modifier = Modifier, action: ToastAction? = null) {
    val colors = Tracklet.colors
    if (LocalLook.current == Look.Desktop) {
        Snackbar(
            modifier = modifier
                .padding(bottom = bottomClearance())
                .padding(horizontal = Space.screen)
                .widthIn(max = 480.dp)
                .semantics { liveRegion = LiveRegionMode.Polite },
            action = action?.let {
                {
                    TextButton(
                        onClick = it.run,
                        colors = ButtonDefaults.textButtonColors(contentColor = colors.canvas)
                    ) { Text(it.label, style = Tracklet.type.bodyStrong) }
                }
            },
            containerColor = colors.text,
            contentColor = colors.canvas
        ) { Text(words, style = Tracklet.type.secondary) }
        return
    }
    Row(
        modifier
            .padding(bottom = bottomClearance())
            .padding(horizontal = Space.screen)
            // The page's colours, turned over: dark on a light page.
            .background(colors.text, RoundedCornerShape(16.dp))
            .padding(start = Space.lg, end = if (action == null) Space.lg else Space.xs)
            .heightIn(min = Space.touch)
            .semantics { liveRegion = LiveRegionMode.Polite },
        verticalAlignment = Alignment.CenterVertically
    ) {
        Text(
            words,
            style = Tracklet.type.secondary,
            color = colors.canvas,
            modifier = Modifier.weight(1f, fill = false).padding(vertical = Space.md)
        )
        if (action != null) {
            Text(
                action.label,
                style = Tracklet.type.secondary.copy(fontWeight = FontWeight.SemiBold),
                color = colors.canvas,
                modifier = Modifier
                    .clip(RoundedCornerShape(12.dp))
                    .clickable(role = Role.Button, onClick = action.run)
                    .padding(Space.md)
            )
        }
    }
}
