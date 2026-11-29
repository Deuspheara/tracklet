package app.tavren.tracklet.feature.browse

import app.tavren.tracklet.designsystem.TrackletTheme
import app.tavren.tracklet.model.Failure
import app.tavren.tracklet.model.Favorite
import app.tavren.tracklet.model.FavoriteKind
import app.tavren.tracklet.testing.LargeText
import app.tavren.tracklet.testing.ScreenshotSuite
import app.tavren.tracklet.testing.screenshot
import kotlin.test.Test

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
                    row(FavoriteKind.Project, "A project whose name is far too long for one line", "", "#5e6ad2")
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
                    row(FavoriteKind.Team, "Engineering", color = "#5e6ad2"),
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

    /** Text twice as large: nothing may be lost or pushed out of reach. */
    @Test
    fun largeText() = screenshot("browse-large") {
        LargeText {
            TrackletTheme(dark = false) { BrowseContent(listed, {}, {}, {}) }
        }
    }
}
