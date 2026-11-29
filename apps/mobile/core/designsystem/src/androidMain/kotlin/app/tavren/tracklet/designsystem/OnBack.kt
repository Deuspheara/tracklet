/** The system's way back (the gesture, or Android's button), and what moves with it. */
package app.tavren.tracklet.designsystem

import androidx.compose.animation.core.animateFloatAsState
import androidx.compose.animation.core.snap
import androidx.compose.animation.core.spring
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Modifier
import androidx.compose.ui.graphics.graphicsLayer
import androidx.navigationevent.NavigationEvent
import androidx.navigationevent.NavigationEventInfo
import androidx.navigationevent.NavigationEventTransitionState
import androidx.navigationevent.compose.NavigationBackHandler
import androidx.navigationevent.compose.rememberNavigationEventState

/** Takes the system's way back while this is shown. */
@Composable
fun OnBack(onBack: () -> Unit) {
    NavigationBackHandler(state = rememberNavigationEventState(NavigationEventInfo.None), onBackCompleted = onBack)
}

/**
 * Takes the system's way back for something laid over the screen, and gives what moves it with the
 * gesture, as Android moves its own screens: it shrinks, rounds its corners and draws away from
 * the edge the finger came from. A gesture given up springs back. Put the modifier on what goes.
 */
@Composable
fun backShrinks(enabled: Boolean = true, onBack: () -> Unit): Modifier {
    val state = rememberNavigationEventState(NavigationEventInfo.None)
    NavigationBackHandler(state = state, isBackEnabled = enabled, onBackCompleted = onBack)
    val going = (state.transitionState as? NavigationEventTransitionState.InProgress)?.latestEvent
    // The edge is remembered, so that springing back goes the way it came.
    var away by remember { mutableStateOf(1f) }
    if (going != null) away = if (going.swipeEdge == NavigationEvent.EDGE_RIGHT) -1f else 1f
    val progress by animateFloatAsState(
        going?.progress ?: 0f,
        animationSpec = if (going != null) snap() else spring(),
        label = "back gesture"
    )
    return Modifier.graphicsLayer {
        val far = BackEasing.transform(progress)
        if (far > 0f) {
            val scale = 1f - (1f - BACK_SCALE) * far
            scaleX = scale
            scaleY = scale
            translationX = away * far * BackShift.toPx()
            shape = backShape(far)
            clip = true
        }
    }
}
