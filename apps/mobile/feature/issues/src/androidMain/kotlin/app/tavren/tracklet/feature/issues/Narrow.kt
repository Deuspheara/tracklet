/** How a page tells a phone's width from a wider one. */
package app.tavren.tracklet.feature.issues

import androidx.compose.foundation.layout.BoxWithConstraints
import androidx.compose.foundation.layout.BoxWithConstraintsScope
import androidx.compose.runtime.Composable
import androidx.compose.ui.Modifier
import androidx.compose.ui.unit.dp

internal val PHONE_WIDTH = 600.dp

/** Says whether the room [content] has is a phone's, which holds one column. */
@Composable
internal fun Narrow(modifier: Modifier = Modifier, content: @Composable BoxWithConstraintsScope.(Boolean) -> Unit) {
    BoxWithConstraints(modifier) { content(maxWidth < PHONE_WIDTH) }
}
