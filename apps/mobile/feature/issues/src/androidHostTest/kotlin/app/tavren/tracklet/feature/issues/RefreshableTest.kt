package app.tavren.tracklet.feature.issues

import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.material3.Text
import androidx.compose.runtime.CompositionLocalProvider
import androidx.compose.ui.Modifier
import androidx.compose.ui.platform.testTag
import androidx.compose.ui.test.ExperimentalTestApi
import androidx.compose.ui.test.onNodeWithTag
import androidx.compose.ui.test.performTouchInput
import androidx.compose.ui.test.runComposeUiTest
import androidx.compose.ui.test.swipeDown
import app.tavren.tracklet.designsystem.LocalLook
import app.tavren.tracklet.designsystem.Look
import app.tavren.tracklet.designsystem.Refreshable
import app.tavren.tracklet.designsystem.TrackletTheme
import app.tavren.tracklet.testing.ScreenshotSuite
import kotlin.test.Test
import kotlin.test.assertEquals

/** Pulling a list down asks again on a phone and a tablet, never on a laptop. */
@OptIn(ExperimentalTestApi::class)
class RefreshableTest : ScreenshotSuite() {
    private fun assertAsked(times: Int, look: Look) = runComposeUiTest {
        var asked = 0
        setContent {
            TrackletTheme(dark = false) {
                CompositionLocalProvider(LocalLook provides look) {
                    Refreshable(false, { asked++ }, Modifier.fillMaxSize().testTag("list")) {
                        LazyColumn(Modifier.fillMaxSize()) { items(40) { Text("Row $it") } }
                    }
                }
            }
        }
        onNodeWithTag("list").performTouchInput { swipeDown() }
        waitForIdle()
        assertEquals(times, asked)
    }

    @Test
    fun aPhoneAsksAgain() = assertAsked(1, Look.Phone)

    @Test
    fun aTabletAsksAgain() = assertAsked(1, Look.Material)

    @Test
    fun aLaptopDoesNot() = assertAsked(0, Look.Desktop)
}
