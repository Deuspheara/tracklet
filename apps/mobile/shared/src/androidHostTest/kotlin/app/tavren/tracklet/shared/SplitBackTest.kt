package app.tavren.tracklet.shared

import androidx.activity.ComponentActivity
import androidx.compose.runtime.mutableStateListOf
import androidx.compose.ui.test.ExperimentalTestApi
import androidx.compose.ui.test.runAndroidComposeUiTest
import androidx.navigation3.runtime.NavEntry
import androidx.navigation3.ui.NavDisplay
import app.tavren.tracklet.designsystem.TrackletTheme
import app.tavren.tracklet.testing.ScreenshotSuite
import kotlin.test.Test
import kotlin.test.assertEquals
import kotlin.test.assertFalse
import kotlin.test.assertTrue
import org.robolectric.annotation.Config

/** The system's Back beside a list: a page at a time, as the header's arrow goes. */
@OptIn(ExperimentalTestApi::class)
class SplitBackTest : ScreenshotSuite() {
    @Test
    @Config(qualifiers = "w1280dp-h800dp")
    fun backClosesTheIssueThenThePageUnderItAndLeavesOnlyFromTheStart() = runAndroidComposeUiTest<ComponentActivity> {
        val keys = mutableStateListOf("my-issues", "Team:t1", "Issue:ENG-1")
        setContent {
            TrackletTheme(dark = false) {
                NavDisplay(
                    entries = keys.map { key ->
                        NavEntry(key, metadata = if (key.startsWith("Issue")) detailPane else listPane) {
                            SamplePage(key)
                        }
                    },
                    sceneStrategies = listOf(splitScenes()),
                    onBack = { keys.removeAt(keys.lastIndex) }
                )
            }
        }
        waitForIdle()
        val back = activity!!.onBackPressedDispatcher

        back.onBackPressed()
        waitForIdle()
        assertEquals(listOf("my-issues", "Team:t1"), keys.toList())

        back.onBackPressed()
        waitForIdle()
        assertEquals(listOf("my-issues"), keys.toList())
        assertFalse(activity!!.isFinishing)

        // From the tab's first screen, Back is the system's: the app goes.
        assertFalse(back.hasEnabledCallbacks())
        back.onBackPressed()
        assertTrue(activity!!.isFinishing)
    }
}
