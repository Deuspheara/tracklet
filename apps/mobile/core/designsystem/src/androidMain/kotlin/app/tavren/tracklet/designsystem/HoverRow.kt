/** A laptop's one-line list row, whose actions appear under the pointer. */
package app.tavren.tracklet.designsystem

import androidx.compose.foundation.background
import androidx.compose.foundation.focusGroup
import androidx.compose.foundation.hoverable
import androidx.compose.foundation.interaction.MutableInteractionSource
import androidx.compose.foundation.interaction.collectIsHoveredAsState
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.RowScope
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.padding
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.alpha
import androidx.compose.ui.focus.onFocusChanged
import androidx.compose.ui.unit.dp

/**
 * `facts` fill the row; `actions` keep their place and are drawn while the pointer is over the row
 * or one of them has the focus. Unseen, they are still read out and can be pressed.
 */
@Composable
fun HoverRow(actions: @Composable RowScope.() -> Unit, facts: @Composable RowScope.() -> Unit) {
    val interactions = remember { MutableInteractionSource() }
    val hovered by interactions.collectIsHoveredAsState()
    var focused by remember { mutableStateOf(false) }
    val shown = hovered || focused
    Row(
        Modifier
            .fillMaxWidth()
            .hoverable(interactions)
            .then(if (shown) Modifier.background(Tracklet.colors.rowHover) else Modifier)
            .heightIn(min = 40.dp)
            .padding(horizontal = Space.screen),
        horizontalArrangement = Arrangement.spacedBy(Space.md),
        verticalAlignment = Alignment.CenterVertically
    ) {
        facts()
        Row(
            Modifier.onFocusChanged { focused = it.hasFocus }.focusGroup().alpha(if (shown) 1f else 0f),
            verticalAlignment = Alignment.CenterVertically,
            content = actions
        )
    }
}
