/** Cycles on a wide window: the list of them, and a page with the scope chart, stats and issues. */
package app.tavren.tracklet.feature.issues.cycles

import androidx.compose.foundation.Canvas
import androidx.compose.foundation.background
import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.BoxWithConstraints
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.ColumnScope
import androidx.compose.foundation.layout.FlowRow
import androidx.compose.foundation.layout.PaddingValues
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.lazy.items
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.foundation.verticalScroll
import androidx.compose.material3.Icon
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.saveable.rememberSaveable
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.Path
import androidx.compose.ui.graphics.PathEffect
import androidx.compose.ui.graphics.drawscope.Stroke
import androidx.compose.ui.graphics.vector.ImageVector
import androidx.compose.ui.platform.LocalDensity
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.heading
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.dp
import androidx.lifecycle.compose.collectAsStateWithLifecycle
import app.tavren.tracklet.designsystem.Chip
import app.tavren.tracklet.designsystem.LaptopRefresh
import app.tavren.tracklet.designsystem.ListBand
import app.tavren.tracklet.designsystem.ListLine
import app.tavren.tracklet.designsystem.Loading
import app.tavren.tracklet.designsystem.LocalLook
import app.tavren.tracklet.designsystem.Look
import app.tavren.tracklet.designsystem.Meter
import app.tavren.tracklet.designsystem.ModalCard
import app.tavren.tracklet.designsystem.Notice
import app.tavren.tracklet.designsystem.OnBack
import app.tavren.tracklet.designsystem.PageHeader
import app.tavren.tracklet.designsystem.Refreshable
import app.tavren.tracklet.designsystem.Screen
import app.tavren.tracklet.designsystem.ScreenAction
import app.tavren.tracklet.designsystem.ScreenActions
import app.tavren.tracklet.designsystem.ScreenHeader
import app.tavren.tracklet.designsystem.Space
import app.tavren.tracklet.designsystem.Tracklet
import app.tavren.tracklet.designsystem.WordButton
import app.tavren.tracklet.designsystem.bottomClearance
import app.tavren.tracklet.designsystem.generated.TrackletIcons
import app.tavren.tracklet.designsystem.readingColumn
import app.tavren.tracklet.feature.issues.Narrow
import app.tavren.tracklet.feature.issues.list.InsightsViewModel
import app.tavren.tracklet.feature.issues.list.IssueListActions
import app.tavren.tracklet.feature.issues.list.IssueListBody
import app.tavren.tracklet.feature.issues.list.IssueListOverlay
import app.tavren.tracklet.feature.issues.list.IssueListViewModel
import app.tavren.tracklet.feature.issues.list.ListInput
import app.tavren.tracklet.feature.issues.list.ListSubject
import app.tavren.tracklet.feature.issues.list.actions
import app.tavren.tracklet.model.CycleEdit
import app.tavren.tracklet.model.CycleSummary
import app.tavren.tracklet.model.Issue
import app.tavren.tracklet.model.IssueQuery
import app.tavren.tracklet.model.NewCycle
import app.tavren.tracklet.model.TrendUnit
import app.tavren.tracklet.presentation.CyclePhase
import app.tavren.tracklet.presentation.ScopeSeries
import app.tavren.tracklet.presentation.SharedWords
import app.tavren.tracklet.presentation.daysLeft
import app.tavren.tracklet.presentation.formatDay
import app.tavren.tracklet.presentation.message
import app.tavren.tracklet.presentation.percentDone
import app.tavren.tracklet.presentation.phase
import app.tavren.tracklet.presentation.progressSeries
import app.tavren.tracklet.presentation.scopeSeries
import app.tavren.tracklet.presentation.timing
import org.koin.compose.viewmodel.koinViewModel
import org.koin.core.parameter.parametersOf

/** What the cycles' screens ask of their model. */
internal data class CyclesActions(
    val show: (String?) -> Unit = {},
    val refresh: () -> Unit = {},
    val start: (String) -> Unit = {},
    val rollOver: (String) -> Unit = {},
    val adding: (Boolean) -> Unit = {},
    val add: (String) -> Unit = {},
    val create: (NewCycle) -> Unit = {},
    val edit: (String, CycleEdit) -> Unit = { _, _ -> },
    val forming: () -> Unit = {}
)

/** The cycles of the teams the person is in. */
@Composable
fun CyclesScreen(onOpen: (id: String) -> Unit, onCompose: () -> Unit, model: CyclesViewModel = koinViewModel()) {
    val state by model.state.collectAsStateWithLifecycle()
    val actions = remember(model) {
        CyclesActions(
            model::show,
            model::refresh,
            model::start,
            model::rollOver,
            model::adding,
            model::add,
            model::create,
            model::edit,
            model::forming
        )
    }
    val cycle = state.opened
    CyclesContent(
        state,
        actions,
        scope = { ScopeCard(it, state.today) },
        issues = { if (cycle != null) CycleIssues(cycle.id, onOpen, onCompose) }
    )
}

/** The issues of a cycle, as any list of issues is shown. */
@Composable
private fun CycleIssues(id: String, onOpen: (String) -> Unit, onCompose: () -> Unit) {
    val model: IssueListViewModel = koinViewModel(key = "cycle-issues-$id") { parametersOf(ListSubject.Cycle(id)) }
    val state by model.state.collectAsStateWithLifecycle()
    val actions: IssueListActions = remember(model) { model.actions(onOpen, onCompose) }
    ListInput(actions) {
        IssueListBody(state, actions)
        IssueListOverlay(state, actions)
    }
}

/** `scope` is the open cycle's chart and `issues` its list of issues. */
@Composable
internal fun CyclesContent(
    state: CyclesState,
    actions: CyclesActions,
    scope: @Composable (CycleSummary) -> Unit = {},
    issues: @Composable () -> Unit = {}
) {
    val cycle = state.opened
    Screen {
        if (cycle != null) OnBack { actions.show(null) }
        Column(Modifier.fillMaxSize()) {
            if (cycle == null) CycleList(state, actions) else CyclePage(state, cycle, actions, scope, issues)
        }
    }
    state.addable?.let { found ->
        ModalCard(SharedWords.cyclesAddIssues, { actions.adding(false) }, width = 520.dp, height = 480.dp) {
            Row(
                Modifier.fillMaxWidth().padding(start = Space.lg, end = Space.sm, top = Space.sm),
                verticalAlignment = Alignment.CenterVertically
            ) {
                Text(
                    SharedWords.cyclesAddIssues,
                    Modifier.weight(1f).semantics { heading() },
                    style = Tracklet.type.bodyStrong,
                    color = Tracklet.colors.text
                )
                WordButton(SharedWords.viewClose, { actions.adding(false) }, quiet = true)
            }
            Addable(found, actions.add)
        }
    }
}

/** Under this, either way, the figures of a cycle would leave its issues nowhere to be. */
private val LOW_SIDE = 600.dp

@Composable
private fun CycleList(state: CyclesState, actions: CyclesActions) {
    var making by rememberSaveable { mutableStateOf(false) }
    ScreenHeader(SharedWords.navCycles, TrackletIcons.Cycle) {
        if (state.teams.isNotEmpty() && !state.loading) {
            ScreenActions(
                primary = ScreenAction(SharedWords.cyclesNew, {
                    actions.forming()
                    making = true
                }, TrackletIcons.Plus),
                menu = listOf(ScreenAction(SharedWords.cyclesRefresh, actions.refresh, TrackletIcons.Cycle))
            )
        } else {
            LaptopRefresh(actions.refresh)
        }
    }
    if (making) CycleDialog(state, { making = false }, onCreate = actions.create)
    val failure = state.failure
    when {
        state.sections.isEmpty() && state.loading -> Notice(SharedWords.cyclesLoading, loading = true)

        state.sections.isEmpty() && failure != null -> Notice(failure.message()) {
            WordButton(SharedWords.cyclesRetry, actions.refresh)
        }

        state.sections.isEmpty() -> Notice(SharedWords.cyclesNone)

        else -> Refreshable(false, actions.refresh, Modifier.fillMaxSize()) {
            val table = LocalLook.current == Look.Desktop
            LazyColumn(Modifier.fillMaxSize(), contentPadding = PaddingValues(bottom = bottomClearance())) {
                state.sections.forEach { section ->
                    item(key = "head-${section.phase}") {
                        if (table) {
                            ListBand(section.phase.title, section.cycles.size)
                        } else {
                            Row(
                                Modifier.fillMaxWidth().padding(horizontal = Space.screen, vertical = Space.sm),
                                horizontalArrangement = Arrangement.spacedBy(Space.sm),
                                verticalAlignment = Alignment.CenterVertically
                            ) {
                                Text(
                                    section.phase.title,
                                    Modifier.semantics { heading() },
                                    style = Tracklet.type.secondary,
                                    color = Tracklet.colors.textSecondary
                                )
                                Text(
                                    "${section.cycles.size}",
                                    style = Tracklet.type.caption,
                                    color = Tracklet.colors.textTertiary
                                )
                            }
                        }
                    }
                    items(section.cycles, key = { it.id }) { cycle ->
                        CycleRowView(state, cycle) { actions.show(cycle.id) }
                    }
                }
            }
        }
    }
}

@Composable
private fun CycleRowView(state: CyclesState, cycle: CycleSummary, onClick: () -> Unit) {
    val phase = cycle.phase(state.today)
    val counts = when (phase) {
        CyclePhase.Current ->
            "${SharedWords.cyclesIssues(cycle.progress.total)} · ${SharedWords.cyclesDoneCount(cycle.progress.done)}"

        CyclePhase.Past -> SharedWords.cyclesDoneOf(cycle.progress.done, cycle.progress.total)

        CyclePhase.Upcoming -> if (cycle.progress.total == 0) {
            SharedWords.cyclesEmpty
        } else {
            SharedWords.cyclesIssues(cycle.progress.total)
        }
    }
    val team = state.teams[cycle.teamId].orEmpty()
    if (LocalLook.current == Look.Desktop) {
        ListLine(onClick) {
            Glyph(TrackletIcons.Cycle)
            Text(cycle.title, Modifier.weight(1f), style = Tracklet.type.body, color = Tracklet.colors.text)
            if (state.teams.size > 1) {
                Text(team, style = Tracklet.type.caption, color = Tracklet.colors.textTertiary, maxLines = 1)
            }
            listOf(
                "${formatDay(cycle.startsOn, state.today)} → ${formatDay(cycle.endsOn, state.today)}" to 176.dp,
                counts to 112.dp
            ).forEach { (words, width) ->
                Text(
                    words,
                    Modifier.width(width),
                    style = Tracklet.type.caption,
                    color = Tracklet.colors.textSecondary,
                    maxLines = 1
                )
            }
            Meter(cycle.percentDone() / 100f, Modifier.size(width = 80.dp, height = 6.dp))
            Text(
                "${cycle.percentDone()}%",
                Modifier.width(36.dp),
                style = Tracklet.type.caption,
                color = Tracklet.colors.textSecondary
            )
        }
        return
    }
    val dates = "${formatDay(cycle.startsOn, state.today)} → ${formatDay(cycle.endsOn, state.today)}"
    val line = Modifier
        .fillMaxWidth()
        .clickable(onClick = onClick)
        .padding(horizontal = Space.screen, vertical = Space.md)
        .semantics(mergeDescendants = true) {}
    val facts = @Composable {
        if (state.teams.size > 1) {
            Text(team, style = Tracklet.type.caption, color = Tracklet.colors.textTertiary, maxLines = 1)
        }
        Text(dates, style = Tracklet.type.caption, color = Tracklet.colors.textSecondary)
        Text(
            counts,
            Modifier.padding(start = Space.sm),
            style = Tracklet.type.caption,
            color = Tracklet.colors.textSecondary
        )
        Bar(cycle.percentDone() / 100f, Modifier.padding(start = Space.sm).size(width = 80.dp, height = 6.dp))
    }
    // On a phone's width, or at large text, the figures would leave the name no room: they go under it.
    val large = LocalDensity.current.fontScale > 1.3f
    Narrow { narrow ->
        if (narrow || large) {
            Column(line, verticalArrangement = Arrangement.spacedBy(Space.xs)) {
                Text(cycle.title, style = Tracklet.type.body, color = Tracklet.colors.text)
                FlowRow(
                    horizontalArrangement = Arrangement.spacedBy(Space.md),
                    itemVerticalAlignment = Alignment.CenterVertically
                ) { facts() }
            }
        } else {
            Row(
                line,
                horizontalArrangement = Arrangement.spacedBy(Space.md),
                verticalAlignment = Alignment.CenterVertically
            ) {
                Text(
                    cycle.title,
                    Modifier.weight(1f),
                    style = Tracklet.type.body,
                    color = Tracklet.colors.text,
                    maxLines = 1
                )
                facts()
            }
        }
    }
}

@Composable
private fun Glyph(image: ImageVector) {
    Icon(image, null, Modifier.size(14.dp), tint = Tracklet.colors.textSecondary)
}

@Composable
private fun Bar(fraction: Float, modifier: Modifier) {
    Box(modifier.clip(CircleShape).background(Tracklet.colors.controlActive)) {
        Box(Modifier.fillMaxWidth(fraction.coerceIn(0f, 1f)).fillMaxSize().background(Tracklet.colors.accent))
    }
}

@Composable
private fun ColumnScope.CyclePage(
    state: CyclesState,
    cycle: CycleSummary,
    actions: CyclesActions,
    scope: @Composable (CycleSummary) -> Unit,
    issues: @Composable () -> Unit
) {
    val phase = cycle.phase(state.today)
    var editing by rememberSaveable(cycle.id) { mutableStateOf(false) }
    if (editing) CycleDialog(state, { editing = false }, cycle, onEdit = actions.edit)
    val menu = listOfNotNull(
        ScreenAction(SharedWords.cyclesAddIssues, { actions.adding(true) }, TrackletIcons.Plus),
        ScreenAction(SharedWords.cyclesEdit, {
            actions.forming()
            editing = true
        }, TrackletIcons.Compose),
        ScreenAction(SharedWords.cyclesStartNow, { actions.start(cycle.id) }, TrackletIcons.Clock).takeIf {
            phase == CyclePhase.Upcoming && !state.busy
        },
        ScreenAction(SharedWords.cyclesRollOver, { actions.rollOver(cycle.id) }, TrackletIcons.Cycle).takeIf {
            phase != CyclePhase.Upcoming && cycle.progress.done < cycle.progress.total && !state.busy
        },
        ScreenAction(SharedWords.cyclesRefresh, actions.refresh, TrackletIcons.Cycle)
    )
    PageHeader(cycle.title, { actions.show(null) }, TrackletIcons.Cycle) {
        ScreenActions(
            primary = ScreenAction(SharedWords.cyclesAddIssues, {
                actions.adding(true)
            }, TrackletIcons.Plus),
            menu = menu
        )
    }
    val figures = @Composable {
        Column(
            Modifier.fillMaxWidth().readingColumn().padding(horizontal = Space.screen),
            verticalArrangement = Arrangement.spacedBy(Space.md)
        ) {
            FlowRow(
                horizontalArrangement = Arrangement.spacedBy(Space.sm),
                verticalArrangement = Arrangement.spacedBy(Space.sm)
            ) {
                Chip(
                    SharedWords.cyclesDates,
                    null,
                    "${formatDay(cycle.startsOn, state.today)} → ${formatDay(cycle.endsOn, state.today)}",
                    leading = { Glyph(TrackletIcons.Calendar) }
                )
                Chip(SharedWords.cyclesWhen, null, cycle.timing(state.today))
                state.teams[cycle.teamId]?.takeIf {
                    state.teams.size > 1
                }?.let { Chip(SharedWords.cyclesTeam, null, it) }
            }
            if (cycle.description.isNotBlank()) {
                Text(cycle.description, style = Tracklet.type.secondary, color = Tracklet.colors.textSecondary)
            }
            Stats(cycle, state.today)
            scope(cycle)
        }
    }
    val list = Modifier.fillMaxWidth().readingColumn().padding(top = Space.sm)
    // On a phone, upright or on its side, the figures scroll away to leave the issues the whole height.
    BoxWithConstraints(Modifier.weight(1f).fillMaxWidth()) {
        val whole = maxHeight
        if (maxWidth < LOW_SIDE || whole < LOW_SIDE) {
            Column(Modifier.fillMaxSize().verticalScroll(rememberScrollState())) {
                figures()
                Box(list.height(whole)) { issues() }
            }
        } else {
            Column(Modifier.fillMaxSize()) {
                figures()
                Box(list.weight(1f)) { issues() }
            }
        }
    }
}

@Composable
private fun Stats(cycle: CycleSummary, today: Long) {
    val left = cycle.daysLeft(today)
    val figures = listOf(
        Triple(SharedWords.cyclesScope, "${cycle.progress.total}", SharedWords.cyclesPoints(cycle.points.total)),
        Triple(
            SharedWords.cyclesStarted,
            "${cycle.started}",
            SharedWords.cyclesOfScope(percentOf(cycle.started, cycle.progress.total))
        ),
        Triple(SharedWords.cyclesDone, "${cycle.progress.done}", SharedWords.cyclesOfScope(cycle.percentDone())),
        Triple(
            SharedWords.cyclesRemaining,
            "${cycle.progress.total - cycle.progress.done}",
            if (left > 0) {
                SharedWords.cyclesDaysLeft(left.toInt())
            } else {
                SharedWords.cyclesPoints(cycle.points.total - cycle.points.done)
            }
        )
    )
    // Four across leave a phone, or large text, too little room for a word, let alone its line.
    val large = LocalDensity.current.fontScale > 1.3f
    Narrow { narrow ->
        Column(verticalArrangement = Arrangement.spacedBy(Space.md)) {
            figures.chunked(if (narrow || large) 2 else figures.size).forEach { row ->
                Row(Modifier.fillMaxWidth(), horizontalArrangement = Arrangement.spacedBy(Space.md)) {
                    row.forEach { (name, value, note) -> Stat(name, value, note, Modifier.weight(1f)) }
                }
            }
        }
    }
}

private fun percentOf(part: Int, whole: Int) = if (whole == 0) 0 else part * 100 / whole

@Composable
private fun Stat(name: String, value: String, note: String, modifier: Modifier) {
    Column(
        modifier
            .clip(RoundedCornerShape(Space.md))
            .background(Tracklet.colors.card)
            .padding(Space.md)
            .semantics(mergeDescendants = true) { contentDescription = "$name $value, $note" },
        verticalArrangement = Arrangement.spacedBy(2.dp)
    ) {
        Text(name, style = Tracklet.type.caption, color = Tracklet.colors.textTertiary)
        Text(value, style = Tracklet.type.title, color = Tracklet.colors.text)
        Text(note, style = Tracklet.type.caption, color = Tracklet.colors.textSecondary)
    }
}

/** The scope chart: how the issues in the cycle grew and how many were finished, day by day. */
@Composable
private fun ScopeCard(
    cycle: CycleSummary,
    today: Long,
    model: InsightsViewModel = koinViewModel(key = "cycle-trend"),
    course: CycleCourseViewModel = koinViewModel()
) {
    val days by course.state.collectAsStateWithLifecycle()
    // Only a laptop's chart has the line of what was started.
    val desktop = LocalLook.current == Look.Desktop
    LaunchedEffect(cycle.id, desktop) { if (desktop) course.about(cycle.id) }
    val figures by model.state.collectAsStateWithLifecycle()
    LaunchedEffect(cycle.id) { model.about(IssueQuery(cycle = cycle.id)) }
    val known = if (desktop) progressSeries(cycle, days, today) else null
    val series = known ?: figures.insights?.let { scopeSeries(cycle, it.trend, it.unit, today) }
    val unit = if (known != null) TrendUnit.Day else figures.insights?.unit ?: TrendUnit.Day
    val failed = series == null && !figures.loading && figures.failure != null
    ScopeChart(cycle, series, today, unit, retry = if (failed) model::refresh else null)
}

@Composable
internal fun ScopeChart(
    cycle: CycleSummary,
    series: ScopeSeries?,
    today: Long,
    unit: TrendUnit,
    retry: (() -> Unit)? = null
) {
    val scopeColour = Tracklet.colors.textTertiary
    val doneColour = Tracklet.colors.accent
    val startedColour = Tracklet.colors.warn
    val guide = Tracklet.colors.borderSubtle
    val markColour = Tracklet.colors.textQuaternary
    Column(
        Modifier
            .fillMaxWidth()
            .clip(RoundedCornerShape(Space.md))
            .background(Tracklet.colors.card)
            .padding(Space.md),
        verticalArrangement = Arrangement.spacedBy(Space.sm)
    ) {
        Text(SharedWords.cyclesScope, style = Tracklet.type.bodyStrong, color = Tracklet.colors.text)
        if (series == null && retry != null) {
            Column(
                Modifier.fillMaxWidth().height(CHART_HEIGHT),
                verticalArrangement = Arrangement.Center,
                horizontalAlignment = Alignment.CenterHorizontally
            ) {
                Text(SharedWords.cyclesChartFailed, style = Tracklet.type.body, color = Tracklet.colors.textSecondary)
                WordButton(SharedWords.cyclesRetry, retry)
            }
        } else if (series == null) {
            Box(Modifier.fillMaxWidth().height(CHART_HEIGHT), contentAlignment = Alignment.Center) {
                Loading(SharedWords.cyclesChartLoading)
            }
        } else {
            val most = (series.scope.maxOrNull() ?: 1).coerceAtLeast(1)
            // A laptop's chart also has an axis, the pace that would finish on time, and today's name.
            val desktop = LocalLook.current == Look.Desktop
            Row(horizontalArrangement = Arrangement.spacedBy(Space.sm)) {
                if (desktop) {
                    Column(Modifier.height(CHART_HEIGHT), verticalArrangement = Arrangement.SpaceBetween) {
                        listOf(most, most / 2, 0).forEach {
                            Text("$it", style = Tracklet.type.caption, color = Tracklet.colors.textTertiary)
                        }
                    }
                }
                Canvas(
                    Modifier
                        .weight(1f)
                        .height(CHART_HEIGHT)
                        .semantics { contentDescription = SharedWords.cyclesChart(cycle.title) }
                ) {
                    val days = series.scope.size
                    val step = size.width / (days - 1).coerceAtLeast(1)
                    fun y(value: Int) = size.height - size.height * value / most
                    listOf(0f, 0.5f, 1f).forEach {
                        drawLine(guide, Offset(0f, size.height * it), Offset(size.width, size.height * it), 1.dp.toPx())
                    }
                    // The scope steps up as issues join; the finished issues climb day by day.
                    val scope = Path()
                    series.scope.forEachIndexed { index, value ->
                        val x = step * index
                        if (index == 0) {
                            scope.moveTo(x, y(value))
                        } else {
                            scope.lineTo(x, y(series.scope[index - 1]))
                            scope.lineTo(x, y(value))
                        }
                    }
                    drawPath(scope, scopeColour, style = Stroke(2.dp.toPx()))
                    if (desktop && series.started.isNotEmpty()) {
                        val started = Path()
                        series.started.forEachIndexed { index, value ->
                            if (index == 0) started.moveTo(0f, y(value)) else started.lineTo(step * index, y(value))
                        }
                        drawPath(started, startedColour, style = Stroke(2.dp.toPx()))
                    }
                    val done = Path()
                    series.completed.forEachIndexed { index, value ->
                        if (index == 0) done.moveTo(0f, y(value)) else done.lineTo(step * index, y(value))
                    }
                    drawPath(done, doneColour, style = Stroke(2.dp.toPx()))
                    if (desktop) {
                        drawLine(
                            markColour,
                            Offset(0f, size.height),
                            Offset(size.width, y(series.scope.lastOrNull() ?: 0)),
                            1.dp.toPx(),
                            pathEffect = PathEffect.dashPathEffect(floatArrayOf(4f, 6f))
                        )
                    }
                    series.today?.let {
                        drawLine(
                            markColour,
                            Offset(step * it, 0f),
                            Offset(step * it, size.height),
                            1.dp.toPx(),
                            pathEffect = PathEffect.dashPathEffect(floatArrayOf(8f, 8f))
                        )
                    }
                }
            }
            Row(Modifier.fillMaxWidth(), horizontalArrangement = Arrangement.SpaceBetween) {
                Text(
                    formatDay(cycle.startsOn, today),
                    style = Tracklet.type.caption,
                    color = Tracklet.colors.textTertiary
                )
                Text(
                    formatDay(cycle.endsOn, today),
                    style = Tracklet.type.caption,
                    color = Tracklet.colors.textTertiary
                )
            }
            Row(horizontalArrangement = Arrangement.spacedBy(Space.lg)) {
                Key(SharedWords.cyclesScope, scopeColour)
                if (desktop && series.started.isNotEmpty()) Key(SharedWords.cyclesStarted, startedColour)
                Key(SharedWords.cyclesDone, doneColour)
                if (desktop) {
                    Key(SharedWords.cyclesIdeal, markColour)
                    if (series.today != null) {
                        Text(
                            SharedWords.cyclesToday(formatDay(today, today)),
                            style = Tracklet.type.caption,
                            color = Tracklet.colors.textSecondary
                        )
                    }
                }
                if (unit != TrendUnit.Day) {
                    Text(
                        if (unit == TrendUnit.Week) SharedWords.cyclesByWeek else SharedWords.cyclesByMonth,
                        style = Tracklet.type.caption,
                        color = Tracklet.colors.textTertiary
                    )
                }
            }
        }
    }
}

private val CHART_HEIGHT = 140.dp

@Composable
private fun Key(name: String, colour: Color) {
    Row(verticalAlignment = Alignment.CenterVertically, horizontalArrangement = Arrangement.spacedBy(Space.sm)) {
        Box(Modifier.size(8.dp).background(colour, CircleShape))
        Text(name, style = Tracklet.type.caption, color = Tracklet.colors.textSecondary)
    }
}

@Composable
private fun Addable(found: List<Issue>, onAdd: (String) -> Unit) {
    if (found.isEmpty()) {
        Notice(SharedWords.cyclesAllPlanned, modifier = Modifier.fillMaxWidth())
        return
    }
    LazyColumn(Modifier.fillMaxSize(), contentPadding = PaddingValues(bottom = bottomClearance())) {
        items(found, key = { it.id }) { issue ->
            Row(
                Modifier
                    .fillMaxWidth()
                    .clickable { onAdd(issue.id) }
                    .padding(horizontal = Space.lg, vertical = Space.md),
                horizontalArrangement = Arrangement.spacedBy(Space.md),
                verticalAlignment = Alignment.CenterVertically
            ) {
                Text(issue.identifier, style = Tracklet.type.caption, color = Tracklet.colors.textTertiary)
                Text(
                    issue.title,
                    Modifier.weight(1f),
                    style = Tracklet.type.secondary,
                    color = Tracklet.colors.text,
                    maxLines = 2,
                    overflow = TextOverflow.Ellipsis
                )
            }
        }
    }
}
