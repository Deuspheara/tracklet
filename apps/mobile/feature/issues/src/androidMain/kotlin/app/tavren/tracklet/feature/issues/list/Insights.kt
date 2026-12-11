/** The figures about a list's issues, in a panel beside it where the window is wide. */
package app.tavren.tracklet.feature.issues.list

import androidx.compose.foundation.Canvas
import androidx.compose.foundation.background
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxHeight
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.layout.widthIn
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.foundation.verticalScroll
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.Path
import androidx.compose.ui.graphics.drawscope.Stroke
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.heading
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.dp
import androidx.lifecycle.compose.collectAsStateWithLifecycle
import app.tavren.tracklet.designsystem.CapsuleChoice
import app.tavren.tracklet.designsystem.Loading
import app.tavren.tracklet.designsystem.LocalLook
import app.tavren.tracklet.designsystem.Look
import app.tavren.tracklet.designsystem.Notice
import app.tavren.tracklet.designsystem.Space
import app.tavren.tracklet.designsystem.Tracklet
import app.tavren.tracklet.designsystem.WordButton
import app.tavren.tracklet.model.Grouping
import app.tavren.tracklet.model.INSIGHT_SPLITS
import app.tavren.tracklet.model.InsightBar
import app.tavren.tracklet.model.InsightMeasure
import app.tavren.tracklet.model.InsightPeriod
import app.tavren.tracklet.model.Insights
import app.tavren.tracklet.model.IssueQuery
import app.tavren.tracklet.model.TrendUnit
import app.tavren.tracklet.presentation.SharedWords
import app.tavren.tracklet.presentation.barFractions
import app.tavren.tracklet.presentation.choice
import app.tavren.tracklet.presentation.figure
import app.tavren.tracklet.presentation.label
import app.tavren.tracklet.presentation.message
import app.tavren.tracklet.presentation.periodName
import app.tavren.tracklet.presentation.share
import app.tavren.tracklet.presentation.title
import org.koin.compose.viewmodel.koinViewModel

/** How wide the panel is. */
private val PanelWidth = 360.dp

private val BarHeight = 10.dp
private val TrendHeight = 140.dp

/** What the panel's controls ask of it. */
internal data class InsightsActions(
    val measure: (InsightMeasure) -> Unit = {},
    val splitBy: (Grouping) -> Unit = {},
    val segmentBy: (Grouping?) -> Unit = {},
    val tab: (InsightsTab) -> Unit = {},
    val refresh: () -> Unit = {}
)

/** The figures about the issues `query` lists. */
@Composable
internal fun InsightsPanel(query: IssueQuery, model: InsightsViewModel = koinViewModel()) {
    val state by model.state.collectAsStateWithLifecycle()
    LaunchedEffect(query) { model.about(query) }
    InsightsContent(
        state,
        InsightsActions(model::measure, model::splitBy, model::segmentBy, model::tab, model::refresh)
    )
}

@Composable
internal fun InsightsContent(state: InsightsState, actions: InsightsActions) {
    Column(
        Modifier
            .width(PanelWidth)
            .fillMaxHeight()
            .background(Tracklet.colors.canvas)
            .verticalScroll(rememberScrollState())
            .padding(vertical = Space.md),
        verticalArrangement = Arrangement.spacedBy(Space.md)
    ) {
        Text(
            SharedWords.insightsTitle,
            Modifier.padding(horizontal = Space.lg).semantics { heading() },
            style = Tracklet.type.bodyStrong,
            color = Tracklet.colors.text
        )
        CapsuleChoice(
            InsightsTab.entries.map {
                it to if (it == InsightsTab.Breakdown) SharedWords.insightsBreakdown else SharedWords.insightsTrend
            },
            state.tab,
            actions.tab
        )
        // What was made and completed is always counted.
        if (state.tab == InsightsTab.Breakdown) {
            Labelled(SharedWords.insightsMeasure) {
                CapsuleChoice(InsightMeasure.entries.map { it to it.title() }, state.measure, actions.measure)
            }
            Labelled(SharedWords.insightsSplitBy) {
                CapsuleChoice(INSIGHT_SPLITS.map { it to it.label() }, state.by, actions.splitBy)
            }
            if (!state.measure.duration) {
                val segments = listOf<Grouping?>(null) + INSIGHT_SPLITS.filter { it != state.by }
                Labelled(SharedWords.insightsSegmentBy) {
                    CapsuleChoice(segments.map { it to it.choice() }, state.segment, actions.segmentBy)
                }
            }
        }
        Figures(state, actions)
    }
}

@Composable
private fun Labelled(label: String, content: @Composable () -> Unit) {
    Column {
        Text(
            label,
            Modifier.padding(horizontal = Space.lg),
            style = Tracklet.type.caption,
            color = Tracklet.colors.textTertiary
        )
        content()
    }
}

@Composable
private fun Figures(state: InsightsState, actions: InsightsActions) {
    val insights = state.insights
    val failure = state.failure
    when {
        failure != null -> Notice(failure.message(), modifier = Modifier.fillMaxWidth()) {
            WordButton(SharedWords.listRetry, actions.refresh)
        }

        insights == null -> Box(Modifier.fillMaxWidth().padding(Space.xl), contentAlignment = Alignment.Center) {
            Loading(SharedWords.insightsLoading)
        }

        insights.issues == 0 -> Notice(SharedWords.insightsNothing, modifier = Modifier.fillMaxWidth())

        else -> {
            val headline = if (state.tab == InsightsTab.Trend || state.measure == InsightMeasure.Count) {
                SharedWords.insightsIssues(insights.issues)
            } else {
                "${figure(insights.value, state.measure)} · ${SharedWords.insightsIssues(insights.issues)}"
            }
            Text(
                headline,
                Modifier.padding(horizontal = Space.lg),
                style = Tracklet.type.title,
                color = Tracklet.colors.text
            )
            if (state.tab == InsightsTab.Breakdown) Breakdown(state.measure, insights) else Trend(insights)
        }
    }
}

/** The colour of the nth segment: the series wraps, which a handful of segments never reach. */
@Composable
private fun seriesColour(index: Int): Color {
    val series = listOf(
        Tracklet.colors.accent,
        Tracklet.colors.info,
        Tracklet.colors.ok,
        Tracklet.colors.warn,
        Tracklet.colors.urgent,
        Tracklet.colors.danger
    )
    return series[index % series.size]
}

@Composable
internal fun Breakdown(measure: InsightMeasure, insights: Insights) {
    val fractions = barFractions(insights.bars)
    val total = insights.bars.sumOf { it.issues }
    Column(Modifier.padding(horizontal = Space.lg), verticalArrangement = Arrangement.spacedBy(Space.md)) {
        insights.bars.forEachIndexed { index, bar -> BarRow(measure, bar, fractions[index], insights, total) }
        if (insights.segments.isNotEmpty() && !measure.duration) {
            Legend(insights.segments.map { it.name })
        }
    }
}

@Composable
private fun BarRow(measure: InsightMeasure, bar: InsightBar, fraction: Float, insights: Insights, total: Int) {
    val value = figure(bar.value, measure)
    Column(
        Modifier.semantics(mergeDescendants = true) { contentDescription = "${bar.name}: $value" },
        verticalArrangement = Arrangement.spacedBy(Space.xs)
    ) {
        Row(verticalAlignment = Alignment.CenterVertically) {
            Text(
                bar.name,
                Modifier.weight(1f),
                style = Tracklet.type.secondary,
                color = Tracklet.colors.text,
                maxLines = 1,
                overflow = TextOverflow.Ellipsis
            )
            Text(
                "$value · ${share(bar.issues, total)}",
                style = Tracklet.type.caption,
                color = Tracklet.colors.textSecondary
            )
        }
        Box(
            Modifier
                .fillMaxWidth()
                .height(BarHeight)
                .clip(RoundedCornerShape(BarHeight / 2))
                .background(Tracklet.colors.controlActive)
        ) {
            val parts = bar.parts.filter { it.value > 0 }
            Row(Modifier.fillMaxWidth(fraction).fillMaxHeight()) {
                if (parts.isEmpty()) {
                    Box(Modifier.fillMaxSize().background(Tracklet.colors.accent))
                } else {
                    parts.forEach { part ->
                        val at = insights.segments.indexOfFirst { it.key == part.key }.coerceAtLeast(0)
                        Box(Modifier.weight(part.value.toFloat()).fillMaxHeight().background(seriesColour(at)))
                    }
                }
            }
        }
    }
}

@Composable
private fun Legend(names: List<String>) {
    Column(verticalArrangement = Arrangement.spacedBy(Space.xs)) {
        names.forEachIndexed { index, name ->
            Row(
                verticalAlignment = Alignment.CenterVertically,
                horizontalArrangement = Arrangement.spacedBy(Space.sm)
            ) {
                Box(Modifier.size(8.dp).background(seriesColour(index), CircleShape))
                Text(name, style = Tracklet.type.caption, color = Tracklet.colors.textSecondary, maxLines = 1)
            }
        }
    }
}

/** What the only period of a trend holds, in words. */
private fun oneOnly(only: InsightPeriod, unit: TrendUnit): String {
    val period = periodName(only, unit)
    return when (unit) {
        TrendUnit.Day -> SharedWords.insightsOneDay(period, only.created, only.completed)
        TrendUnit.Week -> SharedWords.insightsOneWeek(period, only.created, only.completed)
        TrendUnit.Month -> SharedWords.insightsOneMonth(period, only.created, only.completed)
    }
}

private fun per(unit: TrendUnit): String = when (unit) {
    TrendUnit.Day -> SharedWords.insightsPerDay
    TrendUnit.Week -> SharedWords.insightsPerWeek
    TrendUnit.Month -> SharedWords.insightsPerMonth
}

@Composable
internal fun Trend(insights: Insights) {
    val created = Tracklet.colors.accent
    val completed = Tracklet.colors.ok
    val grid = Tracklet.colors.borderSubtle
    val periods = insights.trend
    if (periods.isEmpty()) {
        Notice(SharedWords.insightsNoTrend, modifier = Modifier.fillMaxWidth())
        return
    }
    // One period draws no line: say what it holds instead of an empty box.
    if (periods.size == 1 && LocalLook.current == Look.Desktop) {
        val only = periods.first()
        Text(
            oneOnly(only, insights.unit),
            style = Tracklet.type.secondary,
            color = Tracklet.colors.textSecondary
        )
        return
    }
    val most = periods.maxOf { maxOf(it.created, it.completed) }.coerceAtLeast(1)
    Column(Modifier.padding(horizontal = Space.lg), verticalArrangement = Arrangement.spacedBy(Space.sm)) {
        Canvas(
            Modifier
                .fillMaxWidth()
                .height(TrendHeight)
                .semantics {
                    contentDescription = per(insights.unit)
                }
        ) {
            val step = if (periods.size > 1) size.width / (periods.size - 1) else 0f
            fun y(value: Int) = size.height - size.height * value / most
            // Three guides: the top, the middle and the foot.
            listOf(0f, 0.5f, 1f).forEach {
                drawLine(grid, Offset(0f, size.height * it), Offset(size.width, size.height * it), 1.dp.toPx())
            }
            fun line(value: (InsightPeriod) -> Int, colour: Color) {
                val path = Path()
                periods.forEachIndexed { index, period ->
                    val at = Offset(step * index, y(value(period)))
                    if (index == 0) path.moveTo(at.x, at.y) else path.lineTo(at.x, at.y)
                }
                drawPath(path, colour, style = Stroke(2.dp.toPx()))
            }
            line({ it.created }, created)
            line({ it.completed }, completed)
        }
        Row(Modifier.fillMaxWidth(), horizontalArrangement = Arrangement.SpaceBetween) {
            Text(
                periodName(periods.first(), insights.unit),
                style = Tracklet.type.caption,
                color = Tracklet.colors.textTertiary
            )
            Text(
                periodName(periods.last(), insights.unit),
                style = Tracklet.type.caption,
                color = Tracklet.colors.textTertiary
            )
        }
        Row(horizontalArrangement = Arrangement.spacedBy(Space.lg)) {
            Key(SharedWords.insightsCreated, created, periods.sumOf { it.created })
            Key(SharedWords.insightsCompleted, completed, periods.sumOf { it.completed })
        }
    }
}

@Composable
private fun Key(name: String, colour: Color, count: Int) {
    Row(verticalAlignment = Alignment.CenterVertically, horizontalArrangement = Arrangement.spacedBy(Space.sm)) {
        Box(Modifier.size(8.dp).background(colour, CircleShape))
        Text("$name $count", style = Tracklet.type.caption, color = Tracklet.colors.textSecondary)
    }
}

/** The colour a status has everywhere else, from what the server calls it; null for another word. */
@Composable
private fun statusColour(word: String): Color? = when (word.lowercase()) {
    "backlog" -> Tracklet.colors.statusBacklog
    "todo", "unstarted" -> Tracklet.colors.statusTodo
    "in progress", "started" -> Tracklet.colors.statusProgress
    "done", "completed" -> Tracklet.colors.statusDone
    "canceled" -> Tracklet.colors.statusCanceled
    else -> null
}

/** A laptop's chart: a column for each bar, stacked in its segments' colours. */
@Composable
internal fun ColumnChart(measure: InsightMeasure, insights: Insights) {
    val fractions = barFractions(insights.bars)
    Column(verticalArrangement = Arrangement.spacedBy(Space.sm)) {
        Row(
            Modifier.fillMaxWidth().height(TrendHeight),
            horizontalArrangement = Arrangement.spacedBy(Space.md),
            verticalAlignment = Alignment.Bottom
        ) {
            insights.bars.forEachIndexed { index, bar ->
                val value = figure(bar.value, measure)
                Column(
                    Modifier
                        .weight(1f)
                        .fillMaxHeight()
                        .semantics(mergeDescendants = true) { contentDescription = "${bar.name}: $value" },
                    verticalArrangement = Arrangement.Bottom,
                    horizontalAlignment = Alignment.CenterHorizontally
                ) {
                    Text(value, style = Tracklet.type.caption, color = Tracklet.colors.textSecondary)
                    // The share of the height left under the figure.
                    Box(Modifier.weight(1f).widthIn(max = 48.dp).fillMaxWidth(), Alignment.BottomCenter) {
                        Column(
                            Modifier
                                .fillMaxWidth()
                                .fillMaxHeight(fractions[index])
                                .clip(RoundedCornerShape(topStart = 4.dp, topEnd = 4.dp))
                        ) {
                            val parts = bar.parts.filter { it.value > 0 }
                            if (parts.isEmpty()) {
                                val colour = statusColour(bar.name) ?: Tracklet.colors.accent
                                Box(Modifier.fillMaxSize().background(colour))
                            } else {
                                parts.forEach { part ->
                                    val at = insights.segments.indexOfFirst { it.key == part.key }.coerceAtLeast(0)
                                    val name = insights.segments.getOrNull(at)?.name.orEmpty()
                                    val colour = statusColour(name) ?: seriesColour(at)
                                    Box(Modifier.fillMaxWidth().weight(part.value.toFloat()).background(colour))
                                }
                            }
                        }
                    }
                    Text(
                        bar.name,
                        style = Tracklet.type.caption,
                        color = Tracklet.colors.textTertiary,
                        maxLines = 1,
                        overflow = TextOverflow.Ellipsis
                    )
                }
            }
        }
        if (insights.segments.isNotEmpty() && !measure.duration) {
            Row(horizontalArrangement = Arrangement.spacedBy(Space.md)) {
                insights.segments.forEachIndexed { index, segment ->
                    Row(
                        verticalAlignment = Alignment.CenterVertically,
                        horizontalArrangement = Arrangement.spacedBy(Space.xs)
                    ) {
                        val colour = statusColour(segment.name) ?: seriesColour(index)
                        Box(Modifier.size(8.dp).background(colour, CircleShape))
                        Text(segment.name, style = Tracklet.type.caption, color = Tracklet.colors.textSecondary)
                    }
                }
            }
        }
    }
}
