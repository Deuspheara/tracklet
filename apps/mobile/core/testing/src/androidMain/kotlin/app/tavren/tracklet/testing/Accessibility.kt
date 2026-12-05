/** What every screen drawn in a test is also held to. */
package app.tavren.tracklet.testing

import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.width
import androidx.compose.runtime.Composable
import androidx.compose.runtime.CompositionLocalProvider
import androidx.compose.ui.Modifier
import androidx.compose.ui.platform.LocalDensity
import androidx.compose.ui.semantics.SemanticsActions
import androidx.compose.ui.semantics.SemanticsNode
import androidx.compose.ui.semantics.SemanticsProperties
import androidx.compose.ui.semantics.getOrNull
import androidx.compose.ui.test.ExperimentalTestApi
import androidx.compose.ui.test.SemanticsMatcher
import androidx.compose.ui.test.runComposeUiTest
import androidx.compose.ui.unit.Density
import androidx.compose.ui.unit.dp

/** The smallest a thing to touch may be, in points. */
private const val TOUCH_MIN = 44f

private const val SETTLE_MILLIS = 1_000L

// A link within a text is read as part of that text, which says it is one.
private val actionable = SemanticsMatcher("can be pressed") {
    SemanticsActions.OnClick in it.config && SemanticsProperties.LinkTestMarker !in it.config
}

/** What a screen reader would say of the node, from itself and what it merges. */
private fun SemanticsNode.said(): String = buildList {
    config.getOrNull(SemanticsProperties.ContentDescription)?.let(::addAll)
    config.getOrNull(SemanticsProperties.Text)?.forEach { add(it.text) }
    config.getOrNull(SemanticsProperties.EditableText)?.let { add(it.text) }
}.joinToString(" ").trim()

private fun SemanticsNode.where(): String = "at ${boundsInRoot.left.toInt()},${boundsInRoot.top.toInt()}"

/**
 * Draw `content` and say what in it a person could not use: something to press that has no name,
 * or one too small to hit.
 */
@OptIn(ExperimentalTestApi::class)
fun ScreenshotSuite.complaints(height: Int, width: Int = PHONE_WIDTH, content: @Composable () -> Unit): List<String> {
    val found = mutableListOf<String>()
    runComposeUiTest {
        // A spinner never comes to rest: time is moved on by hand, enough to lay everything out.
        mainClock.autoAdvance = false
        setContent { Box(Modifier.width(width.dp).height(height.dp)) { content() } }
        mainClock.advanceTimeBy(SETTLE_MILLIS)
        val scale = density.density
        onAllNodes(actionable).fetchSemanticsNodes().forEach { node ->
            if (node.said().isEmpty()) found += "nothing to read on what is pressed ${node.where()}"
            // Compose widens a small target for the finger, as far as its neighbours allow.
            val target = node.touchBoundsInRoot
            val onScreen = target.width > 0 && target.height > 0 && node.boundsInRoot.height > 0
            val tooSmall = target.width / scale < TOUCH_MIN || target.height / scale < TOUCH_MIN
            // A row half scrolled out of sight is cut, not small.
            val cut = node.boundsInRoot.height < node.size.height || node.boundsInRoot.width < node.size.width
            if (onScreen && tooSmall && !cut) {
                found += "too small to touch: \"${node.said()}\" is " +
                    "${(target.width / scale).toInt()}x${(target.height / scale).toInt()}"
            }
        }
    }
    return found
}

/** `content` as someone sees it who asked for text twice as large. */
@Composable
fun LargeText(content: @Composable () -> Unit) {
    val density = LocalDensity.current
    CompositionLocalProvider(LocalDensity provides Density(density.density, fontScale = 2f), content = content)
}
