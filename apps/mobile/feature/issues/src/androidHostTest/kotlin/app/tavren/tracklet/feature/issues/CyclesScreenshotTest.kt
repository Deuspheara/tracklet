package app.tavren.tracklet.feature.issues

import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.CompositionLocalProvider
import app.tavren.tracklet.designsystem.LocalLook
import app.tavren.tracklet.designsystem.Look
import app.tavren.tracklet.designsystem.TrackletTheme
import app.tavren.tracklet.feature.issues.cycles.CyclesActions
import app.tavren.tracklet.feature.issues.cycles.CyclesContent
import app.tavren.tracklet.feature.issues.cycles.CyclesState
import app.tavren.tracklet.feature.issues.cycles.ScopeChart
import app.tavren.tracklet.model.CycleSummary
import app.tavren.tracklet.model.Progress
import app.tavren.tracklet.model.TrendUnit
import app.tavren.tracklet.presentation.ScopeSeries
import app.tavren.tracklet.presentation.cycleSections
import app.tavren.tracklet.testing.LargeText
import app.tavren.tracklet.testing.ScreenshotSuite
import app.tavren.tracklet.testing.screenshot
import kotlin.test.Test

/** TRK-248: the cycles of a team, wide windows. */
class CyclesScreenshotTest : ScreenshotSuite() {
    // 2026-12-06.
    private val today = 20_798L

    private fun cycle(number: Int, from: Long, to: Long, done: Int, total: Int, started: Int = 0) = CycleSummary(
        "c$number", "t", number, "", "Checkout and delivery", from, to,
        Progress(done, total), started, Progress(done * 3, total * 3)
    )

    private val all = listOf(
        cycle(13, today - 17, today - 4, 11, 12),
        cycle(14, today - 7, today + 6, 4, 11, started = 3),
        cycle(15, today + 7, today + 20, 0, 0)
    )

    private val listed = CyclesState(
        sections = cycleSections(all, today),
        teams = mapOf("t" to "Boutique"),
        today = today,
        loading = false
    )

    @Composable
    private fun Window(look: Look, dark: Boolean, state: CyclesState) {
        TrackletTheme(dark = dark) {
            CompositionLocalProvider(LocalLook provides look) { CyclesContent(state, CyclesActions()) }
        }
    }

    @Test
    fun list() = screenshot("cycles-list-1000", width = 1000, height = 520) { Window(Look.Material, false, listed) }

    @Test
    fun listDark() = screenshot("cycles-list-dark-1000", width = 1000, height = 520) {
        Window(Look.Desktop, true, listed)
    }

    private val series = ScopeSeries(
        scope = listOf(7, 7, 8, 8, 9, 9, 10, 10, 10, 11, 11, 11, 11, 11),
        completed = listOf(0, 0, 0, 1, 1, 1, 1, 4),
        today = 7,
        started = listOf(1, 2, 2, 3, 4, 4, 5, 7)
    )

    @Composable
    private fun Page(look: Look, dark: Boolean) {
        val open = all[1]
        TrackletTheme(dark = dark) {
            CompositionLocalProvider(LocalLook provides look) {
                CyclesContent(
                    listed.copy(open = open.id),
                    CyclesActions(),
                    scope = { ScopeChart(it, series, today, TrendUnit.Day) },
                    issues = { Text("Issues of the cycle, as any list shows them") }
                )
            }
        }
    }

    @Test
    fun page() = screenshot("cycles-page-1000", width = 1000, height = 720) { Page(Look.Material, false) }

    @Test
    fun pageDark() = screenshot("cycles-page-dark-1000", width = 1000, height = 720) { Page(Look.Desktop, true) }

    @Test
    fun empty() = screenshot("cycles-empty-1000", width = 1000, height = 320) {
        Window(Look.Material, false, listed.copy(sections = emptyList()))
    }

    /** Text twice as large on a tablet held upright: names keep a readable line. */
    @Test
    fun largeText() = screenshot("cycles-large-640", width = 640, height = 520) {
        LargeText { Window(Look.Material, false, listed) }
    }
}
