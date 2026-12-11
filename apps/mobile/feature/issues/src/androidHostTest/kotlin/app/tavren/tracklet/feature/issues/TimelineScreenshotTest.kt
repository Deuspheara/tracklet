package app.tavren.tracklet.feature.issues

import androidx.compose.runtime.Composable
import androidx.compose.runtime.CompositionLocalProvider
import app.tavren.tracklet.designsystem.LocalLook
import app.tavren.tracklet.designsystem.Look
import app.tavren.tracklet.designsystem.TrackletTheme
import app.tavren.tracklet.feature.issues.timeline.TimelineActions
import app.tavren.tracklet.feature.issues.timeline.TimelineContent
import app.tavren.tracklet.feature.issues.timeline.TimelineState
import app.tavren.tracklet.model.Health
import app.tavren.tracklet.model.Milestone
import app.tavren.tracklet.model.ProjectInfo
import app.tavren.tracklet.model.ProjectStatus
import app.tavren.tracklet.presentation.TimelineZoom
import app.tavren.tracklet.presentation.timelineRows
import app.tavren.tracklet.testing.LargeText
import app.tavren.tracklet.testing.ScreenshotSuite
import app.tavren.tracklet.testing.screenshot
import kotlin.test.Test

/** TRK-251: the projects timeline, wide windows. */
class TimelineScreenshotTest : ScreenshotSuite() {
    // 2026-12-06.
    private val today = 20_798L

    private fun project(id: String, name: String, status: ProjectStatus, color: String, from: Long?, to: Long?) =
        ProjectInfo(
            id, name, "Move the storefront to the new checkout", status, color, null, from, to,
            Health.OnTrack, issues = 24, done = 9
        )

    private val projects = listOf(
        project("a", "Checkout", ProjectStatus.InProgress, "#5e6ad2", today - 30, today + 25),
        project("b", "Delivery", ProjectStatus.Planned, "#26b5ce", today + 10, today + 70),
        project("c", "Loyalty", ProjectStatus.InProgress, "#4cb782", today - 60, today - 5),
        project("d", "Returns", ProjectStatus.Backlog, "#f2994a", null, null)
    )

    private val state = TimelineState(rows = timelineRows(projects), today = today, loading = false)

    @Composable
    private fun Window(look: Look, dark: Boolean, state: TimelineState) {
        TrackletTheme(dark = dark) {
            CompositionLocalProvider(LocalLook provides look) { TimelineContent(state, TimelineActions()) }
        }
    }

    @Test
    fun month() = screenshot("timeline-month-1000", width = 1000, height = 480) { Window(Look.Material, false, state) }

    @Test
    fun monthDark() = screenshot("timeline-month-dark-1000", width = 1000, height = 480) {
        Window(
            Look.Desktop,
            true,
            state.copy(
                milestones = listOf(
                    Milestone("m", "a", "Beta", today - 10, completed = true),
                    Milestone("n", "a", "Launch", today + 20),
                    Milestone("o", "b", "Pilot", today + 40)
                )
            )
        )
    }

    @Test
    fun withTheRail() = screenshot("timeline-rail-1000", width = 1000, height = 520) {
        Window(Look.Material, false, state.copy(selected = "a"))
    }

    @Test
    fun year() = screenshot("timeline-year-1000", width = 1000, height = 480) {
        Window(Look.Material, false, state.copy(zoom = TimelineZoom.Year))
    }

    @Test
    fun anUnscheduledProject() = screenshot("timeline-unscheduled-1000", width = 1000, height = 520) {
        Window(Look.Material, false, state.copy(selected = "d"))
    }

    /** Text twice as large: the choice of zoom takes its own line, and the screen still draws. */
    @Test
    fun largeText() = screenshot("timeline-large-840", width = 840, height = 520) {
        LargeText { Window(Look.Material, false, state) }
    }

    @Test
    fun empty() = screenshot("timeline-empty-1000", width = 1000, height = 320) {
        Window(Look.Material, false, TimelineState(today = today, loading = false))
    }
}
