package app.tavren.tracklet.shared

import android.graphics.Bitmap
import androidx.compose.foundation.background
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.width
import androidx.compose.runtime.CompositionLocalProvider
import androidx.compose.ui.Modifier
import androidx.compose.ui.graphics.asAndroidBitmap
import androidx.compose.ui.test.ExperimentalTestApi
import androidx.compose.ui.test.SemanticsNodeInteraction
import androidx.compose.ui.test.SemanticsNodeInteractionsProvider
import androidx.compose.ui.test.captureToImage
import androidx.compose.ui.test.onNodeWithContentDescription
import androidx.compose.ui.test.onNodeWithText
import androidx.compose.ui.test.onRoot
import androidx.compose.ui.test.performMouseInput
import androidx.compose.ui.test.runComposeUiTest
import androidx.compose.ui.unit.dp
import app.tavren.tracklet.designsystem.DesktopBar
import app.tavren.tracklet.designsystem.DesktopButton
import app.tavren.tracklet.designsystem.IssueRow
import app.tavren.tracklet.designsystem.LocalLook
import app.tavren.tracklet.designsystem.Look
import app.tavren.tracklet.designsystem.Tracklet
import app.tavren.tracklet.designsystem.TrackletTheme
import app.tavren.tracklet.designsystem.generated.TrackletIcons
import app.tavren.tracklet.model.Priority
import app.tavren.tracklet.model.StateKind
import app.tavren.tracklet.presentation.IssueRowState
import app.tavren.tracklet.testing.ScreenshotSuite
import java.io.File
import kotlin.test.Test
import kotlin.test.assertFalse
import org.robolectric.RuntimeEnvironment

/** TRK-264: a mouse over a row, a sidebar entry and a button of a laptop. */
@OptIn(ExperimentalTestApi::class)
class HoverScreenshotTest : ScreenshotSuite() {
    private fun over(name: String, target: SemanticsNodeInteractionsProvider.() -> SemanticsNodeInteraction) =
        runComposeUiTest {
            RuntimeEnvironment.setQualifiers("+w700dp-h400dp")
            setContent {
                TrackletTheme(dark = true) {
                    CompositionLocalProvider(LocalLook provides Look.Desktop) {
                        Row(Modifier.width(700.dp).height(300.dp).background(Tracklet.colors.canvas)) {
                            Sidebar(SidebarFacts(workspace = "Acme"), Here(AppTab.MyIssues), FrameActions())
                            Column {
                                DesktopBar { DesktopButton({}, label = "New", glyph = TrackletIcons.Plus) }
                                listOf("Under the pointer", "Not under it").forEach { title ->
                                    IssueRow(
                                        IssueRowState(
                                            title,
                                            "ENG-1",
                                            title,
                                            StateKind.Todo,
                                            "Todo",
                                            Priority.High,
                                            null
                                        ),
                                        showAssignee = false,
                                        onClick = {}
                                    )
                                }
                            }
                        }
                    }
                }
            }
            val before = onRoot().captureToImage().asAndroidBitmap()
            target().performMouseInput { moveTo(center) }
            waitForIdle()
            val after = onRoot().captureToImage().asAndroidBitmap()
            // Kept to be looked at; what is checked is that the pointer changed the picture.
            val file = File("build/hover/$name.png").apply { parentFile?.mkdirs() }
            file.outputStream().use { after.compress(Bitmap.CompressFormat.PNG, 100, it) }
            assertFalse(after.sameAs(before), "$name: nothing shows under the pointer")
        }

    @Test
    fun row() = over("hover-row") { onNodeWithText("Under the pointer") }

    @Test
    fun sidebarEntry() = over("hover-sidebar") { onNodeWithText("Agent") }

    @Test
    fun button() = over("hover-button") { onNodeWithText("New") }

    /** TRK-263: what draws nothing of its own for the pointer is filled all the same. */
    @Test
    fun plainPressable() = over("hover-plain") { onNodeWithText("Acme") }
}
