package app.tavren.tracklet.feature.issues.list

import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.runtime.Composable
import androidx.compose.runtime.CompositionLocalProvider
import androidx.compose.ui.Modifier
import app.tavren.tracklet.designsystem.LocalLook
import app.tavren.tracklet.designsystem.Look
import app.tavren.tracklet.designsystem.Screen
import app.tavren.tracklet.designsystem.TrackletTheme
import app.tavren.tracklet.feature.issues.names
import app.tavren.tracklet.model.Failure
import app.tavren.tracklet.model.Grouping
import app.tavren.tracklet.model.InsightBar
import app.tavren.tracklet.model.InsightMeasure
import app.tavren.tracklet.model.InsightPart
import app.tavren.tracklet.model.InsightPeriod
import app.tavren.tracklet.model.InsightSegment
import app.tavren.tracklet.model.Insights
import app.tavren.tracklet.model.Person
import app.tavren.tracklet.model.Priority
import app.tavren.tracklet.model.StateKind
import app.tavren.tracklet.model.TrendUnit
import app.tavren.tracklet.presentation.IssueRowState
import app.tavren.tracklet.presentation.IssueSection
import app.tavren.tracklet.testing.ScreenshotSuite
import app.tavren.tracklet.testing.screenshot
import kotlin.test.Test

/** TRK-247: the figures beside a list, as a breakdown by status split by priority, and as a trend. */
class InsightsScreenshotTest : ScreenshotSuite() {
    private val grace = Person("g", "Grace Okafor", "#c97c3d", isAgent = false)

    private fun row(n: Int, title: String, status: StateKind, priority: Priority) =
        IssueRowState("$n", "ENG-$n", title, status, status.name.replace("Started", "In Progress"), priority, grace)

    private val sections = listOf(
        IssueSection(
            "Todo",
            listOf(
                row(231, "Review the phone inbox", StateKind.Todo, Priority.Medium),
                row(232, "Name the release", StateKind.Todo, Priority.None)
            )
        ),
        IssueSection("In Progress", listOf(row(198, "Investigate empty states", StateKind.Started, Priority.Urgent)))
    )

    private val list = IssueListState(title = "Engineering", sections = sections, loading = false, directory = names)

    private val segments = listOf(
        InsightSegment("urgent", "Urgent"),
        InsightSegment("high", "High"),
        InsightSegment("medium", "Medium")
    )

    private fun bar(name: String, vararg parts: Int) = InsightBar(
        name,
        name,
        parts.sum().toDouble(),
        parts.sum(),
        parts.mapIndexed { index, value -> InsightPart(segments[index].key, value.toDouble(), value) }
    )

    private val figures = Insights(
        issues = 46,
        value = 46.0,
        bars = listOf(bar("Todo", 2, 9, 11), bar("In Progress", 3, 6, 4), bar("Done", 1, 4, 6)),
        segments = segments,
        unit = TrendUnit.Week,
        trend = listOf(4, 6, 5, 9, 7, 11, 8, 12).mapIndexed { index, made ->
            InsightPeriod(20_000L + 7 * index, made, made - 2 + index % 3)
        }
    )

    @Composable
    private fun Window(look: Look, dark: Boolean, panel: InsightsState) {
        TrackletTheme(dark = dark) {
            CompositionLocalProvider(LocalLook provides look) {
                Screen {
                    Row(Modifier.fillMaxSize()) {
                        Row(Modifier.weight(1f)) { IssueListBody(list, IssueListActions()) }
                        InsightsContent(panel, InsightsActions())
                    }
                }
            }
        }
    }

    private val breakdown = InsightsState(segment = Grouping.Priority, insights = figures, loading = false)

    @Test
    fun breakdown() = screenshot("insights-breakdown-1000", width = 1000, height = 640) {
        Window(Look.Material, false, breakdown)
    }

    @Test
    fun breakdownDark() = screenshot("insights-breakdown-dark-1000", width = 1000, height = 640) {
        Window(Look.Desktop, true, breakdown)
    }

    @Test
    fun trend() = screenshot("insights-trend-1000", width = 1000, height = 640) {
        Window(Look.Material, false, breakdown.copy(tab = InsightsTab.Trend))
    }

    @Test
    fun durations() = screenshot("insights-lead-time-1000", width = 1000, height = 640) {
        val days = figures.copy(
            value = 3.5,
            bars = figures.bars.mapIndexed { index, bar -> bar.copy(value = 2.0 + index * 1.5, parts = emptyList()) },
            segments = emptyList()
        )
        Window(Look.Material, false, InsightsState(measure = InsightMeasure.LeadTime, insights = days, loading = false))
    }

    @Test
    fun failing() = screenshot("insights-failure-1000", width = 1000, height = 400) {
        Window(Look.Material, false, InsightsState(loading = false, failure = Failure.Unreachable))
    }
}
