package app.tavren.tracklet.designsystem

import androidx.compose.foundation.background
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.FlowRow
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.padding
import androidx.compose.runtime.CompositionLocalProvider
import androidx.compose.ui.Modifier
import app.tavren.tracklet.designsystem.generated.TrackletIcons
import app.tavren.tracklet.model.Priority
import app.tavren.tracklet.model.StateKind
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

    // A tablet's controls (Material 3, TRK-231): what changes from the phone's.
    private fun tablet(name: String, dark: Boolean) = screenshot(name, height = 360, width = 800) {
        TrackletTheme(dark = dark) {
            CompositionLocalProvider(LocalLook provides Look.Material) {
                Column(
                    Modifier.fillMaxSize().background(Tracklet.colors.canvas).padding(Space.lg),
                    verticalArrangement = Arrangement.spacedBy(Space.md)
                ) {
                    ScreenActions(
                        primary = ScreenAction("Filter", {}, TrackletIcons.Filter),
                        menu = listOf(ScreenAction("Refresh", {}, TrackletIcons.Cycle))
                    )
                    CapsuleChoice(listOf(1 to "Assigned", 2 to "Created", 3 to "Subscribed"), selected = 1, onSelect = {
                    })
                    FlowRow(horizontalArrangement = Arrangement.spacedBy(Space.sm)) {
                        Chip("Status", {}, "In Progress") { StatusGlyph(StateKind.Started, "") }
                        Chip("Priority", {}, "Urgent") { PriorityGlyph(Priority.Urgent) }
                        Chip("Assignee", {}, "Assign", quiet = true)
                        Chip("Label", {}, "Design") { Dot("#d946ef") }
                    }
                }
            }
        }
    }

    @Test
    fun tabletLight() = tablet("gallery-m3-light", dark = false)

    @Test
    fun tabletDark() = tablet("gallery-m3-dark", dark = true)
}
