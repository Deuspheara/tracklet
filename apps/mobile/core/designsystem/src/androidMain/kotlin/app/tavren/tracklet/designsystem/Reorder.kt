/** Rows of a column that are pulled up or down to where they are let go. */
package app.tavren.tracklet.designsystem

import androidx.compose.foundation.gestures.detectDragGestures
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableFloatStateOf
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Modifier
import androidx.compose.ui.graphics.graphicsLayer
import androidx.compose.ui.input.pointer.pointerInput
import androidx.compose.ui.zIndex
import kotlin.math.roundToInt

/** Which row is carried, and how far it has been pulled. */
class Reorder {
    var carried by mutableStateOf<String?>(null)
        private set
    var pulled by mutableFloatStateOf(0f)
        private set

    internal fun start(id: String) {
        carried = id
        pulled = 0f
    }

    internal fun pull(by: Float) {
        pulled += by
    }

    internal fun end() {
        carried = null
        pulled = 0f
    }
}

@Composable
fun rememberReorder(): Reorder = remember { Reorder() }

/** The place `pulled` px of drag takes a row of `index`, among `count` rows `step` px high. */
fun reorderTarget(index: Int, count: Int, pulled: Float, step: Float): Int =
    (index + (pulled / step).roundToInt()).coerceIn(0, (count - 1).coerceAtLeast(0))

/**
 * The row `id`, at `index` of `count`, follows a drag past the slop and, let go, `onMove` says
 * where it was put. A click is not a drag, so the row still opens.
 */
fun Modifier.reorderable(
    state: Reorder,
    id: String,
    index: Int,
    count: Int,
    step: Float,
    onMove: (from: Int, to: Int) -> Unit
): Modifier = this
    .zIndex(if (state.carried == id) 1f else 0f)
    .graphicsLayer { translationY = if (state.carried == id) state.pulled else 0f }
    .pointerInput(id, index, count, step) {
        detectDragGestures(
            onDragStart = { state.start(id) },
            onDrag = { change, by ->
                change.consume()
                state.pull(by.y)
            },
            onDragEnd = {
                val to = reorderTarget(index, count, state.pulled, step)
                state.end()
                if (to != index) onMove(index, to)
            },
            onDragCancel = { state.end() }
        )
    }
