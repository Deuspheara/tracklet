/** A laptop's tables: a head naming the columns, bands over groups and one-line rows. */
package app.tavren.tracklet.designsystem

import androidx.compose.foundation.background
import androidx.compose.foundation.clickable
import androidx.compose.foundation.interaction.MutableInteractionSource
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.RowScope
import androidx.compose.foundation.layout.fillMaxHeight
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.remember
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.graphics.RectangleShape
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.semantics.heading
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.unit.Dp
import androidx.compose.ui.unit.dp

/** A row of a table: 40 high, lit under the pointer, which is a hand there. */
@Composable
fun ListLine(onClick: () -> Unit, content: @Composable RowScope.() -> Unit) {
    val interactions = remember { MutableInteractionSource() }
    Row(
        Modifier
            .fillMaxWidth()
            .desktopHover(interactions, RectangleShape)
            .clickable(interactions, indication = null, role = Role.Button, onClick = onClick)
            .heightIn(min = 40.dp)
            .padding(horizontal = Space.screen)
            .semantics(mergeDescendants = true) {},
        horizontalArrangement = Arrangement.spacedBy(Space.md),
        verticalAlignment = Alignment.CenterVertically,
        content = content
    )
}

/** The band over a group of rows, with how many it holds. */
@Composable
fun ListBand(name: String, count: Int) {
    Row(
        Modifier
            .fillMaxWidth()
            .background(Tracklet.colors.groupHeader)
            .heightIn(min = 32.dp)
            .padding(horizontal = Space.screen)
            .semantics(mergeDescendants = true) { heading() },
        horizontalArrangement = Arrangement.spacedBy(Space.sm),
        verticalAlignment = Alignment.CenterVertically
    ) {
        Text(name, style = Tracklet.type.secondary, color = Tracklet.colors.text)
        Text("$count", style = Tracklet.type.caption, color = Tracklet.colors.textTertiary)
    }
}

/** The names of a table's columns: the first takes what the others, each of its width, leave. */
@Composable
fun ListHead(first: String, vararg columns: Pair<String, Dp>) {
    Row(
        Modifier.fillMaxWidth().heightIn(min = 28.dp).padding(horizontal = Space.screen),
        horizontalArrangement = Arrangement.spacedBy(Space.md),
        verticalAlignment = Alignment.CenterVertically
    ) {
        Text(first, Modifier.weight(1f), style = Tracklet.type.caption, color = Tracklet.colors.textTertiary)
        columns.forEach { (name, width) ->
            Text(
                name,
                Modifier.width(width),
                style = Tracklet.type.caption,
                color = Tracklet.colors.textTertiary,
                maxLines = 1
            )
        }
    }
}

/** The share done, as a thin bar. */
@Composable
fun Meter(fraction: Float, modifier: Modifier) {
    Box(modifier.clip(CircleShape).background(Tracklet.colors.controlActive)) {
        Box(Modifier.fillMaxWidth(fraction.coerceIn(0f, 1f)).fillMaxHeight().background(Tracklet.colors.accent))
    }
}
