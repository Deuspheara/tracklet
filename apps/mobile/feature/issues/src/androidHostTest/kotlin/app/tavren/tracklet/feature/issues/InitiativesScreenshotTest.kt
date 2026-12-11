package app.tavren.tracklet.feature.issues

import androidx.compose.runtime.Composable
import androidx.compose.runtime.CompositionLocalProvider
import app.tavren.tracklet.designsystem.LocalLook
import app.tavren.tracklet.designsystem.Look
import app.tavren.tracklet.designsystem.TrackletTheme
import app.tavren.tracklet.feature.issues.initiatives.InitiativesActions
import app.tavren.tracklet.feature.issues.initiatives.InitiativesContent
import app.tavren.tracklet.feature.issues.initiatives.InitiativesState
import app.tavren.tracklet.model.Health
import app.tavren.tracklet.model.Initiative
import app.tavren.tracklet.model.InitiativeStatus
import app.tavren.tracklet.model.ProjectInfo
import app.tavren.tracklet.model.ProjectStatus
import app.tavren.tracklet.model.ProjectUpdate
import app.tavren.tracklet.presentation.initiativeSections
import app.tavren.tracklet.presentation.now
import app.tavren.tracklet.testing.LargeText
import app.tavren.tracklet.testing.ScreenshotSuite
import app.tavren.tracklet.testing.screenshot
import kotlin.test.Test
import org.robolectric.RuntimeEnvironment

/** TRK-249: the initiatives of the workspace, wide windows. */
class InitiativesScreenshotTest : ScreenshotSuite() {
    private val today = 20_798L
    private val hour = 3_600_000L

    private fun project(id: String, name: String, issues: Int, done: Int, health: Health?) = ProjectInfo(
        id,
        name,
        "",
        ProjectStatus.InProgress,
        leadId = "me",
        health = health,
        issues = issues,
        done = done
    )

    private val projects = listOf(
        project("p1", "Tablet layout", 24, 18, Health.OnTrack),
        project("p2", "Keyboard and pointer", 16, 6, Health.AtRisk),
        project("p3", "Delivery date", 10, 10, null)
    ).associateBy { it.id }

    private val updates = listOf(
        ProjectUpdate("u1", "me", Health.AtRisk, "Keyboard support slips a week.", now() - 2 * hour),
        ProjectUpdate("u2", "me", Health.OnTrack, "Split view is in review. Dark mode is done.", now() - 30 * hour)
    )

    private fun initiative(
        id: String,
        name: String,
        status: InitiativeStatus,
        target: Long,
        parent: String? = null,
        projects: List<String> = emptyList(),
        text: String = "",
        written: List<ProjectUpdate> = emptyList()
    ) = Initiative(id, name, "", text, status, "me", target, parent, projects, written)

    private val all = listOf(
        initiative(
            "i1",
            "Launch the tablet app",
            InitiativeStatus.Active,
            today + 55,
            projects = listOf("p1", "p2"),
            text = "One app for tablets: split view, keyboard and pointer, the same gestures everywhere.",
            written = updates
        ),
        initiative("i2", "Fewer abandoned carts", InitiativeStatus.Active, today + 40, projects = listOf("p3")),
        initiative("i3", "Clear delivery", InitiativeStatus.Planned, today + 83, parent = "i1"),
        initiative("i4", "Identity refresh", InitiativeStatus.Completed, today - 6, projects = listOf("p3"))
    )

    private val listed = InitiativesState(
        sections = initiativeSections(all),
        initiatives = all,
        projects = projects,
        directory = names,
        today = today,
        loading = false
    )

    @Composable
    private fun Window(look: Look, dark: Boolean, state: InitiativesState) {
        TrackletTheme(dark = dark) {
            CompositionLocalProvider(LocalLook provides look) { InitiativesContent(state, InitiativesActions()) }
        }
    }

    @Test
    fun list() = screenshot("initiatives-list-1000", width = 1000, height = 520) {
        Window(Look.Material, false, listed)
    }

    @Test
    fun listDark() = screenshot("initiatives-list-dark-1000", width = 1000, height = 520) {
        Window(Look.Desktop, true, listed)
    }

    @Test
    fun page() = screenshot("initiatives-page-1000", width = 1000, height = 820) {
        Window(Look.Material, false, listed.copy(open = "i1"))
    }

    @Test
    fun pageDark() = screenshot("initiatives-page-dark-1000", width = 1000, height = 820) {
        Window(Look.Desktop, true, listed.copy(open = "i1"))
    }

    @Test
    fun subInitiative() = screenshot("initiatives-sub-1000", width = 1000, height = 420) {
        Window(Look.Material, false, listed.copy(open = "i3"))
    }

    @Test
    fun empty() = screenshot("initiatives-empty-1000", width = 1000, height = 320) {
        Window(Look.Material, false, listed.copy(sections = emptyList(), initiatives = emptyList()))
    }

    @Test
    fun listFrench() {
        RuntimeEnvironment.setQualifiers("+fr")
        screenshot("initiatives-list-fr-1000", width = 1000, height = 520) { Window(Look.Desktop, true, listed) }
    }

    @Test
    fun pageFrench() {
        RuntimeEnvironment.setQualifiers("+fr")
        screenshot("initiatives-page-fr-1000", width = 1000, height = 820) {
            Window(Look.Desktop, true, listed.copy(open = "i1"))
        }
    }

    /** Text twice as large on a tablet held upright: names keep a readable line. */
    @Test
    fun largeText() = screenshot("initiatives-large-640", width = 640, height = 520) {
        LargeText { Window(Look.Material, false, listed) }
    }
}
