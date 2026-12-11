package app.tavren.tracklet.feature.issues.project

import androidx.compose.runtime.CompositionLocalProvider
import app.tavren.tracklet.designsystem.LocalWallClock
import app.tavren.tracklet.designsystem.TrackletTheme
import app.tavren.tracklet.feature.issues.list.IssueListActions
import app.tavren.tracklet.feature.issues.list.IssueListState
import app.tavren.tracklet.feature.issues.list.ListContent
import app.tavren.tracklet.feature.issues.list.ListSubject
import app.tavren.tracklet.feature.issues.names
import app.tavren.tracklet.model.Health
import app.tavren.tracklet.model.Label
import app.tavren.tracklet.model.Person
import app.tavren.tracklet.model.Priority
import app.tavren.tracklet.model.ProjectInfo
import app.tavren.tracklet.model.ProjectStatus
import app.tavren.tracklet.model.ProjectUpdate
import app.tavren.tracklet.model.StateKind
import app.tavren.tracklet.presentation.IssueRowState
import app.tavren.tracklet.presentation.IssueSection
import app.tavren.tracklet.presentation.WallClock
import app.tavren.tracklet.testing.LargeText
import app.tavren.tracklet.testing.ScreenshotSuite
import app.tavren.tracklet.testing.screenshot
import kotlin.test.Test
import kotlinx.datetime.TimeZone
import org.robolectric.RuntimeEnvironment

/** Thursday 14 May 2026, 09:00 UTC, and that day counted from 1970. */
private const val NOW = 1_778_749_200_000L
private const val TODAY = 20_587L

class ProjectScreenshotTest : ScreenshotSuite() {
    private val grace = Person("g", "Grace Okafor", "#c97c3d", isAgent = false)

    private val directory = names.copy(people = listOf(grace), labels = listOf(Label("l", "Mobile", "#eb5757")))

    private val project = ProjectInfo(
        "p",
        "Project Atlas",
        "Build the first usable version of the app so people can file issues and follow them.",
        ProjectStatus.InProgress,
        "#4cb782",
        leadId = "g",
        startOn = TODAY - 40,
        targetOn = TODAY + 25,
        health = Health.AtRisk,
        priority = Priority.High,
        labelIds = listOf("l"),
        teamIds = listOf("team"),
        issues = 12,
        done = 5
    )

    private val overview = ProjectState("Project Atlas", "#4cb782", project, directory = directory)

    private val updates = overview.copy(
        tab = ProjectTab.Updates,
        updates = listOf(
            ProjectUpdate("2", "g", Health.AtRisk, "The release waits for review.", NOW - 7_200_000),
            ProjectUpdate("1", "g", Health.OnTrack, "Sign-in and the inbox are done.", NOW - 259_200_000)
        )
    )

    private val rows = IssueListState(
        title = "Engineering",
        sections = listOf(
            IssueSection(
                "In Progress",
                listOf(
                    IssueRowState(
                        "1",
                        "ENG-1",
                        "Create the creation flow",
                        StateKind.Started,
                        "In Progress",
                        Priority.High,
                        grace
                    )
                )
            )
        ),
        loading = false,
        directory = directory
    )

    private fun capture(name: String, dark: Boolean = false, content: @androidx.compose.runtime.Composable () -> Unit) =
        screenshot(name) {
            TrackletTheme(dark = dark) {
                CompositionLocalProvider(
                    LocalWallClock provides WallClock({
                        NOW
                    }, { TimeZone.UTC }),
                    content = content
                )
            }
        }

    private fun page(name: String, state: ProjectState, issues: ProjectIssues? = null, dark: Boolean = false) =
        capture("project-$name", dark) { ProjectContent(state, issues, {}, ProjectActions()) }

    @Test
    fun overview() = page("overview", overview)

    @Test
    fun overviewDark() = page("overview-dark", overview, dark = true)

    @Test
    fun marks() = capture("project-marks") {
        ProjectContent(overview.copy(choosing = true, icon = "rocket-launch"), null, {}, ProjectActions())
    }

    @Test
    fun updates() = page("updates", updates)

    @Test
    fun noUpdates() = page("no-updates", updates.copy(updates = emptyList()))

    @Test
    fun issues() = page(
        "issues",
        overview.copy(tab = ProjectTab.Issues),
        ProjectIssues(rows, IssueListActions())
    )

    @Test
    fun loading() = page("loading", ProjectState("Project Atlas", "#4cb782"))

    @Test
    fun team() = capture("team-list") { ListContent(ListSubject.Team("team"), rows, {}, IssueListActions()) }

    @Test
    fun french() {
        RuntimeEnvironment.setQualifiers("+fr")
        page("overview-fr", overview)
    }

    /** Text twice as large: nothing may be lost or pushed out of reach. */
    @Test
    fun largeText() = screenshot("project-large") {
        LargeText {
            TrackletTheme(dark = false) {
                CompositionLocalProvider(LocalWallClock provides WallClock({ NOW }, { TimeZone.UTC })) {
                    ProjectContent(overview, null, {}, ProjectActions())
                }
            }
        }
    }
}
