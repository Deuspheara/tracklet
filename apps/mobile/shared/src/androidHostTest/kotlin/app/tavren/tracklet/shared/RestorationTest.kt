package app.tavren.tracklet.shared

import androidx.compose.ui.test.ExperimentalTestApi
import androidx.compose.ui.test.StateRestorationTester
import androidx.compose.ui.test.runComposeUiTest
import app.tavren.tracklet.testing.ScreenshotSuite
import kotlin.test.Test
import kotlin.test.assertEquals
import kotlin.test.assertTrue

/**
 * Android brings a screen back from its saved state. (iOS keeps nothing of a Compose screen: there
 * the app remembers its stacks itself, `StackMemory`.)
 */
@OptIn(ExperimentalTestApi::class)
class RestorationTest : ScreenshotSuite() {
    @Test
    fun aTabsStackComesBackWhenItsScreenIsMadeAgain() = runComposeUiTest {
        val restoration = StateRestorationTester(this)
        lateinit var stack: TabStack
        restoration.setContent { stack = rememberTabStack(AppTab.MyIssues) }
        waitForIdle()
        stack.open("ENG-1")
        stack.open("ENG-2")
        waitForIdle()
        val before = stack

        restoration.emulateSaveAndRestore()
        waitForIdle()

        assertTrue(before !== stack)
        assertEquals(listOf("Issue:ENG-1", "Issue:ENG-2"), stack.pages)
    }
}
