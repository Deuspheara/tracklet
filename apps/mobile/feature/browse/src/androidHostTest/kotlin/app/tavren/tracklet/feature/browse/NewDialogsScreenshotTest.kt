package app.tavren.tracklet.feature.browse

import androidx.compose.runtime.Composable
import androidx.compose.runtime.CompositionLocalProvider
import app.tavren.tracklet.designsystem.LocalLook
import app.tavren.tracklet.designsystem.Look
import app.tavren.tracklet.designsystem.TrackletTheme
import app.tavren.tracklet.testing.ScreenshotSuite
import app.tavren.tracklet.testing.screenshot
import kotlin.test.Test

/** TRK-269: what a laptop asks before it makes something. */
class NewDialogsScreenshotTest : ScreenshotSuite() {
    @Composable
    private fun Laptop(content: @Composable () -> Unit) {
        TrackletTheme(dark = true) { CompositionLocalProvider(LocalLook provides Look.Desktop, content = content) }
    }

    @Test
    fun project() = screenshot("new-project-laptop", width = 1000, height = 640) {
        Laptop { NewProjectDialog(null, {}, {}, now = 20_798) }
    }

    @Test
    fun view() = screenshot("new-view-laptop", width = 1000, height = 640) {
        Laptop { NewViewDialog(null, {}, {}) }
    }
}
