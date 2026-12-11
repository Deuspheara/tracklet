/**
 * The bar over a list while issues are selected, as the desktop's floating bulk bar
 * (`crates/desktop/src/screens/bulk_bar/mod.rs`): how many, the properties set on all of them, and
 * a way out. Plain for now; its final look comes with the large-screen design.
 */
package app.tavren.tracklet.feature.issues.list

import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.horizontalScroll
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.semantics.LiveRegionMode
import androidx.compose.ui.semantics.liveRegion
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.unit.dp
import app.tavren.tracklet.designsystem.Space
import app.tavren.tracklet.designsystem.Tracklet
import app.tavren.tracklet.designsystem.WordButton
import app.tavren.tracklet.designsystem.bottomClearance
import app.tavren.tracklet.presentation.IssueProperty
import app.tavren.tracklet.presentation.SharedWords

/** What the bar sets on every selected issue. */
private val BULK = listOf(IssueProperty.Status, IssueProperty.Assignee, IssueProperty.Priority, IssueProperty.Labels)

/** Shown at the foot of the list while one or more issues are selected and nothing lies over it. */
@Composable
internal fun BulkBar(state: IssueListState, actions: IssueListActions) {
    val count = state.selection.selected.size
    if (count == 0 || state.overlay != null) return
    Box(
        Modifier.fillMaxSize().padding(start = Space.sm, end = Space.sm, bottom = bottomClearance() + Space.sm),
        contentAlignment = Alignment.BottomCenter
    ) {
        Row(
            Modifier
                .background(Tracklet.colors.popover, RoundedCornerShape(14.dp))
                .border(1.dp, Tracklet.colors.borderPanel, RoundedCornerShape(14.dp))
                .padding(start = Space.lg, end = Space.xs, top = Space.xs, bottom = Space.xs),
            horizontalArrangement = Arrangement.spacedBy(Space.xs),
            verticalAlignment = Alignment.CenterVertically
        ) {
            Text(
                SharedWords.listSelected(count),
                style = Tracklet.type.secondary,
                color = Tracklet.colors.text,
                maxLines = 1,
                softWrap = false,
                modifier = Modifier.semantics { liveRegion = LiveRegionMode.Polite }
            )
            // A narrow pane scrolls the properties sideways rather than breaking their words; the
            // count and the way out stay in view.
            Row(
                Modifier.weight(1f, fill = false).horizontalScroll(rememberScrollState()),
                horizontalArrangement = Arrangement.spacedBy(Space.xs),
                verticalAlignment = Alignment.CenterVertically
            ) {
                BULK.forEach { property -> WordButton(property.title, { actions.pick(property) }) }
            }
            WordButton(SharedWords.listClear, actions.clearSelection, quiet = true)
        }
    }
}
