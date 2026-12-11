/** Initiatives on a wide window: the list by status, and a page with projects, sub-initiatives and updates. */
package app.tavren.tracklet.feature.issues.initiatives

import androidx.compose.foundation.Canvas
import androidx.compose.foundation.background
import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.FlowRow
import androidx.compose.foundation.layout.PaddingValues
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxHeight
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.layout.widthIn
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.lazy.items
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.foundation.text.BasicTextField
import androidx.compose.material3.Icon
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.saveable.rememberSaveable
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.draw.drawBehind
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.geometry.Size
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.SolidColor
import androidx.compose.ui.graphics.StrokeCap
import androidx.compose.ui.graphics.drawscope.Stroke
import androidx.compose.ui.graphics.vector.ImageVector
import androidx.compose.ui.platform.LocalDensity
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.heading
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.dp
import androidx.lifecycle.compose.collectAsStateWithLifecycle
import app.tavren.tracklet.designsystem.Avatar
import app.tavren.tracklet.designsystem.CapsuleChoice
import app.tavren.tracklet.designsystem.Chip
import app.tavren.tracklet.designsystem.DesktopField
import app.tavren.tracklet.designsystem.LaptopRefresh
import app.tavren.tracklet.designsystem.ListBand
import app.tavren.tracklet.designsystem.ListHead
import app.tavren.tracklet.designsystem.ListLine
import app.tavren.tracklet.designsystem.LocalLook
import app.tavren.tracklet.designsystem.Look
import app.tavren.tracklet.designsystem.Meter
import app.tavren.tracklet.designsystem.ModalCard
import app.tavren.tracklet.designsystem.Notice
import app.tavren.tracklet.designsystem.OnBack
import app.tavren.tracklet.designsystem.PageHeader
import app.tavren.tracklet.designsystem.PrimaryButton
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
import app.tavren.tracklet.feature.issues.R
import app.tavren.tracklet.model.Health
import app.tavren.tracklet.model.Initiative
import app.tavren.tracklet.model.InitiativeStatus
import app.tavren.tracklet.model.NewInitiative
import app.tavren.tracklet.model.ProjectInfo
import app.tavren.tracklet.model.ProjectUpdate
import app.tavren.tracklet.presentation.SharedWords
import app.tavren.tracklet.presentation.ago
import app.tavren.tracklet.presentation.formatDay
import app.tavren.tracklet.presentation.initiativeProgress
import app.tavren.tracklet.presentation.label
import app.tavren.tracklet.presentation.message
import org.koin.compose.viewmodel.koinViewModel

/** What the initiatives' screens ask of their model. */
internal data class InitiativesActions(
    val show: (String?) -> Unit = {},
    val refresh: () -> Unit = {},
    val writing: (Boolean) -> Unit = {},
    val post: (Health, String) -> Unit = { _, _ -> },
    val status: (InitiativeStatus) -> Unit = {},
    val archive: () -> Unit = {},
    val create: (NewInitiative) -> Unit = {}
)

/** The initiatives of the workspace. */
@Composable
fun InitiativesScreen(model: InitiativesViewModel = koinViewModel()) {
    val state by model.state.collectAsStateWithLifecycle()
    val actions = remember(model) {
        InitiativesActions(
            model::show,
            model::refresh,
            model::writing,
            model::postUpdate,
            model::setStatus,
            model::archive,
            model::create
        )
    }
    InitiativesContent(state, actions)
}

@Composable
internal fun InitiativesContent(state: InitiativesState, actions: InitiativesActions) {
    val open = state.opened
    Screen {
        if (open != null) OnBack { actions.show(null) }
        Column(Modifier.fillMaxSize()) {
            if (open == null) InitiativeList(state, actions) else InitiativePage(state, open, actions)
        }
    }
    if (state.writing) {
        ModalCard(stringResource(R.string.phone_project_writeUpdate), {
            actions.writing(false)
        }, width = 520.dp, height = 380.dp) {
            UpdateForm(actions.post)
        }
    }
}

@Composable
private fun InitiativeList(state: InitiativesState, actions: InitiativesActions) {
    var making by rememberSaveable { mutableStateOf(false) }
    ScreenHeader(SharedWords.navInitiatives, TrackletIcons.Estimate) {
        if (LocalLook.current == Look.Desktop) {
            ScreenActions(
                primary = ScreenAction(SharedWords.initiativesNew, {
                    making = true
                }, TrackletIcons.Plus, short = SharedWords.browseNew),
                menu = listOf(ScreenAction(SharedWords.listRefresh, actions.refresh, TrackletIcons.Cycle))
            )
        } else {
            LaptopRefresh(actions.refresh)
        }
    }
    if (making) NewInitiativeDialog(state.directory, state.today, actions.create) { making = false }
    val failure = state.failure
    when {
        state.sections.isEmpty() && state.loading -> Notice(SharedWords.initiativesLoading, loading = true)

        state.sections.isEmpty() && failure != null -> Notice(failure.message()) {
            WordButton(SharedWords.listRetry, actions.refresh)
        }

        state.sections.isEmpty() -> Notice(SharedWords.initiativesEmpty)

        else -> Refreshable(false, actions.refresh, Modifier.fillMaxSize()) {
            val table = LocalLook.current == Look.Desktop
            LazyColumn(Modifier.fillMaxSize(), contentPadding = PaddingValues(bottom = bottomClearance())) {
                if (table) {
                    item(key = "heads") {
                        ListHead(
                            SharedWords.browseName,
                            SharedWords.browseHealth to 96.dp,
                            SharedWords.browseLeadShort to 36.dp,
                            SharedWords.browseTarget to 96.dp,
                            SharedWords.browseProgress to 128.dp
                        )
                    }
                }
                state.sections.forEach { section ->
                    item(key = "head-${section.status}") {
                        if (table) {
                            ListBand(section.status.label(), section.initiatives.size)
                        } else {
                            Row(
                                Modifier.fillMaxWidth().padding(horizontal = Space.screen, vertical = Space.sm),
                                horizontalArrangement = Arrangement.spacedBy(Space.sm),
                                verticalAlignment = Alignment.CenterVertically
                            ) {
                                Text(
                                    section.status.label(),
                                    Modifier.semantics { heading() },
                                    style = Tracklet.type.secondary,
                                    color = Tracklet.colors.textSecondary
                                )
                                Text(
                                    "${section.initiatives.size}",
                                    style = Tracklet.type.caption,
                                    color = Tracklet.colors.textTertiary
                                )
                            }
                        }
                    }
                    items(section.initiatives, key = { it.id }) { initiative ->
                        InitiativeRow(state, initiative) { actions.show(initiative.id) }
                    }
                }
            }
        }
    }
}

@Composable
private fun InitiativeRow(state: InitiativesState, initiative: Initiative, onClick: () -> Unit) {
    val progress = initiativeProgress(initiative, state.projects)
    if (LocalLook.current == Look.Desktop) {
        ListLine(onClick) {
            Icon(TrackletIcons.Estimate, null, Modifier.size(16.dp), tint = Tracklet.colors.accent)
            Text(
                listOfNotNull(
                    initiative.name,
                    state.parent(initiative)?.let {
                        SharedWords.initiativesUnderRow(it.name)
                    }
                )
                    .joinToString(" · "),
                Modifier.weight(1f),
                style = Tracklet.type.body,
                color = Tracklet.colors.text,
                maxLines = 2,
                overflow = TextOverflow.Ellipsis
            )
            HealthMark(initiative.health, Modifier.width(96.dp))
            Box(Modifier.width(36.dp)) {
                state.directory?.person(initiative.ownerId)?.let { Avatar(it, size = 20.dp) }
            }
            Text(
                initiative.targetOn?.let { formatDay(it, state.today) }.orEmpty(),
                Modifier.width(96.dp),
                style = Tracklet.type.caption,
                color = Tracklet.colors.textSecondary,
                maxLines = 1
            )
            Meter((progress ?: 0) / 100f, Modifier.size(width = 80.dp, height = 6.dp))
            Text(
                "${progress ?: 0}%",
                Modifier.width(36.dp),
                style = Tracklet.type.caption,
                color = Tracklet.colors.textSecondary
            )
        }
        return
    }
    val large = LocalDensity.current.fontScale > 1.3f
    Narrow { narrow ->
        // On a phone's width, or at large text, the figures would leave the name no room: they go under it.
        if (narrow || large) {
            Column(
                Modifier
                    .fillMaxWidth()
                    .clickable(onClick = onClick)
                    .padding(horizontal = Space.screen, vertical = Space.md)
                    .semantics(mergeDescendants = true) {},
                verticalArrangement = Arrangement.spacedBy(Space.xs)
            ) {
                Text(initiative.name, style = Tracklet.type.body, color = Tracklet.colors.text)
                state.parent(initiative)?.let {
                    Text(
                        SharedWords.initiativesUnder(it.name),
                        style = Tracklet.type.caption,
                        color = Tracklet.colors.textTertiary
                    )
                }
                FlowRow(
                    horizontalArrangement = Arrangement.spacedBy(Space.md),
                    itemVerticalAlignment = Alignment.CenterVertically
                ) {
                    // Nothing written yet takes no room, so the date starts at the left edge.
                    initiative.health?.let { HealthMark(it) }
                    state.directory?.person(initiative.ownerId)?.let { Avatar(it, size = 20.dp) }
                    initiative.targetOn?.let {
                        Text(
                            formatDay(it, state.today),
                            style = Tracklet.type.caption,
                            color = Tracklet.colors.textSecondary
                        )
                    }
                    ProgressBar(progress, Modifier.size(width = 80.dp, height = 6.dp))
                }
            }
        } else {
            Row(
                Modifier
                    .fillMaxWidth()
                    .clickable(onClick = onClick)
                    .padding(horizontal = Space.screen, vertical = Space.md)
                    .semantics(mergeDescendants = true) {},
                horizontalArrangement = Arrangement.spacedBy(Space.md),
                verticalAlignment = Alignment.CenterVertically
            ) {
                Icon(TrackletIcons.Workspace, null, Modifier.size(16.dp), tint = Tracklet.colors.accent)
                Column(Modifier.weight(1f)) {
                    Text(
                        initiative.name,
                        style = Tracklet.type.body,
                        color = Tracklet.colors.text,
                        maxLines = 1,
                        overflow = TextOverflow.Ellipsis
                    )
                    state.parent(initiative)?.let {
                        Text(
                            SharedWords.initiativesUnder(it.name),
                            style = Tracklet.type.caption,
                            color = Tracklet.colors.textTertiary,
                            maxLines = 1
                        )
                    }
                }
                HealthMark(initiative.health, Modifier.size(width = 96.dp, height = 20.dp))
                Box(Modifier.size(22.dp), contentAlignment = Alignment.Center) {
                    state.directory?.person(initiative.ownerId)?.let { Avatar(it, size = 20.dp) }
                }
                Text(
                    initiative.targetOn?.let { formatDay(it, state.today) }.orEmpty(),
                    Modifier.size(width = 96.dp, height = 20.dp),
                    style = Tracklet.type.caption,
                    color = Tracklet.colors.textSecondary,
                    maxLines = 1,
                    softWrap = false
                )
                ProgressBar(progress, Modifier.size(width = 80.dp, height = 6.dp))
            }
        }
    }
}

/** A dot and the words for how it goes; nothing before an update has been written. */
@Composable
private fun HealthMark(health: Health?, modifier: Modifier = Modifier) {
    Row(
        modifier,
        horizontalArrangement = Arrangement.spacedBy(Space.sm),
        verticalAlignment = Alignment.CenterVertically
    ) {
        if (health != null) {
            Box(Modifier.size(8.dp).background(health.colour(), CircleShape))
            Text(health.label(), style = Tracklet.type.caption, color = Tracklet.colors.textSecondary, maxLines = 1)
        }
    }
}

@Composable
private fun Health.colour(): Color = when (this) {
    Health.OnTrack -> Tracklet.colors.ok
    Health.AtRisk -> Tracklet.colors.warn
    Health.OffTrack -> Tracklet.colors.danger
}

@Composable
private fun ProgressBar(percent: Int?, modifier: Modifier) {
    Box(modifier.clip(CircleShape).background(Tracklet.colors.controlActive)) {
        Box(Modifier.fillMaxWidth((percent ?: 0) / 100f).fillMaxSize().background(Tracklet.colors.accent))
    }
}

@Composable
private fun InitiativePage(state: InitiativesState, initiative: Initiative, actions: InitiativesActions) {
    val writeUpdate = stringResource(R.string.phone_project_writeUpdate)
    val menu = buildList {
        add(ScreenAction(writeUpdate, { actions.writing(true) }, TrackletIcons.Comment))
        InitiativeStatus.entries.forEachIndexed { index, status ->
            add(
                ScreenAction(
                    SharedWords.initiativesMark(status.label().lowercase()),
                    { actions.status(status) },
                    checked = (initiative.status == status).takeIf { it },
                    startsGroup = index == 0
                )
            )
        }
        add(
            ScreenAction(
                SharedWords.rowArchive,
                actions.archive,
                TrackletIcons.Archive,
                startsGroup = true,
                destructive = true
            )
        )
        add(ScreenAction(SharedWords.listRefresh, actions.refresh, TrackletIcons.Cycle))
    }
    PageHeader(initiative.name, { actions.show(null) }, TrackletIcons.Estimate) {
        ScreenActions(
            primary = ScreenAction(writeUpdate, { actions.writing(true) }, TrackletIcons.Comment),
            menu = menu
        )
    }
    val progress = initiativeProgress(initiative, state.projects)
    // A laptop keeps the properties in a panel beside the reading column.
    val desktop = LocalLook.current == Look.Desktop
    Row(Modifier.fillMaxSize()) {
        LazyColumn(
            Modifier.weight(1f).fillMaxHeight().readingColumn(),
            contentPadding = PaddingValues(
                start = Space.screen,
                top = Space.sm,
                end = Space.screen,
                bottom = bottomClearance()
            ),
            verticalArrangement = Arrangement.spacedBy(Space.sm)
        ) {
            item {
                Row(
                    Modifier.fillMaxWidth(),
                    horizontalArrangement = Arrangement.spacedBy(Space.lg),
                    verticalAlignment = Alignment.CenterVertically
                ) {
                    Column(Modifier.weight(1f), verticalArrangement = Arrangement.spacedBy(Space.sm)) {
                        if (!desktop) {
                            FlowRow(
                                horizontalArrangement = Arrangement.spacedBy(Space.sm),
                                verticalArrangement = Arrangement.spacedBy(Space.sm)
                            ) {
                                Chip(SharedWords.propertyStatus, null, initiative.status.label())
                                initiative.health?.let { Chip(SharedWords.browseHealth, null, it.label()) }
                                state.directory?.person(initiative.ownerId)?.let {
                                    Chip(SharedWords.initiativesOwner, null, it.name)
                                }
                                initiative.targetOn?.let {
                                    Chip(
                                        SharedWords.browseTarget,
                                        null,
                                        SharedWords.datesTarget(formatDay(it, state.today))
                                    )
                                }
                            }
                        }
                        state.parent(initiative)?.let {
                            Text(
                                SharedWords.initiativesUnder(it.name),
                                Modifier.clickable { actions.show(it.id) },
                                style = Tracklet.type.secondary,
                                color = Tracklet.colors.textLink
                            )
                        }
                    }
                    Ring(progress)
                }
            }
            val words = initiative.description.ifBlank { initiative.summary }
            if (words.isNotBlank()) {
                item { Text(words, style = Tracklet.type.body, color = Tracklet.colors.text) }
            }
            item { SectionHead(SharedWords.navProjects, initiative.projectIds.size) }
            val projects = initiative.projectIds.mapNotNull { state.projects[it] }
            if (projects.isEmpty()) item { Empty(SharedWords.initiativesNoProjects) }
            items(projects, key = { "project-${it.id}" }) { ProjectLine(state, it) }
            val children = state.children(initiative)
            if (children.isNotEmpty()) {
                item { SectionHead(SharedWords.initiativesSub, children.size) }
                items(children, key = { "sub-${it.id}" }) { child ->
                    Row(
                        Modifier.fillMaxWidth().clickable { actions.show(child.id) }.padding(vertical = Space.sm),
                        horizontalArrangement = Arrangement.spacedBy(Space.md),
                        verticalAlignment = Alignment.CenterVertically
                    ) {
                        Icon(TrackletIcons.Workspace, null, Modifier.size(16.dp), tint = Tracklet.colors.accent)
                        Text(
                            child.name,
                            Modifier.weight(1f),
                            style = Tracklet.type.body,
                            color = Tracklet.colors.text,
                            maxLines = 1
                        )
                        HealthMark(child.health)
                    }
                }
            }
            item {
                val head = @Composable { SectionHead(SharedWords.initiativesUpdates, initiative.updates.size) }
                val write = @Composable {
                    WordButton(stringResource(R.string.phone_project_writeUpdate), { actions.writing(true) })
                }
                // Large text leaves no room for the heading beside the button.
                if (LocalDensity.current.fontScale > 1.3f) {
                    Column {
                        head()
                        write()
                    }
                } else {
                    Row(Modifier.fillMaxWidth(), verticalAlignment = Alignment.CenterVertically) {
                        Box(Modifier.weight(1f)) { head() }
                        write()
                    }
                }
            }
            if (initiative.updates.isEmpty()) item { Empty(stringResource(R.string.phone_project_noUpdates)) }
            items(initiative.updates, key = { "update-${it.id}" }) { UpdateCard(state, it) }
        }
        if (desktop) Properties(state, initiative)
    }
}

@Composable
private fun Properties(state: InitiativesState, initiative: Initiative) {
    val line = Tracklet.colors.borderSubtle
    Column(
        Modifier
            .width(244.dp)
            .fillMaxHeight()
            .drawBehind { drawLine(line, Offset.Zero, Offset(0f, size.height), 1.dp.toPx()) }
            .padding(Space.lg),
        verticalArrangement = Arrangement.spacedBy(Space.md)
    ) {
        Text(
            SharedWords.pageProperties,
            Modifier.semantics { heading() },
            style = Tracklet.type.caption,
            color = Tracklet.colors.textTertiary
        )
        Property(SharedWords.propertyStatus, initiative.status.label())
        Property(SharedWords.browseHealth, initiative.health?.label() ?: SharedWords.browseNoUpdate)
        Property(
            SharedWords.initiativesOwner,
            state.directory?.person(initiative.ownerId)?.name ?: SharedWords.initiativesNoOwner
        )
        Property(
            SharedWords.browseTarget,
            initiative.targetOn?.let { formatDay(it, state.today) } ?: SharedWords.initiativesNotSet
        )
    }
}

@Composable
private fun Property(name: String, value: String) {
    Row(
        Modifier.fillMaxWidth().semantics(mergeDescendants = true) {},
        horizontalArrangement = Arrangement.spacedBy(Space.md)
    ) {
        Text(name, Modifier.width(80.dp), style = Tracklet.type.caption, color = Tracklet.colors.textTertiary)
        Text(value, style = Tracklet.type.secondary, color = Tracklet.colors.text)
    }
}

@Composable
private fun SectionHead(name: String, count: Int) {
    Row(
        Modifier.padding(top = Space.md),
        horizontalArrangement = Arrangement.spacedBy(Space.sm),
        verticalAlignment = Alignment.CenterVertically
    ) {
        Text(name, Modifier.semantics { heading() }, style = Tracklet.type.bodyStrong, color = Tracklet.colors.text)
        Text("$count", style = Tracklet.type.caption, color = Tracklet.colors.textTertiary)
    }
}

@Composable
private fun Empty(words: String) {
    Text(words, style = Tracklet.type.secondary, color = Tracklet.colors.textTertiary)
}

@Composable
private fun ProjectLine(state: InitiativesState, project: ProjectInfo) {
    val percent = if (project.issues == 0) null else project.done * 100 / project.issues
    val line = Modifier.fillMaxWidth().padding(vertical = Space.sm).semantics(mergeDescendants = true) {}
    val name = @Composable { modifier: Modifier ->
        Icon(TrackletIcons.Projects, null, Modifier.size(16.dp), tint = Tracklet.colors.textSecondary)
        Text(project.name, modifier, style = Tracklet.type.body, color = Tracklet.colors.text, maxLines = 2)
    }
    val figures = @Composable { stacked: Boolean ->
        // Under the name, what nobody has set takes no room: the bar starts at the left edge.
        if (!stacked || project.health != null) HealthMark(project.health, Modifier.widthIn(min = 96.dp))
        val lead = state.directory?.person(project.leadId)
        if (!stacked || lead != null) {
            Box(Modifier.size(22.dp), contentAlignment = Alignment.Center) {
                lead?.let { Avatar(it, size = 20.dp) }
            }
        }
        ProgressBar(percent, Modifier.size(width = 80.dp, height = 6.dp))
        Text(
            "${percent ?: 0}%",
            Modifier.widthIn(min = 36.dp),
            style = Tracklet.type.caption,
            color = Tracklet.colors.textSecondary
        )
    }
    // On a phone's width the figures would leave the name no room: they go under it.
    Narrow { narrow ->
        if (narrow) {
            Column(line, verticalArrangement = Arrangement.spacedBy(Space.xs)) {
                Row(
                    horizontalArrangement = Arrangement.spacedBy(Space.md),
                    verticalAlignment = Alignment.CenterVertically
                ) { name(Modifier.weight(1f)) }
                FlowRow(
                    horizontalArrangement = Arrangement.spacedBy(Space.md),
                    itemVerticalAlignment = Alignment.CenterVertically
                ) { figures(true) }
            }
        } else {
            Row(
                line,
                horizontalArrangement = Arrangement.spacedBy(Space.md),
                verticalAlignment = Alignment.CenterVertically
            ) {
                name(Modifier.weight(1f))
                figures(false)
            }
        }
    }
}

@Composable
private fun UpdateCard(state: InitiativesState, update: ProjectUpdate) {
    Column(
        Modifier
            .fillMaxWidth()
            .clip(RoundedCornerShape(Space.md))
            .background(Tracklet.colors.card)
            .padding(Space.md),
        verticalArrangement = Arrangement.spacedBy(Space.sm)
    ) {
        Row(horizontalArrangement = Arrangement.spacedBy(Space.sm), verticalAlignment = Alignment.CenterVertically) {
            val author = state.directory?.person(update.authorId)
            author?.let { Avatar(it, size = 20.dp) }
            Text(author?.name.orEmpty(), style = Tracklet.type.secondary, color = Tracklet.colors.text)
            Text(ago(update.at), style = Tracklet.type.caption, color = Tracklet.colors.textTertiary)
            Box(Modifier.weight(1f))
            HealthMark(update.health)
        }
        Text(update.body, style = Tracklet.type.body, color = Tracklet.colors.text)
    }
}

/** The share done, as a ring with its number. */
@Composable
private fun Ring(percent: Int?) {
    val track = Tracklet.colors.borderStrong
    val arc = Tracklet.colors.accent
    Box(
        Modifier.size(56.dp).semantics { contentDescription = SharedWords.initiativesDone(percent ?: 0) },
        contentAlignment = Alignment.Center
    ) {
        Canvas(Modifier.fillMaxSize()) {
            val stroke = Stroke(5.dp.toPx(), cap = StrokeCap.Round)
            val inset = stroke.width / 2
            val box = Size(size.width - stroke.width, size.height - stroke.width)
            drawArc(track, 0f, 360f, false, Offset(inset, inset), box, style = stroke)
            drawArc(arc, -90f, 360f * (percent ?: 0) / 100f, false, Offset(inset, inset), box, style = stroke)
        }
        Text("${percent ?: 0}%", style = Tracklet.type.caption, color = Tracklet.colors.text)
    }
}

@Composable
internal fun UpdateForm(
    onPost: (Health, String) -> Unit,
    posting: Boolean = false,
    /** Why the last try was not posted. */
    failed: String? = null
) {
    var health by remember { mutableStateOf(Health.OnTrack) }
    var body by remember { mutableStateOf("") }
    Column(Modifier.padding(Space.lg), verticalArrangement = Arrangement.spacedBy(Space.md)) {
        CapsuleChoice(Health.entries.map { it to it.label() }, health) { health = it }
        if (LocalLook.current == Look.Desktop) {
            DesktopField(body, {
                body = it
            }, stringResource(R.string.phone_project_how), Modifier.weight(1f), singleLine = false)
        } else {
            Box(
                Modifier
                    .fillMaxWidth()
                    .weight(1f)
                    .clip(RoundedCornerShape(Space.md))
                    .background(Tracklet.colors.input)
                    .padding(Space.md)
            ) {
                BasicTextField(
                    body,
                    { body = it },
                    Modifier.fillMaxSize(),
                    textStyle = Tracklet.type.body.copy(color = Tracklet.colors.text),
                    cursorBrush = SolidColor(Tracklet.colors.accent),
                    decorationBox = { field ->
                        if (body.isEmpty()) {
                            Text(
                                stringResource(R.string.phone_project_how),
                                style = Tracklet.type.body,
                                color = Tracklet.colors.textTertiary
                            )
                        }
                        field()
                    }
                )
            }
        }
        failed?.let { Text(it, style = Tracklet.type.secondary, color = Tracklet.colors.danger) }
        PrimaryButton(
            stringResource(R.string.phone_project_post),
            { onPost(health, body) },
            enabled =
                body.isNotBlank() && !posting
        )
    }
}
