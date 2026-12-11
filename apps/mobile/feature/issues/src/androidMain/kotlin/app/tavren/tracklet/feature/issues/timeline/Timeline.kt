/** The projects timeline on a wide window: bars on a calendar, and a rail with the chosen project. */
package app.tavren.tracklet.feature.issues.timeline

import android.view.PointerIcon as AndroidPointerIcon
import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.clickable
import androidx.compose.foundation.gestures.detectDragGestures
import androidx.compose.foundation.gestures.detectTapGestures
import androidx.compose.foundation.horizontalScroll
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxHeight
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.offset
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.foundation.verticalScroll
import androidx.compose.material3.ExperimentalMaterial3Api
import androidx.compose.material3.PlainTooltip
import androidx.compose.material3.Text
import androidx.compose.material3.TooltipAnchorPosition
import androidx.compose.material3.TooltipBox
import androidx.compose.material3.TooltipDefaults
import androidx.compose.material3.rememberTooltipState
import androidx.compose.runtime.Composable
import androidx.compose.runtime.CompositionLocalProvider
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.compositionLocalOf
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableFloatStateOf
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.draw.drawBehind
import androidx.compose.ui.draw.rotate
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.geometry.Size
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.input.pointer.PointerIcon
import androidx.compose.ui.input.pointer.pointerHoverIcon
import androidx.compose.ui.input.pointer.pointerInput
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.platform.LocalDensity
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.Dp
import androidx.compose.ui.unit.IntOffset
import androidx.compose.ui.unit.dp
import androidx.lifecycle.compose.collectAsStateWithLifecycle
import app.tavren.tracklet.designsystem.Avatar
import app.tavren.tracklet.designsystem.CapsuleChoice
import app.tavren.tracklet.designsystem.LocalLook
import app.tavren.tracklet.designsystem.Look
import app.tavren.tracklet.designsystem.Notice
import app.tavren.tracklet.designsystem.OnBack
import app.tavren.tracklet.designsystem.PrimaryButton
import app.tavren.tracklet.designsystem.Screen
import app.tavren.tracklet.designsystem.ScreenHeader
import app.tavren.tracklet.designsystem.Space
import app.tavren.tracklet.designsystem.Tracklet
import app.tavren.tracklet.designsystem.WordButton
import app.tavren.tracklet.designsystem.bottomClearance
import app.tavren.tracklet.designsystem.colorOf
import app.tavren.tracklet.designsystem.generated.TrackletIcons
import app.tavren.tracklet.feature.issues.Narrow
import app.tavren.tracklet.feature.issues.PHONE_WIDTH
import app.tavren.tracklet.model.Directory
import app.tavren.tracklet.model.Favorite
import app.tavren.tracklet.model.FavoriteKind
import app.tavren.tracklet.model.Health
import app.tavren.tracklet.model.Milestone
import app.tavren.tracklet.model.ProjectInfo
import app.tavren.tracklet.presentation.DragMode
import app.tavren.tracklet.presentation.SharedWords
import app.tavren.tracklet.presentation.TimelineZoom
import app.tavren.tracklet.presentation.draggedDates
import app.tavren.tracklet.presentation.duration
import app.tavren.tracklet.presentation.formatDay
import app.tavren.tracklet.presentation.label
import app.tavren.tracklet.presentation.message
import app.tavren.tracklet.presentation.monthMarks
import app.tavren.tracklet.presentation.snapDays
import org.koin.compose.viewmodel.koinViewModel

private val NAMES_WIDTH = 220.dp
private val NARROW_NAMES_WIDTH = 156.dp
private val NARROW_TODAY_LEAD = 64.dp
private val MARKER = 12.dp
private val ROW_HEIGHT = 44.dp
private val AXIS_HEIGHT = 40.dp
private val BAR_HEIGHT = 26.dp
private val HANDLE_WIDTH = 10.dp
private val RAIL_WIDTH = 300.dp

/** A line's height: on a phone it grows with the text, so that a name keeps its two lines. */
private val LocalRowHeight = compositionLocalOf { ROW_HEIGHT }

@Composable
private fun rowHeight(): Dp = LocalRowHeight.current

/** What the timeline asks of its model. */
internal data class TimelineActions(
    val zoom: (TimelineZoom) -> Unit = {},
    val select: (String?) -> Unit = {},
    val setDates: (String, Long, Long) -> Unit = { _, _, _ -> },
    val open: (Favorite) -> Unit = {},
    val refresh: () -> Unit = {}
)

/** The projects of the workspace on a calendar. */
@Composable
fun TimelineScreen(
    onOpen: (Favorite) -> Unit,
    bar: @Composable () -> Unit = {},
    model: TimelineViewModel = koinViewModel()
) {
    val state by model.state.collectAsStateWithLifecycle()
    val actions = remember(model, onOpen) {
        TimelineActions(model::zoom, model::select, model::setDates, onOpen, model::refresh)
    }
    TimelineContent(state, actions, bar)
}

/** A line of the timeline: a heading, a project with dates or one without. */
private sealed interface Line {
    data class Heading(val words: String) : Line

    data class Dated(val project: ProjectInfo) : Line

    data class Unscheduled(val project: ProjectInfo) : Line
}

private fun TimelineState.lines(): List<Line> = rows.dated.map { Line.Dated(it) } +
    listOfNotNull(Line.Heading(SharedWords.timelineNoDates).takeIf { rows.undated.isNotEmpty() }) +
    rows.undated.map { Line.Unscheduled(it) }

@Composable
internal fun TimelineContent(state: TimelineState, actions: TimelineActions, bar: @Composable () -> Unit = {}) {
    Screen {
        Narrow(Modifier.fillMaxSize()) { narrow ->
            // A chosen project's panel takes its width from the title's line.
            val slim = state.project != null && maxWidth - RAIL_WIDTH < PHONE_WIDTH
            // A phone has room for one: the calendar, or what is known of the chosen project.
            val covered = narrow && state.project != null
            if (covered) OnBack { actions.select(null) }
            Row(Modifier.fillMaxSize()) {
                if (!covered) {
                    Column(Modifier.weight(1f).fillMaxHeight()) {
                        // On a phone, beside the panel or at large text, zoom would crowd out the title.
                        val below = narrow || slim || LocalDensity.current.fontScale > 1.3f
                        val zooms = @Composable {
                            CapsuleChoice(TimelineZoom.entries.map { it to it.label }, state.zoom, actions.zoom)
                        }
                        ScreenHeader(SharedWords.navTimeline, TrackletIcons.Calendar) { if (!below) zooms() }
                        if (below) Box(Modifier.padding(horizontal = Space.screen)) { zooms() }
                        bar()
                        val failure = state.failure
                        when {
                            state.loading -> Notice(SharedWords.timelineLoading, loading = true)

                            failure != null -> Notice(failure.message()) {
                                WordButton(SharedWords.listRetry, actions.refresh)
                            }

                            state.rows.dated.isEmpty() && state.rows.undated.isEmpty() -> Notice(
                                SharedWords.initiativesNoProjects
                            )

                            else -> {
                                val grown = LocalDensity.current.fontScale.coerceIn(1f, 2f)
                                val row = if (narrow) ROW_HEIGHT * grown else ROW_HEIGHT
                                CompositionLocalProvider(LocalRowHeight provides row) {
                                    Calendar(state, actions, narrow)
                                }
                            }
                        }
                    }
                }
                state.project?.let { project ->
                    Rail(project, state, actions, covered)
                }
            }
        }
    }
}

@Composable
private fun Calendar(state: TimelineState, actions: TimelineActions, narrow: Boolean) {
    val zoom = state.zoom
    val span = state.rows.span(state.today)
    val density = LocalDensity.current
    val all = state.lines()
    // A phone draws bars for dated projects only; the others are listed below, with the whole width.
    val lines = if (narrow) all.filterIsInstance<Line.Dated>() else all
    val below = if (narrow) all.filterNot { it is Line.Dated } else emptyList()
    val across = remember(zoom, span) { zoom.pxPerDay.dp * (span.last - span.first + 1).toFloat() }
    val sideways = rememberScrollState()
    LaunchedEffect(zoom, span.first) {
        val today = (state.today - span.first) * zoom.pxPerDay * density.density
        val lead = if (narrow) NARROW_TODAY_LEAD else TODAY_LEAD
        sideways.scrollTo((today - lead.value * density.density).toInt().coerceAtLeast(0))
    }
    val grid = Tracklet.colors.borderStrong
    val now = Tracklet.colors.accent
    Column(Modifier.fillMaxSize().verticalScroll(rememberScrollState()).padding(bottom = bottomClearance())) {
        if (lines.isNotEmpty()) {
            Row(Modifier.fillMaxWidth()) {
                val grown = LocalDensity.current.fontScale.coerceIn(1f, NAMES_GROWTH)
                Column(Modifier.width(if (narrow) NARROW_NAMES_WIDTH * grown else NAMES_WIDTH)) {
                    Box(Modifier.height(AXIS_HEIGHT))
                    lines.forEach { line -> NameCell(line, state, actions, narrow) }
                }
                Box(Modifier.weight(1f).horizontalScroll(sideways)) {
                    Column(
                        Modifier
                            .width(across)
                            .drawBehind {
                                val per = zoom.pxPerDay * density.density
                                monthMarks(span).forEach { mark ->
                                    val x = (mark.day - span.first) * per
                                    drawLine(grid, Offset(x, 0f), Offset(x, size.height), 1f)
                                }
                                val x = (state.today - span.first) * per + per / 2
                                drawLine(now, Offset(x, 0f), Offset(x, size.height), 2f * density.density)
                            }
                    ) {
                        Axis(span, zoom, state.today)
                        lines.forEach { line -> Lane(line, span, state, actions) { sideways.value } }
                    }
                }
            }
        }
        below.forEach { line -> NameCell(line, state, actions, narrow, fixed = false) }
    }
}

@Composable
private fun NameCell(
    line: Line,
    state: TimelineState,
    actions: TimelineActions,
    narrow: Boolean,
    fixed: Boolean = true
) {
    when (line) {
        is Line.Heading -> Box(Modifier.fillMaxWidth().height(rowHeight()).padding(horizontal = Space.screen)) {
            Text(
                line.words,
                Modifier.align(Alignment.CenterStart),
                style = Tracklet.type.secondary,
                color = Tracklet.colors.textSecondary
            )
        }

        is Line.Dated -> ProjectName(line.project, state, actions, narrow, fixed)

        is Line.Unscheduled -> ProjectName(line.project, state, actions, narrow, fixed)
    }
}

@Composable
private fun ProjectName(
    project: ProjectInfo,
    state: TimelineState,
    actions: TimelineActions,
    narrow: Boolean,
    fixed: Boolean
) {
    val selected = state.selected
    val lead = state.directory?.person(project.leadId).takeIf { LocalLook.current == Look.Desktop }
    Row(
        Modifier
            .fillMaxWidth()
            .then(if (fixed) Modifier.height(rowHeight()) else Modifier.heightIn(min = rowHeight()))
            .background(if (project.id == selected) Tracklet.colors.controlActive else Tracklet.colors.canvas)
            .clickable { actions.select(project.id) }
            .padding(horizontal = Space.screen, vertical = if (fixed) 0.dp else Space.sm),
        horizontalArrangement = Arrangement.spacedBy(Space.sm),
        verticalAlignment = Alignment.CenterVertically
    ) {
        Box(Modifier.width(10.dp).height(10.dp).clip(CircleShape).background(colorOf(project.color)))
        Text(
            project.name,
            Modifier.weight(1f),
            // A phone's column is slim: a smaller name on up to three lines says which project it is.
            style = if (narrow) Tracklet.type.secondary else Tracklet.type.body,
            color = Tracklet.colors.text,
            maxLines = if (narrow) 3 else 1,
            overflow = TextOverflow.Ellipsis
        )
        if (lead != null) Avatar(lead, size = 20.dp)
    }
}

@Composable
private fun Axis(span: LongRange, zoom: TimelineZoom, today: Long) {
    val per = zoom.pxPerDay.dp
    val desktop = LocalLook.current == Look.Desktop
    // A laptop has the months above, then each Monday's date and today's tag.
    val months = if (desktop) Alignment.TopStart else Alignment.CenterStart
    Box(Modifier.fillMaxWidth().height(AXIS_HEIGHT)) {
        monthMarks(span).forEach { mark ->
            Text(
                listOfNotNull(mark.name, mark.year?.toString()).joinToString(" "),
                Modifier.offset(x = per * (mark.day - span.first).toFloat() + Space.sm).align(months),
                style = Tracklet.type.caption,
                color = Tracklet.colors.textSecondary,
                maxLines = 1
            )
        }
        // Weeks closer than this would write over each other.
        if (desktop && per * 7f >= 24.dp) {
            span.filter { (it + THURSDAY) % 7 == 0L }.forEach { monday ->
                Text(
                    formatDay(monday, monday).substringAfter(' '),
                    Modifier.offset(x = per * (monday - span.first).toFloat() + 2.dp).align(Alignment.BottomStart),
                    style = Tracklet.type.caption,
                    color = Tracklet.colors.textTertiary,
                    maxLines = 1
                )
            }
        }
        if (desktop) {
            Text(
                SharedWords.timelineToday,
                Modifier
                    .offset(x = per * (today - span.first).toFloat())
                    .align(Alignment.BottomStart)
                    .background(Tracklet.colors.accent, RoundedCornerShape(4.dp))
                    .padding(horizontal = 4.dp),
                style = Tracklet.type.caption,
                color = Tracklet.colors.accentFg,
                maxLines = 1
            )
        }
    }
}

@Composable
private fun Lane(line: Line, span: LongRange, state: TimelineState, actions: TimelineActions, scrolled: () -> Int) {
    Box(Modifier.fillMaxWidth().height(rowHeight())) {
        when (line) {
            is Line.Dated -> Bar(line.project, span, state, actions, scrolled)

            is Line.Unscheduled -> Text(
                SharedWords.timelineNotScheduled,
                Modifier.align(Alignment.CenterStart).padding(start = Space.screen),
                style = Tracklet.type.caption,
                color = Tracklet.colors.textTertiary
            )

            is Line.Heading -> Unit
        }
        val project = (line as? Line.Dated)?.project
        if (project != null && LocalLook.current == Look.Desktop) {
            state.milestones.filter { it.projectId == project.id }.forEach { milestone ->
                val day = milestone.targetOn
                if (day != null && day in span) Marker(milestone, day, span, state)
            }
        }
    }
}

/**
 * A milestone on its project's line, centred on its day and low enough to leave the bar's dates
 * readable; resting the pointer on it names it.
 */
@OptIn(ExperimentalMaterial3Api::class)
@Composable
private fun Marker(milestone: Milestone, day: Long, span: LongRange, state: TimelineState) {
    val per = state.zoom.pxPerDay.dp
    val words = "${milestone.name} · ${formatDay(day, state.today)}"
    val ink = Tracklet.colors.text
    val paper = Tracklet.colors.canvas
    Box(
        Modifier.offset(x = per * (day - span.first).toFloat() + (per - MARKER) / 2, y = rowHeight() - MARKER)
    ) {
        TooltipBox(
            positionProvider = TooltipDefaults.rememberTooltipPositionProvider(TooltipAnchorPosition.Above),
            tooltip = { PlainTooltip { Text(words, style = Tracklet.type.caption) } },
            state = rememberTooltipState()
        ) {
            Box(
                Modifier
                    .size(MARKER)
                    .rotate(45f)
                    .padding(2.dp)
                    .background(if (milestone.completed) ink else paper)
                    .border(1.5.dp, ink)
                    .semantics { contentDescription = SharedWords.timelineMilestone(words) }
            )
        }
    }
}

/** A project's bar: pressed to choose it, dragged to move it, and its ends dragged to resize it. */
@Composable
private fun Bar(
    project: ProjectInfo,
    span: LongRange,
    state: TimelineState,
    actions: TimelineActions,
    scrolled: () -> Int
) {
    val start = project.startOn ?: return
    val target = project.targetOn ?: return
    val zoom = state.zoom
    val density = LocalDensity.current.density
    var mode by remember { mutableStateOf<DragMode?>(null) }
    var travelled by remember { mutableFloatStateOf(0f) }
    // What was last let go, until the server's answer brings the same dates.
    var settled by remember(start, target) { mutableStateOf<Pair<Long, Long>?>(null) }
    val days = mode?.let { snapDays(travelled / zoom.pxPerDay, zoom.snapsToWeeks) } ?: 0L
    val (from, to) = mode?.let { draggedDates(it, start, target, days) } ?: settled ?: (start to target)

    fun drag(how: DragMode) = Modifier.pointerInput(project.id, zoom, start, target) {
        detectDragGestures(
            onDragStart = {
                mode = how
                travelled = 0f
            },
            onDrag = { change, amount ->
                change.consume()
                travelled += amount.x / density
            },
            onDragEnd = {
                val done = mode?.let {
                    draggedDates(it, start, target, snapDays(travelled / zoom.pxPerDay, zoom.snapsToWeeks))
                }
                mode = null
                if (done != null && done != (start to target)) {
                    settled = done
                    actions.setDates(project.id, done.first, done.second)
                }
            },
            onDragCancel = { mode = null }
        )
    }

    val desktop = LocalLook.current == Look.Desktop
    val tint = if (desktop) healthColor(project) else colorOf(project.color)
    val fill = tint.copy(alpha = 0.3f)
    val chosen = project.id == state.selected
    val width = zoom.pxPerDay.dp * (to - from + 1).toFloat()
    Box(
        Modifier
            .offset(x = zoom.pxPerDay.dp * (from - span.first).toFloat(), y = (rowHeight() - BAR_HEIGHT) / 2)
            .width(width)
            .height(BAR_HEIGHT)
            .clip(RoundedCornerShape(Space.sm))
            .background(
                tint.copy(
                    alpha = if (chosen) {
                        0.5f
                    } else if (desktop) {
                        0.18f
                    } else {
                        0.3f
                    }
                )
            )
            .drawBehind {
                // How far along it is, filled from the start.
                if (desktop && project.issues > 0) {
                    drawRect(fill, size = Size(size.width * project.done / project.issues, size.height))
                }
            }
            .pointerInput(project.id) { detectTapGestures(onTap = { actions.select(project.id) }) }
            .then(drag(DragMode.Move))
            .semantics {
                contentDescription = SharedWords.timelineRange(
                    project.name,
                    formatDay(from, state.today),
                    formatDay(to, state.today)
                )
            }
    ) {
        val percent = if (project.issues > 0) "${project.done * 100 / project.issues}%" else null
        val dates = "${formatDay(from, state.today)} – ${formatDay(to, state.today)}"
        Text(
            if (desktop) listOfNotNull(dates, percent).joinToString(" · ") else project.duration(),
            Modifier
                .align(Alignment.CenterStart)
                // The words stay in sight when the bar's start has been scrolled past.
                .offset {
                    val hidden = scrolled() - (zoom.pxPerDay * (from - span.first) * density).toInt()
                    IntOffset(if (desktop) hidden.coerceAtLeast(0) else 0, 0)
                }
                .padding(start = HANDLE_WIDTH + Space.xs),
            style = Tracklet.type.caption,
            color = Tracklet.colors.text,
            maxLines = 1
        )
        Handle(Modifier.align(Alignment.CenterStart), tint, drag(DragMode.ResizeStart))
        Handle(Modifier.align(Alignment.CenterEnd), tint, drag(DragMode.ResizeEnd))
    }
}

@Composable
private fun healthColor(project: ProjectInfo): Color = when (project.health) {
    Health.OnTrack -> Tracklet.colors.ok
    Health.AtRisk -> Tracklet.colors.warn
    Health.OffTrack -> Tracklet.colors.danger
    null -> colorOf(project.color)
}

@Composable
private fun Handle(modifier: Modifier, tint: Color, drag: Modifier) {
    // The pointer says that an end can be dragged sideways.
    val context = LocalContext.current
    val cursor = remember(context) {
        PointerIcon(AndroidPointerIcon.getSystemIcon(context, AndroidPointerIcon.TYPE_HORIZONTAL_DOUBLE_ARROW))
    }
    Box(
        modifier.width(HANDLE_WIDTH).fillMaxHeight().pointerHoverIcon(cursor).then(drag),
        contentAlignment = Alignment.Center
    ) {
        Box(Modifier.width(3.dp).height(12.dp).clip(CircleShape).background(tint))
    }
}

/** What is known of the chosen project, beside the calendar. */
@Composable
private fun Rail(project: ProjectInfo, state: TimelineState, actions: TimelineActions, whole: Boolean) {
    Column(
        Modifier
            .then(if (whole) Modifier.fillMaxWidth() else Modifier.width(RAIL_WIDTH))
            .fillMaxHeight()
            .background(Tracklet.colors.card)
            .verticalScroll(rememberScrollState())
            .padding(start = Space.lg, top = Space.lg, end = Space.lg, bottom = bottomClearance()),
        verticalArrangement = Arrangement.spacedBy(Space.md)
    ) {
        Row(horizontalArrangement = Arrangement.SpaceBetween, verticalAlignment = Alignment.CenterVertically) {
            Text(
                project.name,
                Modifier.weight(1f),
                style = Tracklet.type.bodyStrong,
                color = Tracklet.colors.text
            )
            WordButton(SharedWords.viewClose, { actions.select(null) }, quiet = true)
        }
        if (project.summary.isNotBlank()) {
            Text(project.summary, style = Tracklet.type.secondary, color = Tracklet.colors.textSecondary)
        }
        Fact(SharedWords.propertyStatus, project.status.label())
        Fact(SharedWords.browseHealth, project.health?.label() ?: SharedWords.browseNoUpdate)
        Fact(SharedWords.browseLead, leadName(project, state.directory))
        Fact(
            SharedWords.browseStart,
            project.startOn?.let { formatDay(it, state.today) } ?: SharedWords.initiativesNotSet
        )
        Fact(
            SharedWords.browseTarget,
            project.targetOn?.let { formatDay(it, state.today) } ?: SharedWords.initiativesNotSet
        )
        project.duration().takeIf { it.isNotEmpty() }?.let { Fact(SharedWords.timelineLength, it) }
        Fact(
            SharedWords.navIssues,
            if (project.issues == 0) {
                SharedWords.timelineNoIssues
            } else {
                SharedWords.timelineIssuesDone(project.done, project.issues)
            }
        )
        if (project.issues > 0) Progress(project.done * 1f / project.issues)
        if (project.startOn == null || project.targetOn == null) {
            PrimaryButton(SharedWords.timelineSchedule, {
                actions.setDates(project.id, state.today, state.today + SCHEDULED_DAYS - 1)
            })
        }
        WordButton(SharedWords.timelineOpenProject, {
            actions.open(Favorite(FavoriteKind.Project, project.id, project.name))
        })
    }
}

private fun leadName(project: ProjectInfo, directory: Directory?): String = directory?.person(project.leadId)?.name
    ?: if (project.leadId == null) SharedWords.timelineNoLead else SharedWords.noticeSomeone

@Composable
private fun Fact(name: String, value: String) {
    val label = @Composable { Text(name, style = Tracklet.type.caption, color = Tracklet.colors.textTertiary) }
    val words = @Composable { Text(value, style = Tracklet.type.secondary, color = Tracklet.colors.text) }
    // At large text the label takes its own line, so that none breaks inside a word.
    if (LocalDensity.current.fontScale > 1.3f) {
        Column(Modifier.fillMaxWidth()) {
            label()
            words()
        }
    } else {
        Row(Modifier.fillMaxWidth(), horizontalArrangement = Arrangement.spacedBy(Space.md)) {
            Box(Modifier.width(88.dp)) { label() }
            words()
        }
    }
}

@Composable
private fun Progress(fraction: Float) {
    Box(Modifier.fillMaxWidth().height(6.dp).clip(CircleShape).background(Tracklet.colors.controlActive)) {
        Box(Modifier.fillMaxWidth(fraction.coerceIn(0f, 1f)).fillMaxHeight().background(Tracklet.colors.accent))
    }
}

private val TODAY_LEAD: Dp = 200.dp
private const val NAMES_GROWTH = 1.35f

/** Day 0 was a Thursday, so a Monday is a day whose number plus this divides by seven. */
private const val THURSDAY = 3
private const val SCHEDULED_DAYS = 28L
