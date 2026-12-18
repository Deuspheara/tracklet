package app.tavren.tracklet.feature.issues.page

import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.FlowRow
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.text.KeyboardActions
import androidx.compose.foundation.text.KeyboardOptions
import androidx.compose.material3.Icon
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.focus.FocusRequester
import androidx.compose.ui.focus.focusRequester
import androidx.compose.ui.focus.onFocusChanged
import androidx.compose.ui.platform.LocalFocusManager
import androidx.compose.ui.semantics.heading
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.text.input.ImeAction
import androidx.compose.ui.text.input.KeyboardCapitalization
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.dp
import app.tavren.tracklet.designsystem.Avatar
import app.tavren.tracklet.designsystem.Chip
import app.tavren.tracklet.designsystem.Dot
import app.tavren.tracklet.designsystem.LocalLook
import app.tavren.tracklet.designsystem.LocalPropertiesRail
import app.tavren.tracklet.designsystem.LocalWallClock
import app.tavren.tracklet.designsystem.Look
import app.tavren.tracklet.designsystem.PlainField
import app.tavren.tracklet.designsystem.PriorityGlyph
import app.tavren.tracklet.designsystem.ProjectMark
import app.tavren.tracklet.designsystem.Space
import app.tavren.tracklet.designsystem.StatusGlyph
import app.tavren.tracklet.designsystem.Tracklet
import app.tavren.tracklet.designsystem.colorOf
import app.tavren.tracklet.designsystem.generated.TrackletIcons
import app.tavren.tracklet.model.Directory
import app.tavren.tracklet.model.Issue
import app.tavren.tracklet.model.IssueDetail
import app.tavren.tracklet.model.Milestone
import app.tavren.tracklet.model.Priority
import app.tavren.tracklet.model.StateKind
import app.tavren.tracklet.presentation.IssueProperty
import app.tavren.tracklet.presentation.SharedWords
import app.tavren.tracklet.presentation.estimateLabel
import app.tavren.tracklet.presentation.formatDay
import app.tavren.tracklet.presentation.label
import app.tavren.tracklet.presentation.shortName
import app.tavren.tracklet.presentation.unset

/** The identifier, the title, which is changed by touching it, and the issue this one is part of. */
@Composable
internal fun Head(page: IssueDetail, doing: Doing, onOpen: (String) -> Unit, actions: PageActions) {
    Column(
        Modifier.fillMaxWidth().padding(horizontal = Space.screen),
        verticalArrangement = Arrangement.spacedBy(Space.xs)
    ) {
        // A laptop's breadcrumb has the identifier.
        if (LocalLook.current != Look.Desktop || page.issue.identifier.isEmpty()) {
            Text(
                page.issue.identifier.ifEmpty { SharedWords.pageNewNotSent },
                style = Tracklet.type.caption,
                color = Tracklet.colors.textTertiary
            )
        }
        Title(page.issue, doing.title, actions)
        page.parent?.let { parent ->
            Row(
                Modifier.fillMaxWidth().clickable { onOpen(parent.id) }.heightIn(min = Space.touch),
                horizontalArrangement = Arrangement.spacedBy(Space.sm),
                verticalAlignment = Alignment.CenterVertically
            ) {
                Text(SharedWords.pageSubIssueOf, style = Tracklet.type.secondary, color = Tracklet.colors.textTertiary)
                Text(
                    "${parent.identifier}: ${parent.title}",
                    style = Tracklet.type.secondary,
                    color = Tracklet.colors.text,
                    maxLines = 1,
                    overflow = TextOverflow.Ellipsis
                )
            }
        }
    }
}

/** The identifier and title alone, where [Head] puts them, while the rest of the page is asked for. */
@Composable
internal fun OpeningHead(issue: Issue) {
    Column(
        Modifier.fillMaxWidth().padding(horizontal = Space.screen),
        verticalArrangement = Arrangement.spacedBy(Space.xs)
    ) {
        if (LocalLook.current != Look.Desktop) {
            Text(issue.identifier, style = Tracklet.type.caption, color = Tracklet.colors.textTertiary)
        }
        Text(
            issue.title,
            style = titleStyle(),
            color = Tracklet.colors.text,
            modifier = Modifier.fillMaxWidth().semantics { heading() }
        )
    }
}

@Composable
private fun titleStyle() = if (LocalLook.current == Look.Desktop) {
    Tracklet.type.largeTitle
} else {
    Tracklet.type.largeTitle.copy(fontSize = Tracklet.type.title.fontSize * 1.1f)
}

@Composable
private fun Title(issue: Issue, draft: String?, actions: PageActions) {
    val style = titleStyle()
    if (draft == null) {
        Text(
            issue.title,
            style = style,
            color = Tracklet.colors.text,
            modifier = Modifier
                .fillMaxWidth()
                .clickable(onClickLabel = SharedWords.pageEditTitle) { actions.editTitle(issue.title) }
                .semantics { heading() }
        )
        return
    }
    val focus = remember { FocusRequester() }
    val focusManager = LocalFocusManager.current
    // Leaving the field saves it, but only after it has once had the focus.
    var focused by remember { mutableStateOf(false) }
    androidx.compose.runtime.LaunchedEffect(Unit) { focus.requestFocus() }
    PlainField(
        draft,
        actions::editTitle,
        SharedWords.pageTitle,
        style = style,
        keyboard = KeyboardOptions(capitalization = KeyboardCapitalization.Sentences, imeAction = ImeAction.Done),
        actions = KeyboardActions { focusManager.clearFocus() },
        modifier = Modifier.fillMaxWidth().focusRequester(focus).onFocusChanged {
            if (it.isFocused) {
                focused = true
            } else if (focused) {
                actions.saveTitle()
            }
        }
    )
}

/** The properties that are set, as chips, and a button for the others. */
@Composable
internal fun Properties(issue: Issue, directory: Directory, milestones: List<Milestone>, open: (Overlay) -> Unit) {
    fun pick(property: IssueProperty): () -> Unit = { open(Overlay.Property(property)) }
    val rows = LocalLook.current == Look.Desktop && LocalPropertiesRail.current
    // A chip each, wrapping; in a laptop's rail a line each.
    FlowRow(
        Modifier.fillMaxWidth().padding(horizontal = Space.screen, vertical = Space.sm),
        horizontalArrangement = Arrangement.spacedBy(Space.sm),
        verticalArrangement = Arrangement.spacedBy(if (rows) 0.dp else Space.sm),
        maxItemsInEachRow = if (rows) 1 else Int.MAX_VALUE
    ) {
        val state = directory.state(issue.stateId)
        Chip(
            SharedWords.pageField(IssueProperty.Status.title, state?.name.orEmpty()),
            pick(IssueProperty.Status),
            state?.name ?: IssueProperty.Status.title
        ) {
            StatusGlyph(state?.kind ?: StateKind.Backlog, "")
        }
        Chip(
            SharedWords.propertyPriorityIs(issue.priority.label()),
            pick(IssueProperty.Priority),
            label = if (issue.priority == Priority.None) null else issue.priority.name
        ) { PriorityGlyph(issue.priority) }
        val assignee = directory.person(issue.assigneeId)
        Chip(
            SharedWords.pageField(IssueProperty.Assignee.title, assignee?.name ?: SharedWords.pageNone),
            pick(IssueProperty.Assignee),
            label = assignee?.name?.let(::shortName) ?: SharedWords.pageAssign,
            quiet = assignee == null
        ) {
            if (assignee != null) Avatar(assignee, size = 20.dp) else Mark(TrackletIcons.Person)
        }
        directory.person(issue.delegateId)?.let { agent ->
            Chip(SharedWords.pageField(IssueProperty.Agent.title, agent.name), pick(IssueProperty.Agent), agent.name) {
                Avatar(agent, size = 20.dp)
            }
        }
        val estimate: @Composable () -> Unit = {
            issue.estimate?.let { points ->
                val words = estimateLabel(points, directory.team(issue.teamId)?.estimateScale ?: 0)
                Chip(SharedWords.pageField(IssueProperty.Estimate.title, words), pick(IssueProperty.Estimate), words) {
                    Mark(TrackletIcons.Estimate)
                }
            }
        }
        // A laptop's rail has the estimate with the first properties, then a heading for each other.
        if (rows) estimate()
        val labels = issue.labelIds.mapNotNull(directory::label)
        if (labels.isNotEmpty()) {
            if (rows) RailHeading(IssueProperty.Labels.title)
            val words = labels.singleOrNull()?.name ?: SharedWords.pageLabelCount(labels.size)
            Chip(
                SharedWords.pageField(
                    IssueProperty.Labels.title,
                    labels.joinToString {
                        it.name
                    }
                ),
                pick(IssueProperty.Labels),
                words
            ) {
                Dot(labels.first().color)
            }
        }
        if (rows) {
            directory.cycle(issue.cycleId)?.let { cycle ->
                RailHeading(IssueProperty.Cycle.title)
                Chip(
                    SharedWords.pageField(IssueProperty.Cycle.title, cycle.title),
                    pick(IssueProperty.Cycle),
                    cycle.title
                ) {
                    Mark(TrackletIcons.Cycle)
                }
            }
        }
        directory.project(issue.projectId)?.let { project ->
            if (rows) RailHeading(IssueProperty.Project.title)
            Chip(
                SharedWords.pageField(IssueProperty.Project.title, project.name),
                pick(IssueProperty.Project),
                project.name
            ) {
                ProjectMark(project.icon, project.color, size = 18.dp)
            }
        }
        milestones.firstOrNull { it.id == issue.milestoneId }?.let { milestone ->
            Chip(
                SharedWords.pageField(IssueProperty.Milestone.title, milestone.name),
                pick(IssueProperty.Milestone),
                milestone.name
            ) {
                Mark(TrackletIcons.Estimate)
            }
        }
        if (!rows) {
            directory.cycle(issue.cycleId)?.let { cycle ->
                Chip(
                    SharedWords.pageField(IssueProperty.Cycle.title, cycle.title),
                    pick(IssueProperty.Cycle),
                    cycle.title
                ) {
                    Mark(TrackletIcons.Cycle)
                }
            }
            estimate()
        }
        issue.dueOn?.let { day ->
            if (rows) RailHeading(IssueProperty.Due.title)
            val words = formatDay(day, LocalWallClock.current.today())
            Chip(SharedWords.pageField(IssueProperty.Due.title, words), pick(IssueProperty.Due), words) {
                Mark(TrackletIcons.Calendar)
            }
        }
        if (unset(issue).isNotEmpty()) {
            Chip(SharedWords.pageAddProperty, { open(Overlay.AddProperty) }) { Mark(TrackletIcons.Plus) }
        }
    }
}

/** What the properties under it are, in a laptop's rail. */
@Composable
private fun RailHeading(words: String) {
    Text(
        words,
        style = Tracklet.type.caption,
        color = Tracklet.colors.textTertiary,
        modifier = Modifier.fillMaxWidth().padding(start = Space.sm, top = Space.md).semantics { heading() }
    )
}

@Composable
internal fun Mark(image: androidx.compose.ui.graphics.vector.ImageVector, color: String? = null) {
    Icon(
        image,
        contentDescription = null,
        tint = color?.let(::colorOf) ?: Tracklet.colors.textTertiary,
        modifier = androidx.compose.ui.Modifier.size(18.dp)
    )
}
