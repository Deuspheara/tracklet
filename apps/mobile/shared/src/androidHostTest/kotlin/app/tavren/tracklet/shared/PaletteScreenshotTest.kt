package app.tavren.tracklet.shared

import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.runtime.Composable
import androidx.compose.ui.Modifier
import app.tavren.tracklet.designsystem.Look
import app.tavren.tracklet.designsystem.TrackletTheme
import app.tavren.tracklet.feature.search.Hit
import app.tavren.tracklet.feature.search.IssueStatus
import app.tavren.tracklet.model.Favorite
import app.tavren.tracklet.model.FavoriteKind
import app.tavren.tracklet.model.StateKind
import app.tavren.tracklet.presentation.layout.FormFactor
import app.tavren.tracklet.presentation.layout.Navigation
import app.tavren.tracklet.presentation.layout.paneLayout
import app.tavren.tracklet.testing.ScreenshotSuite
import app.tavren.tracklet.testing.screenshot
import kotlin.test.Test

/**
 * The command palette over the frame, beside the prototype's pictures (`prototypes/large-screens`,
 * `shots/v2-5-android-portrait-rail-palette.png` and `shots/5-googlebook-1366-my-palette.png`).
 */
class PaletteScreenshotTest : ScreenshotSuite() {
    private val places = listOf(
        Favorite(FavoriteKind.Project, "p1", "Cart redesign") to "#f2994a",
        Favorite(FavoriteKind.Project, "p2", "Tablet app") to "#4ea7fc",
        Favorite(FavoriteKind.View, "v1", "Bugs this week") to ""
    )
    private val found = listOf(
        Hit(
            Favorite(FavoriteKind.Issue, "i7", "BTQ-7: Cart shared between devices"),
            status = IssueStatus(StateKind.Started, "")
        ),
        Hit(
            Favorite(FavoriteKind.Issue, "i2", "BTQ-2: The cart empties after signing in"),
            status = IssueStatus(StateKind.Todo, "")
        )
    )

    private fun over(name: String, width: Int, height: Int, look: Look, here: Here, palette: @Composable () -> Unit) =
        screenshot(name, height = height, width = width) {
            TrackletTheme(dark = true) {
                Box(Modifier.fillMaxSize()) {
                    val navigation = paneLayout(
                        width.toFloat(),
                        if (look ==
                            Look.Desktop
                        ) {
                            FormFactor.Laptop
                        } else {
                            FormFactor.Touch
                        }
                    ).navigation
                    WideFrame(
                        navigation,
                        side = {
                            if (navigation == Navigation.Sidebar) {
                                Sidebar(SidebarFacts(workspace = "Atelier Lune"), here, FrameActions())
                            } else {
                                NavRail(railTabs(pinned = false), here, 3, FrameActions())
                            }
                        },
                        look = look
                    ) { SamplePage(here.tab.title) }
                    palette()
                }
            }
        }

    // A tablet upright with an issue in front: a Material 3 search view, the issue's actions first.
    @Test
    fun tablet() = over("palette-m3-800", 800, 1280, Look.Material, Here(AppTab.Inbox, FavoriteKind.Issue, "i1")) {
        PaletteView(
            Look.Material,
            issue = "BTQ-1  Pay in one click",
            words = "",
            onWords = {},
            items = paletteItems("", issueActions = true, places, found),
            onRun = {},
            onClose = {}
        )
    }

    // A Googlebook: the desktop's palette, words typed, the issues found after the places.
    @Test
    fun googlebook() = over("palette-1366", 1366, 768, Look.Desktop, Here(AppTab.MyIssues)) {
        PaletteView(
            Look.Desktop,
            issue = null,
            words = "cart",
            onWords = {},
            items = paletteItems("cart", issueActions = false, places, found),
            onRun = {},
            onClose = {}
        )
    }
}
