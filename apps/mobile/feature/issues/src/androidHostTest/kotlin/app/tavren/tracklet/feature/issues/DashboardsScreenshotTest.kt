package app.tavren.tracklet.feature.issues

import androidx.compose.runtime.Composable
import androidx.compose.runtime.CompositionLocalProvider
import app.tavren.tracklet.designsystem.LocalLook
import app.tavren.tracklet.designsystem.Look
import app.tavren.tracklet.designsystem.TrackletTheme
import app.tavren.tracklet.feature.issues.dashboards.DashboardsActions
import app.tavren.tracklet.feature.issues.dashboards.DashboardsContent
import app.tavren.tracklet.feature.issues.dashboards.DashboardsState
import app.tavren.tracklet.feature.issues.dashboards.Naming
import app.tavren.tracklet.feature.issues.dashboards.TileFigures
import app.tavren.tracklet.model.DashTile
import app.tavren.tracklet.model.Dashboard
import app.tavren.tracklet.model.Grouping
import app.tavren.tracklet.model.InsightBar
import app.tavren.tracklet.model.InsightMeasure
import app.tavren.tracklet.model.InsightPeriod
import app.tavren.tracklet.model.Insights
import app.tavren.tracklet.model.TileKind
import app.tavren.tracklet.model.TileScope
import app.tavren.tracklet.model.TrendUnit
import app.tavren.tracklet.testing.ScreenshotSuite
import app.tavren.tracklet.testing.screenshot
import kotlin.test.Test

/** TRK-250: dashboards, wide windows. */
class DashboardsScreenshotTest : ScreenshotSuite() {
    private fun tile(kind: TileKind, slice: Grouping?) =
        DashTile(kind, TileScope.All, InsightMeasure.Count, slice, null)

    private val tiles = listOf(
        tile(TileKind.Columns, Grouping.Status),
        tile(TileKind.Trend, Grouping.Status),
        tile(TileKind.Number, Grouping.Status),
        tile(TileKind.Columns, null)
    )

    private val health = Dashboard("d", "Team health", "me", tiles)

    private fun bars(vararg counts: Pair<String, Int>) = Insights(
        issues = counts.sumOf { it.second },
        value = counts.sumOf { it.second }.toDouble(),
        bars = counts.map { (name, n) -> InsightBar(name.lowercase(), name, n.toDouble(), n, emptyList()) },
        segments = emptyList(),
        unit = TrendUnit.Week,
        trend = emptyList()
    )

    private val trend = Insights(
        issues = 58,
        value = 58.0,
        bars = emptyList(),
        segments = emptyList(),
        unit = TrendUnit.Week,
        trend = (0L until 10L).map { InsightPeriod(20_700 + it * 7, 4 + (it % 4).toInt(), 3 + (it % 3).toInt()) }
    )

    private val figures = listOf(
        TileFigures.Ready(bars("Backlog" to 14, "Todo" to 9, "In progress" to 7, "Done" to 28)),
        TileFigures.Ready(trend),
        TileFigures.Ready(bars("Open" to 30)),
        TileFigures.Unreadable
    )

    @Composable
    private fun Window(look: Look, dark: Boolean, state: DashboardsState) {
        TrackletTheme(dark = dark) {
            CompositionLocalProvider(LocalLook provides look) { DashboardsContent(state, DashboardsActions()) }
        }
    }

    private val listed = DashboardsState(
        dashboards = listOf(health, Dashboard("e", "Roadmap", "me", tiles.take(2))),
        loading = false
    )

    @Test
    fun list() = screenshot("dashboards-list-1000", width = 1000, height = 360) { Window(Look.Material, false, listed) }

    @Test
    fun page() = screenshot("dashboards-page-1000", width = 1000, height = 900) {
        Window(Look.Material, false, listed.copy(open = "d", figures = figures))
    }

    @Test
    fun pageDark() = screenshot("dashboards-page-dark-1000", width = 1000, height = 900) {
        Window(Look.Desktop, true, listed.copy(open = "d", figures = figures))
    }

    @Test
    fun loading() = screenshot("dashboards-loading-1000", width = 1000, height = 700) {
        Window(Look.Material, false, listed.copy(open = "d", figures = tiles.map { TileFigures.Loading }))
    }

    @Test
    fun naming() = screenshot("dashboards-new-1000", width = 1000, height = 520) {
        Window(Look.Material, false, listed.copy(naming = Naming.New))
    }

    @Test
    fun empty() = screenshot("dashboards-empty-1000", width = 1000, height = 320) {
        Window(Look.Material, false, DashboardsState(loading = false))
    }
}
