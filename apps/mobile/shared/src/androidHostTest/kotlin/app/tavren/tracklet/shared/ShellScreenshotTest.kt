package app.tavren.tracklet.shared

import androidx.compose.foundation.background
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.padding
import androidx.compose.material3.HorizontalDivider
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import app.tavren.tracklet.designsystem.Space
import app.tavren.tracklet.designsystem.Tracklet
import app.tavren.tracklet.designsystem.TrackletTheme
import app.tavren.tracklet.testing.ScreenshotSuite
import app.tavren.tracklet.testing.screenshot
import kotlin.test.Test

/** A page as plain as can be, so that the pictures are of the frame around it. */
@Composable
internal fun SamplePage(title: String) {
    Column(Modifier.fillMaxSize().background(Tracklet.colors.canvas).padding(Space.screen)) {
        Text(title, style = Tracklet.type.largeTitle, color = Tracklet.colors.text)
        listOf("Name the release", "Design the daily list", "Implement the completion toggle").forEach {
            Text(
                it,
                style = Tracklet.type.body,
                color = Tracklet.colors.text,
                modifier = Modifier.padding(vertical = Space.md)
            )
            HorizontalDivider(color = Tracklet.colors.borderSubtle)
        }
    }
}

/** The frame of the app round its pages, at each width it changes at. */
class ShellScreenshotTest : ScreenshotSuite() {
    // The phone's: the same as before there were wider frames.
    @Test
    fun phone() = screenshot("shell-phone") {
        TrackletTheme(dark = false) {
            Box(Modifier.fillMaxSize().background(Tracklet.colors.canvas)) {
                SamplePage("My issues")
                FloatingBar(
                    places = barTabs(pinned = false),
                    selected = AppTab.MyIssues,
                    unread = 2,
                    onSelect = {},
                    onSwitch = {},
                    modifier = Modifier.align(Alignment.BottomCenter)
                )
            }
        }
    }
}
