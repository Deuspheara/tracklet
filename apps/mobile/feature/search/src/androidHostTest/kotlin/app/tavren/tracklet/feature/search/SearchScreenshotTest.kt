package app.tavren.tracklet.feature.search

import app.tavren.tracklet.designsystem.TrackletTheme
import app.tavren.tracklet.model.Failure
import app.tavren.tracklet.model.Favorite
import app.tavren.tracklet.model.FavoriteKind
import app.tavren.tracklet.model.StateKind
import app.tavren.tracklet.testing.LargeText
import app.tavren.tracklet.testing.ScreenshotSuite
import app.tavren.tracklet.testing.screenshot
import kotlin.test.Test
import org.robolectric.RuntimeEnvironment

class SearchScreenshotTest : ScreenshotSuite() {
    private fun issue(number: Int, title: String, status: StateKind) = Hit(
        Favorite(FavoriteKind.Issue, "$number", "ENG-$number: $title"),
        status = IssueStatus(status, status.name)
    )

    private val seen = listOf(
        Hit(Favorite(FavoriteKind.Project, "p", "Project Atlas"), "#4cb782"),
        issue(5, "Add habit edit and delete actions", StateKind.Started),
        issue(7, "Add empty state for new users", StateKind.Todo),
        issue(1, "Create the creation flow", StateKind.Done),
        issue(6, "Handle time zone edge cases for the weekly streak view", StateKind.Backlog),
        Hit(Favorite(FavoriteKind.Team, "t", "Engineering"), "#5f64d5")
    )

    private fun capture(name: String, state: SearchState, dark: Boolean = false) = screenshot("search-$name") {
        TrackletTheme(dark = dark) { SearchContent(state, typing = false, SearchActions()) }
    }

    @Test
    fun recent() = capture("recent", SearchState(hits = seen))

    @Test
    fun recentDark() = capture("recent-dark", SearchState(hits = seen), dark = true)

    @Test
    fun nothingSeen() = capture("empty", SearchState())

    @Test
    fun searching() = capture("searching", SearchState("time", hits = seen.takeLast(2), searching = true))

    @Test
    fun noResults() = capture("none", SearchState("xyz", SearchType.Issues))

    @Test
    fun offline() = capture(
        "offline",
        SearchState("add", hits = seen.subList(1, 3), failure = Failure.Unreachable)
    )

    /** Text twice as large: nothing may be lost or pushed out of reach. */
    @Test
    fun largeText() = screenshot("search-large") {
        LargeText {
            TrackletTheme(dark = false) { SearchContent(SearchState(hits = seen), typing = false, SearchActions()) }
        }
    }

    @Test
    fun offlineInFrench() {
        RuntimeEnvironment.setQualifiers("+fr")
        capture("offline-fr", SearchState("add", hits = seen.subList(1, 3), failure = Failure.Unreachable))
    }
}
