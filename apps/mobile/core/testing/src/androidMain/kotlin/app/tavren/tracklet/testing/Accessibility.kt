/** What every screen drawn in a test is also held to. */
package app.tavren.tracklet.testing

import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.width
import androidx.compose.runtime.Composable
import androidx.compose.runtime.CompositionLocalProvider
import androidx.compose.ui.Modifier
import androidx.compose.ui.graphics.ImageBitmap
import androidx.compose.ui.graphics.luminance
import androidx.compose.ui.graphics.toPixelMap
import androidx.compose.ui.platform.LocalDensity
import androidx.compose.ui.semantics.SemanticsActions
import androidx.compose.ui.semantics.SemanticsNode
import androidx.compose.ui.semantics.SemanticsProperties
import androidx.compose.ui.semantics.getOrNull
import androidx.compose.ui.test.ExperimentalTestApi
import androidx.compose.ui.test.SemanticsMatcher
import androidx.compose.ui.test.captureToImage
import androidx.compose.ui.test.runComposeUiTest
import androidx.compose.ui.unit.Density
import androidx.compose.ui.unit.dp
import kotlin.math.abs

/** The smallest a thing to touch may be, in points. */
private const val TOUCH_MIN = 44f

private const val SETTLE_MILLIS = 1_000L

// A field as low as a pill holds one line, which stands in its middle; a taller one is a page to write on.
private const val PILL_MAX = 48f
private const val OFF_MIDDLE_MAX = 4f
private const val INK = 0.1f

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
 * one too small to hit, or a one-line field whose text is not in its middle.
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
        val fields = onAllNodes(SemanticsMatcher.keyIsDefined(SemanticsActions.SetText))
        fields.fetchSemanticsNodes().forEachIndexed { index, node ->
            val whole = node.size.height > 0 && node.boundsInRoot.height >= node.size.height
            if (!whole || node.size.height / scale > PILL_MAX) return@forEachIndexed
            val off = fields[index].captureToImage().offMiddle() / scale
            if (abs(off) > OFF_MIDDLE_MAX) {
                found += "text off the middle of its field by ${off.toInt()}: \"${node.said()}\" ${node.where()}"
            }
        }
    }
    return found
}

/** How far the middle of what is drawn stands under the middle of the picture, in pixels. */
private fun ImageBitmap.offMiddle(): Float {
    val pixels = toPixelMap()
    // The ground is read at a side, half way up, where no text reaches.
    val ground = pixels[width - 1, height / 2]
    val inked = (0 until height).filter { y ->
        (0 until width).any { x -> pixels[x, y].let { abs(it.luminance() - ground.luminance()) > INK } }
    }
    return if (inked.isEmpty()) 0f else (inked.first() + inked.last() + 1 - height) / 2f
}

/** `content` as someone sees it who asked for text twice as large. */
@Composable
fun LargeText(content: @Composable () -> Unit) {
    val density = LocalDensity.current
    CompositionLocalProvider(LocalDensity provides Density(density.density, fontScale = 2f), content = content)
}
