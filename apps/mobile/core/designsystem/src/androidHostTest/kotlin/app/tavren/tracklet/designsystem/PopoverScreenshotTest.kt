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

    @Composable
    private fun Menu(look: Look, x: Dp, y: Dp) {
        val point = with(LocalDensity.current) { Offset(x.toPx(), y.toPx()) }
        val anchor = MenuAnchor().apply { this.point = point }
        TrackletTheme(dark = true) {
            CompositionLocalProvider(LocalLook provides look, LocalMenuAnchor provides anchor) {
                Screen {
                    Box(Modifier.fillMaxSize()) {
                        Text("A list of issues, behind the menu.", Modifier.padding(Space.screen))
                        val choices: @Composable androidx.compose.foundation.layout.ColumnScope.() -> Unit = {
                            PopoverList { items(statuses) { PickerRow(it, selected = it == "Todo", onClick = {}) } }
                        }
                        ContextMenu(
                            "BTQ-1",
                            listOf(
                                MenuPart.Line("Status", sub = choices),
                                MenuPart.Line("Assign", sub = choices),
                                MenuPart.Line("Priority", sub = choices),
                                MenuPart.Separator,
                                MenuPart.Line("Copy ID", keys = listOf("Ctrl", "Shift", "C")),
                                MenuPart.Line("Archive", keys = listOf("E")),
                                MenuPart.Line("Delete…", danger = true)
                            ),
                            onClose = {},
                            showing = 0
                        )
                    }
                }
            }
        }
    }

    @Test
    fun tabletMenu() = screenshot("context-menu-m3-1000", height = 560, width = 1000) {
        Menu(Look.Material, 300.dp, 60.dp)
    }

    @Test
    fun laptopMenu() = screenshot("context-menu-1366", height = 560, width = 1366) { Menu(Look.Desktop, 500.dp, 60.dp) }
}
