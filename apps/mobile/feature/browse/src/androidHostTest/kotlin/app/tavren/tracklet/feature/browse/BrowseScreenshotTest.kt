package app.tavren.tracklet.feature.browse

import androidx.compose.foundation.layout.Box
import androidx.compose.runtime.CompositionLocalProvider
import androidx.compose.ui.geometry.Offset
import app.tavren.tracklet.designsystem.LocalLook
import app.tavren.tracklet.designsystem.LocalMenuAnchor
import app.tavren.tracklet.designsystem.Look
import app.tavren.tracklet.designsystem.MenuAnchor
import app.tavren.tracklet.designsystem.TrackletTheme
import app.tavren.tracklet.model.Failure
import app.tavren.tracklet.model.Favorite
import app.tavren.tracklet.model.FavoriteKind
import app.tavren.tracklet.model.Health
import app.tavren.tracklet.model.Person
import app.tavren.tracklet.model.Priority
import app.tavren.tracklet.model.ProjectInfo
import app.tavren.tracklet.model.ProjectStatus
import app.tavren.tracklet.testing.LargeText
import app.tavren.tracklet.testing.ScreenshotSuite
import app.tavren.tracklet.testing.screenshot
import kotlin.test.Test
import org.robolectric.RuntimeEnvironment

class BrowseScreenshotTest : ScreenshotSuite() {
    private fun row(kind: FavoriteKind, name: String, detail: String = "", color: String = "") =
        BrowseRow(Favorite(kind, name, name), detail, color)

    private val listed = BrowseState(
        BrowseSection.Projects,
        listOf(
            BrowseGroup("In Progress", listOf(row(FavoriteKind.Project, "Beacon", "4/9", "#c97c3d"))),
            BrowseGroup(
                "Planned",
                listOf(
                    row(FavoriteKind.Project, "Atlas", "3/12", "#4cb782"),
                    row(FavoriteKind.Project, "A project whose name is far too long for one line", "", "#5f64d5")
                )
            )
        ),
        loading = false
    )

    private val kept = BrowseState(
        BrowseSection.Favorites,
        listOf(
            BrowseGroup(
                "",
                listOf(
                    row(FavoriteKind.Project, "Atlas", color = "#4cb782"),
                    row(FavoriteKind.Team, "Engineering", color = "#5f64d5"),
                    row(FavoriteKind.View, "Mine this week"),
                    row(FavoriteKind.Issue, "ENG-198: Investigate empty states")
                )
            )
        ),
        loading = false
    )

    private fun capture(name: String, state: BrowseState, dark: Boolean = false) = screenshot("browse-$name") {
        TrackletTheme(dark = dark) { BrowseContent(state, {}, {}, {}) }
    }

    @Test
    fun laptop() = screenshot("browse-projects-laptop", width = 1000, height = 420) {
        val info = ProjectInfo(
            "a", "Atlas", "", ProjectStatus.InProgress, "#4cb782", null, null, 20_820,
            Health.OnTrack, issues = 12, done = 3
        )
        val lead = Person("u", "Ada Moreau", "#5f64d5", isAgent = false)
        val rows = listOf(BrowseRow(Favorite(FavoriteKind.Project, "a", "Atlas"), "3/12", "#4cb782", info, lead))
        TrackletTheme(dark = true) {
            CompositionLocalProvider(LocalLook provides Look.Desktop) {
                val groups = listOf(BrowseGroup("In Progress", rows))
                BrowseContent(listed.copy(groups = groups, arranged = groups), {}, {}, {}, onNew = {})
            }
        }
    }

    @Test
    fun laptopFiltered() = screenshot("browse-projects-laptop-filtered", width = 1000, height = 420) {
        val arrangement = ProjectArrangement(
            statuses = setOf(ProjectStatus.InProgress),
            priorities = setOf(Priority.Urgent)
        )
        TrackletTheme(dark = true) {
            CompositionLocalProvider(LocalLook provides Look.Desktop) {
                BrowseContent(listed.copy(arrangement = arrangement, arranged = emptyList()), {}, {}, {})
            }
        }
    }

    /** Opened from the Filter button of a laptop-wide window: the card goes to the menu's free side. */
    @Test
    fun laptopFilterMenu() = screenshot("browse-projects-laptop-filter", width = 1280, height = 480) {
        val pressed = MenuAnchor().apply { point = Offset(2920f, 230f) }
        TrackletTheme(dark = true) {
            CompositionLocalProvider(LocalLook provides Look.Desktop, LocalMenuAnchor provides pressed) {
                Box {
                    BrowseContent(listed, {}, {}, {})
                    ProjectFilterMenu(ProjectArrangement(), emptyList(), {}, {}, showing = 1)
                }
            }
        }
    }

    @Test
    fun projects() = capture("projects", listed)

    @Test
    fun projectsDark() = capture("projects-dark", listed, dark = true)

    @Test
    fun favorites() = capture("favorites", kept)

    @Test
    fun noFavorites() = capture("no-favorites", BrowseState(BrowseSection.Favorites, loading = false))

    @Test
    fun noViews() = capture("no-views", BrowseState(BrowseSection.Views, loading = false))

    @Test
    fun unreachable() = capture(
        "unreachable",
        BrowseState(BrowseSection.Teams, loading = false, failure = Failure.Unreachable)
    )

    // TRK-291: a laptop's table of projects in French.
    @Test
    fun french() {
        RuntimeEnvironment.setQualifiers("+fr")
        screenshot("browse-projects-fr", width = 1000, height = 420) {
            TrackletTheme(dark = false) {
                CompositionLocalProvider(LocalLook provides Look.Desktop) {
                    BrowseContent(listed.copy(arranged = listed.groups), {}, {}, {}, onNew = {})
                }
            }
        }
    }

    /** Text twice as large: nothing may be lost or pushed out of reach. */
    @Test
    fun largeText() = screenshot("browse-large") {
        LargeText {
            TrackletTheme(dark = false) { BrowseContent(listed, {}, {}, {}) }
        }
    }
}
