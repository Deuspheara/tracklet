package app.tavren.tracklet.feature.issues

import androidx.compose.runtime.Composable
import androidx.compose.runtime.CompositionLocalProvider
import app.tavren.tracklet.designsystem.LocalLook
import app.tavren.tracklet.designsystem.Look
import app.tavren.tracklet.designsystem.TrackletTheme
import app.tavren.tracklet.feature.issues.cycles.CyclesState
import app.tavren.tracklet.feature.issues.cycles.NewCycleDialog
import app.tavren.tracklet.feature.issues.initiatives.NewInitiativeDialog
import app.tavren.tracklet.testing.ScreenshotSuite
import app.tavren.tracklet.testing.screenshot
import kotlin.test.Test

/** TRK-269: what a laptop asks before it makes something. */
class NewPlanScreenshotTest : ScreenshotSuite() {
    @Composable
    private fun Laptop(content: @Composable () -> Unit) {
        TrackletTheme(dark = true) { CompositionLocalProvider(LocalLook provides Look.Desktop, content = content) }
    }

    @Test
    fun initiative() = screenshot("new-initiative-laptop", width = 1000, height = 640) {
        Laptop { NewInitiativeDialog(null, 20_798, {}, {}) }
    }

    @Test
    fun cycle() = screenshot("new-cycle-laptop", width = 1000, height = 640) {
        Laptop { NewCycleDialog(CyclesState(teams = mapOf("t" to "Store"), today = 20_798), {}, {}) }
    }
}
