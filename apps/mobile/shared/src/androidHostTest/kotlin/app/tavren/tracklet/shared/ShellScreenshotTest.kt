package app.tavren.tracklet.shared

import androidx.compose.foundation.background
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.padding
import androidx.compose.material3.HorizontalDivider
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.CompositionLocalProvider
import androidx.compose.runtime.remember
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.navigation3.runtime.NavEntry
import androidx.navigation3.ui.NavDisplay
import app.tavren.tracklet.designsystem.Look
import app.tavren.tracklet.designsystem.Space
import app.tavren.tracklet.designsystem.Tracklet
import app.tavren.tracklet.designsystem.TrackletTheme
import app.tavren.tracklet.model.Favorite
import app.tavren.tracklet.model.FavoriteKind
import app.tavren.tracklet.model.Team
import app.tavren.tracklet.presentation.layout.FormFactor
import app.tavren.tracklet.presentation.layout.Navigation
import app.tavren.tracklet.presentation.layout.paneLayout
import app.tavren.tracklet.testing.ScreenshotSuite
import app.tavren.tracklet.testing.screenshot
import kotlin.test.Test
import kotlinx.coroutines.runBlocking
import org.robolectric.RuntimeEnvironment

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

    private val facts = SidebarFacts(
        workspace = "Acme",
        unread = 3,
        favorites = listOf(
            Favorite(FavoriteKind.Project, "p1", "Atlas launch"),
            Favorite(FavoriteKind.View, "v1", "Bugs this week"),
            Favorite(FavoriteKind.Issue, "ENG-12", "ENG-12 Name the release")
        ),
        teams = listOf(
            Team("t1", "ENG", "Engineering", emptyList(), emptyList(), color = "#5e6ad2"),
            Team("t2", "DES", "Design", emptyList(), emptyList(), color = "#e5484d"),
            Team("t3", "OPS", "Operations", emptyList(), emptyList())
        ),
        projectColors = mapOf("p1" to "#26b5ce")
    )

    // Googlebook's look unless told otherwise: the pictures from before tablets had one of their own.
    private fun wide(
        name: String,
        width: Int,
        height: Int,
        here: Here = Here(AppTab.MyIssues),
        dark: Boolean = false,
        look: Look = Look.Desktop,
        kept: Map<String, String> = emptyMap()
    ) = screenshot(name, height = height, width = width) {
        val memory =
            remember { ForgetfulSidebarMemory().also { m -> runBlocking { kept.forEach { (k, v) -> m.note(k, v) } } } }
        TrackletTheme(dark = dark) {
            CompositionLocalProvider(LocalSidebarMemory provides memory) {
                val navigation = paneLayout(width.toFloat(), FormFactor.Touch).navigation
                WideFrame(
                    navigation,
                    side = {
                        if (navigation == Navigation.Sidebar) {
                            Sidebar(facts, here, FrameActions())
                        } else {
                            NavRail(railTabs(pinned = false), here, facts.unread, FrameActions())
                        }
                    },
                    look = look
                ) { SamplePage(here.tab.title) }
            }
        }
    }

    // A tablet upright, or half of a wide screen: the rail.
    @Test
    fun medium() = wide("shell-700", width = 700, height = 1000)

    @Test
    fun expanded() = wide("shell-1000", width = 1000, height = 800)

    // A tablet on its side, a laptop: the desktop's sidebar.
    @Test
    fun large() = wide("shell-1280", width = 1280, height = 800)

    @Test
    fun extraLarge() = wide("shell-1600", width = 1600, height = 900)

    @Test
    fun largeDark() = wide("shell-1280-dark", width = 1280, height = 800, dark = true)

    // A team's page: its row is the one lit, not My issues'.
    @Test
    fun onATeam() =
        wide("shell-1280-team", width = 1280, height = 800, here = Here(AppTab.Teams, FavoriteKind.Team, "t1"))

    // What the person left: the workspace section folded, the sidebar wider, a team's folder open.
    @Test
    fun remembered() = wide(
        "shell-1280-remembered",
        width = 1280,
        height = 800,
        kept = mapOf("open:section:Workspace" to "0", "width" to "320.0", "open:team:t2" to "1")
    )

    @Test
    fun railOnTheInbox() = wide("shell-700-inbox", width = 700, height = 1000, here = Here(AppTab.Inbox))

    // A tablet's inbox: the list as wide as the desktop's, the issue beside it.
    private fun split(name: String, open: Boolean, look: Look = Look.Desktop, dark: Boolean = false) =
        screenshot(name, height = 800, width = 1280) {
            TrackletTheme(dark = dark) {
                WideFrame(
                    Navigation.Sidebar,
                    side = { Sidebar(facts, Here(AppTab.Inbox), FrameActions()) },
                    look = look
                ) {
                    val list = NavEntry("inbox", metadata = listPane) { SamplePage("Inbox") }
                    val issue = NavEntry("ENG-12", metadata = detailPane) { SamplePage("ENG-12 Name the release") }
                    Box(Modifier.fillMaxSize().background(Tracklet.colors.window)) {
                        NavDisplay(
                            if (open) {
                                listOf(
                                    list,
                                    issue
                                )
                            } else {
                                listOf(list)
                            },
                            sceneStrategies = listOf(splitScenes()),
                            onBack = {
                            }
                        )
                    }
                }
            }
        }

    @Test
    fun french() {
        RuntimeEnvironment.setQualifiers("+fr")
        wide("shell-1280-fr", width = 1280, height = 800)
    }

    @Test
    fun listBesideTheIssue() = split("shell-1280-split", open = true)

    @Test
    fun listWithNothingOpen() = split("shell-1280-split-empty", open = false)

    // A tablet's own look (Material 3 Expressive): the rail upright, the expanded rail on its side.
    @Test
    fun tabletUpright() =
        wide("shell-m3-800", width = 800, height = 1280, here = Here(AppTab.Inbox), look = Look.Material)

    @Test
    fun tabletUprightDark() = wide(
        "shell-m3-800-dark",
        width = 800,
        height = 1280,
        here = Here(AppTab.Inbox),
        dark = true,
        look = Look.Material
    )

    @Test
    fun tabletOnItsSide() = wide("shell-m3-1280", width = 1280, height = 800, look = Look.Material)

    @Test
    fun tabletOnItsSideDark() =
        wide("shell-m3-1280-dark", width = 1280, height = 800, dark = true, look = Look.Material)

    @Test
    fun tabletBesideTheIssue() = split("shell-m3-1280-split", open = true, look = Look.Material, dark = true)
}
