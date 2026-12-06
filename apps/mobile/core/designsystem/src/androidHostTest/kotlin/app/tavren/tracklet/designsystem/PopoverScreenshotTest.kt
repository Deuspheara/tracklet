package app.tavren.tracklet.designsystem

import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.lazy.items
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.CompositionLocalProvider
import androidx.compose.ui.Modifier
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.platform.LocalDensity
import androidx.compose.ui.unit.Dp
import androidx.compose.ui.unit.dp
import app.tavren.tracklet.testing.ScreenshotSuite
import app.tavren.tracklet.testing.screenshot
import kotlin.test.Test

/** A choice on a wide window: a card where the person pressed, in a tablet's look and a laptop's. */
class PopoverScreenshotTest : ScreenshotSuite() {
    private val statuses = listOf("Backlog", "Todo", "In Progress", "In Review", "Done", "Canceled")

    @Composable
    private fun Choice(look: Look, x: Dp, y: Dp, search: Boolean) {
        val point = with(LocalDensity.current) { Offset(x.toPx(), y.toPx()) }
        val anchor = MenuAnchor().apply { this.point = point }
        TrackletTheme(dark = false) {
            CompositionLocalProvider(LocalLook provides look, LocalMenuAnchor provides anchor) {
                Screen {
                    Box(Modifier.fillMaxSize()) {
                        Text("A list of issues, behind the choice.", Modifier.padding(Space.screen))
                        PickerCard(
                            "Status",
                            onClose = {},
                            search = if (search) PickerSearch("", {}, "Search…") else null
                        ) {
                            items(statuses) { PickerRow(it, selected = it == "Todo", onClick = {}) }
                        }
                    }
                }
            }
        }
    }

    @Test
    fun tablet() = screenshot("popover-m3-800", height = 520, width = 800) {
        Choice(Look.Material, 300.dp, 120.dp, true)
    }

    @Test
    fun laptop() = screenshot("popover-1100", height = 520, width = 1100) {
        Choice(Look.Desktop, 600.dp, 120.dp, false)
    }

    @Test
    fun nearTheFoot() = screenshot("popover-flipped", height = 520, width = 1100) {
        Choice(Look.Desktop, 900.dp, 480.dp, false)
    }
}
