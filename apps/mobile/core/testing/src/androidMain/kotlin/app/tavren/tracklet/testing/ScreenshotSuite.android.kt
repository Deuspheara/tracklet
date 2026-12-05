package app.tavren.tracklet.testing

import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.width
import androidx.compose.runtime.Composable
import androidx.compose.runtime.CompositionLocalProvider
import androidx.compose.ui.Modifier
import androidx.compose.ui.platform.LocalInspectionMode
import androidx.compose.ui.unit.dp
import com.github.takahirom.roborazzi.RoborazziOptions
import com.github.takahirom.roborazzi.captureRoboImage
import org.junit.runner.RunWith
import org.robolectric.RobolectricTestRunner
import org.robolectric.RuntimeEnvironment
import org.robolectric.annotation.Config
import org.robolectric.annotation.GraphicsMode

@RunWith(RobolectricTestRunner::class)
@GraphicsMode(GraphicsMode.Mode.NATIVE)
// Tall enough for the longest picture; each is cut to its own height.
@Config(sdk = [35], qualifiers = "w393dp-h2400dp-420dpi")
/** A class of tests that draw the app, on the JVM. */
abstract class ScreenshotSuite

// Half size is enough to see a change; a few stray pixels of antialiasing are not one.
private val options = RoborazziOptions(
    compareOptions = RoborazziOptions.CompareOptions(changeThreshold = 0.002f),
    recordOptions = RoborazziOptions.RecordOptions(resizeScale = 0.5)
)

/**
 * Draw `content`, `width` by `height` points, and compare it with the picture `name` in the
 * module's `screenshots/android`, or with `-Precord` record the picture.
 */
fun ScreenshotSuite.screenshot(
    name: String,
    height: Int = PHONE_HEIGHT,
    width: Int = PHONE_WIDTH,
    content: @Composable () -> Unit
) {
    // A window as wide as the picture, for what lays itself out by the window's width.
    if (width != PHONE_WIDTH) RuntimeEnvironment.setQualifiers("+w${width}dp-h${maxOf(height, PHONE_HEIGHT)}dp")
    // Before the picture: what it leaves running (a spinner) would otherwise run on through this.
    val found = complaints(height, width, content)
    captureRoboImage("screenshots/android/$name.png", options) {
        // As a preview draws it: what moves without end is held still.
        CompositionLocalProvider(LocalInspectionMode provides true) {
            Box(Modifier.width(width.dp).height(height.dp)) { content() }
        }
    }
    check(found.isEmpty()) { "$name: ${found.joinToString("; ")}" }
}
