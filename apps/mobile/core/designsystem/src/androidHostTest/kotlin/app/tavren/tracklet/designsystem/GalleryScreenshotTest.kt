package app.tavren.tracklet.designsystem

import androidx.compose.foundation.background
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.padding
import androidx.compose.ui.Modifier
import app.tavren.tracklet.testing.ScreenshotSuite
import app.tavren.tracklet.testing.screenshot
import kotlin.test.Test

/** Every component in both themes. */
class GalleryScreenshotTest : ScreenshotSuite() {
    private fun capture(name: String, dark: Boolean) = screenshot(name, height = 1700) {
        TrackletTheme(dark = dark) {
            Column(
                Modifier.fillMaxSize().background(Tracklet.colors.canvas).padding(Space.lg),
                verticalArrangement = Arrangement.spacedBy(Space.md)
            ) { Gallery() }
        }
    }

    @Test
    fun light() = capture("gallery-light", dark = false)

    @Test
    fun dark() = capture("gallery-dark", dark = true)
}
