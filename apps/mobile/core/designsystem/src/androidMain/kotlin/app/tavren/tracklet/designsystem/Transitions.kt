/** How pages, tabs and what lies over them come and go. */
package app.tavren.tracklet.designsystem

import androidx.compose.animation.AnimatedVisibility
import androidx.compose.animation.ContentTransform
import androidx.compose.animation.core.CubicBezierEasing
import androidx.compose.animation.core.LinearEasing
import androidx.compose.animation.core.MutableTransitionState
import androidx.compose.animation.core.Spring
import androidx.compose.animation.core.keyframes
import androidx.compose.animation.core.spring
import androidx.compose.animation.core.tween
import androidx.compose.animation.fadeIn
import androidx.compose.animation.fadeOut
import androidx.compose.animation.scaleIn
import androidx.compose.animation.scaleOut
import androidx.compose.animation.slideInHorizontally
import androidx.compose.animation.slideInVertically
import androidx.compose.animation.slideOutHorizontally
import androidx.compose.animation.slideOutVertically
import androidx.compose.animation.togetherWith
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.runtime.Composable
import androidx.compose.runtime.remember
import androidx.compose.ui.Modifier
import androidx.compose.ui.graphics.Shape
import androidx.compose.ui.unit.IntOffset
import androidx.compose.ui.unit.dp

/** How long a page takes to give way to another. */
const val PAGE_MILLIS = 350

/** Material's emphasized easing: quick to leave, long to settle. */
val Emphasized = CubicBezierEasing(0.2f, 0f, 0f, 1f)

/** The finger moves a page most at the start of the way back, as Android's own does. */
val BackEasing = CubicBezierEasing(0.1f, 0.1f, 0f, 1f)

/** How small the page being left grows, how far it draws aside and how round it becomes. */
const val BACK_SCALE = 0.9f
val BackShift = 24.dp
private val BackCorner = 32.dp

/** The corners are round as soon as the page moves at all. */
private const val ROUND_BY = 4f

/** The shape of a page `far` of the way back, from none to all of it. */
fun backShape(far: Float): Shape = RoundedCornerShape(BackCorner * (far * ROUND_BY).coerceAtMost(1f))

private fun <T> page() = tween<T>(PAGE_MILLIS, easing = Emphasized)

/** A page opens over the one before, from the side it will leave by. */
fun pageForward(): ContentTransform = (
    slideInHorizontally(page()) {
        it / 5
    } + fadeIn(tween(PAGE_MILLIS / 2, delayMillis = PAGE_MILLIS / 10))
    ) togetherWith
    (slideOutHorizontally(page()) { -it / 10 } + fadeOut(tween(PAGE_MILLIS / 3)))

/** The way back by a button: the same, the other way. */
fun pageBack(): ContentTransform = (
    slideInHorizontally(page()) {
        -it / 10
    } + fadeIn(tween(PAGE_MILLIS / 2, delayMillis = PAGE_MILLIS / 10))
    ) togetherWith
    (slideOutHorizontally(page()) { it / 5 } + fadeOut(tween(PAGE_MILLIS / 3)))

/**
 * The way back under the finger, as Android moves between its screens: the page being left shrinks
 * and draws away from the edge the gesture came from, over the one before, which grows into place.
 * Only once the gesture is as good as done does the page fade.
 */
fun pagePredictiveBack(fromRight: Boolean): ContentTransform {
    val away = if (fromRight) -1 else 1
    val finger = tween<IntOffset>(PAGE_MILLIS, easing = BackEasing)
    val enter = scaleIn(tween(PAGE_MILLIS, easing = BackEasing), initialScale = 0.95f) +
        slideInHorizontally(finger) { -away * it / 12 }
    val exit = scaleOut(tween(PAGE_MILLIS, easing = BackEasing), targetScale = BACK_SCALE) +
        slideOutHorizontally(finger) { away * it / 12 } +
        fadeOut(
            keyframes {
                durationMillis = PAGE_MILLIS
                1f at 0 using LinearEasing
                1f at PAGE_MILLIS * 4 / 5 using LinearEasing
                0f at PAGE_MILLIS
            }
        )
    // Under the page that leaves.
    return ContentTransform(enter, exit, targetContentZIndex = -1f)
}

/** One tab gives way to another: the new one fades up as the old one goes. */
fun tabChange(): ContentTransform = (
    fadeIn(
        tween(PAGE_MILLIS * 2 / 3, delayMillis = PAGE_MILLIS / 6)
    ) + scaleIn(page(), initialScale = 0.97f)
    ) togetherWith
    fadeOut(tween(PAGE_MILLIS / 6))

private fun <T> spatial() = spring<T>(dampingRatio = 0.85f, stiffness = Spring.StiffnessMediumLow)

/** What rises from the foot of the screen, with a little spring. */
val rises = slideInVertically(spatial()) { it } + fadeIn(tween(PAGE_MILLIS / 2))

/** And leaves by the same way. */
val sinks = slideOutVertically(tween(PAGE_MILLIS * 2 / 3, easing = Emphasized)) { it } +
    fadeOut(tween(PAGE_MILLIS / 2))

/** `content` rises into its place when it is first shown. */
@Composable
fun Rising(modifier: Modifier = Modifier, content: @Composable () -> Unit) {
    val shown = remember { MutableTransitionState(false) }
    shown.targetState = true
    AnimatedVisibility(shown, modifier, enter = rises) { content() }
}
