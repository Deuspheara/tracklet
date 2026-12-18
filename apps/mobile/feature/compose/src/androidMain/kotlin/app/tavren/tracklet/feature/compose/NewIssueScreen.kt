package app.tavren.tracklet.feature.compose

import androidx.compose.foundation.horizontalScroll
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.BoxWithConstraints
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.WindowInsets
import androidx.compose.foundation.layout.WindowInsetsSides
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.offset
import androidx.compose.foundation.layout.only
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.safeDrawing
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.windowInsetsPadding
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.text.KeyboardOptions
import androidx.compose.foundation.verticalScroll
import androidx.compose.material3.ButtonDefaults
import androidx.compose.material3.ExperimentalMaterial3ExpressiveApi
import androidx.compose.material3.FilledTonalButton
import androidx.compose.material3.Icon
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.produceState
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.focus.FocusRequester
import androidx.compose.ui.focus.focusRequester
import androidx.compose.ui.graphics.vector.ImageVector
import androidx.compose.ui.semantics.LiveRegionMode
import androidx.compose.ui.semantics.liveRegion
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.text.input.KeyboardCapitalization
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.dp
import androidx.lifecycle.compose.collectAsStateWithLifecycle
import app.tavren.tracklet.designsystem.ActionMenu
import app.tavren.tracklet.designsystem.AttachCard
import app.tavren.tracklet.designsystem.Avatar
import app.tavren.tracklet.designsystem.Chip
import app.tavren.tracklet.designsystem.CircleButton
import app.tavren.tracklet.designsystem.Dot
import app.tavren.tracklet.designsystem.FileMark
import app.tavren.tracklet.designsystem.GlyphButton
import app.tavren.tracklet.designsystem.LocalWallClock
import app.tavren.tracklet.designsystem.MarkupEditor
import app.tavren.tracklet.designsystem.PlainField
import app.tavren.tracklet.designsystem.PriorityGlyph
import app.tavren.tracklet.designsystem.PropertyPicker
import app.tavren.tracklet.designsystem.Screen
import app.tavren.tracklet.designsystem.ScreenAction
import app.tavren.tracklet.designsystem.Space
import app.tavren.tracklet.designsystem.StatusGlyph
import app.tavren.tracklet.designsystem.Tracklet
import app.tavren.tracklet.designsystem.WordButton
import app.tavren.tracklet.designsystem.generated.TrackletIcons
import app.tavren.tracklet.model.Priority
import app.tavren.tracklet.model.StateKind
import app.tavren.tracklet.model.contentTypeFor
import app.tavren.tracklet.model.hasThumbnail
import app.tavren.tracklet.presentation.IssueProperty
import app.tavren.tracklet.presentation.SharedWords
import app.tavren.tracklet.presentation.fileSize
import app.tavren.tracklet.presentation.formatDay
import app.tavren.tracklet.presentation.label
import app.tavren.tracklet.presentation.message
import app.tavren.tracklet.presentation.shortName
import org.koin.compose.viewmodel.koinViewModel

/** The new issue sheet: close, team and send over a title and a description. */
@Composable
fun NewIssueScreen(onClose: () -> Unit, underStatusBar: Boolean = true, model: NewIssueViewModel = koinViewModel()) {
    val state by model.state.collectAsStateWithLifecycle()
    LaunchedEffect(state.created) {
        if (state.created) {
            onClose()
            model.sent()
        }
    }
    NewIssueContent(state, model::on, onClose, underStatusBar, model::fileBytes)
}

@Composable
internal fun NewIssueContent(
    state: NewIssueState,
    on: (NewIssueEvent) -> Unit,
    onClose: () -> Unit,
    underStatusBar: Boolean,
    fileBytes: suspend (id: String) -> ByteArray? = { null }
) {
    val title = remember { FocusRequester() }
    LaunchedEffect(Unit) { title.requestFocus() }
    Box(Modifier.fillMaxSize()) {
        Sheet(state, on, onClose, underStatusBar, title, fileBytes)
        if (state.attaching) {
            AttachCard(
                { name, bytes -> on(NewIssueEvent.FilePicked(name, bytes)) },
                { on(NewIssueEvent.Attaching(false)) }
            )
        }
        val directory = state.directory
        val picking = state.picking
        if (directory != null && picking != null) {
            PropertyPicker(
                picking,
                state.issue,
                directory,
                { on(NewIssueEvent.Edit(it)) },
                { on(NewIssueEvent.Pick(null)) }
            )
        }
    }
}

@Composable
private fun Sheet(
    state: NewIssueState,
    on: (NewIssueEvent) -> Unit,
    onClose: () -> Unit,
    underStatusBar: Boolean,
    title: FocusRequester,
    fileBytes: suspend (id: String) -> ByteArray?
) {
    Screen(underStatusBar = underStatusBar) {
        Row(
            Modifier.fillMaxWidth().padding(horizontal = Space.lg, vertical = Space.md),
            horizontalArrangement = Arrangement.SpaceBetween,
            verticalAlignment = Alignment.CenterVertically
        ) {
            CircleButton(TrackletIcons.Close, SharedWords.viewCancel, onClose)
            TeamChoice(state, on)
            CircleButton(
                TrackletIcons.Send,
                SharedWords.composeCreate,
                { on(NewIssueEvent.Create) },
                enabled = state.canCreate
            )
        }
        BoxWithConstraints(
            Modifier.fillMaxSize().windowInsetsPadding(WindowInsets.safeDrawing.only(WindowInsetsSides.Bottom))
        ) {
            // A phone on its side leaves the keyboard little room: the properties then scroll with
            // the draft instead of taking the title's place.
            val short = maxHeight < ShortDraft
            Column(Modifier.fillMaxSize()) {
                Column(
                    Modifier
                        .weight(1f)
                        .fillMaxWidth()
                        .verticalScroll(rememberScrollState())
                        .padding(horizontal = Space.screen, vertical = Space.md),
                    verticalArrangement = Arrangement.spacedBy(Space.md)
                ) {
                    state.failure?.let {
                        Text(
                            it.message(),
                            style = Tracklet.type.secondary,
                            color = Tracklet.colors.danger,
                            modifier = Modifier.semantics { liveRegion = LiveRegionMode.Polite }
                        )
                    }
                    PlainField(
                        state.title,
                        { on(NewIssueEvent.TitleChanged(it)) },
                        SharedWords.pageTitle,
                        style = Tracklet.type.title,
                        keyboard = KeyboardOptions(capitalization = KeyboardCapitalization.Sentences),
                        modifier = Modifier.fillMaxWidth().focusRequester(title)
                    )
                    MarkupEditor(
                        state.description,
                        { on(NewIssueEvent.DescriptionChanged(it)) },
                        SharedWords.composeDescription,
                        state.directory?.members().orEmpty(),
                        { on(NewIssueEvent.Mentioned(it)) }
                    )
                    SubIssueFields(state.subIssues, on)
                    state.files.forEach { file ->
                        Removable(SharedWords.composeRemoveFile(file.name), {
                            on(NewIssueEvent.FileRemoved(file.id))
                        }) {
                            PickedFile(file, fileBytes)
                        }
                    }
                    if (state.written) {
                        Box(Modifier.offset(x = -Space.lg)) {
                            WordButton(SharedWords.composeDiscardDraft, { on(NewIssueEvent.Discard) }, quiet = true)
                        }
                    }
                    if (short) PropertyRow(state, on)
                }
                if (!short) PropertyRow(state, on)
            }
        }
    }
}

private val ShortDraft = 200.dp

/** The draft's properties, above the keyboard. */
@Composable
private fun PropertyRow(state: NewIssueState, on: (NewIssueEvent) -> Unit) {
    val directory = state.directory ?: return
    val issue = state.issue
    fun pick(property: IssueProperty): () -> Unit = { on(NewIssueEvent.Pick(property)) }
    Row(
        Modifier
            .fillMaxWidth()
            .horizontalScroll(rememberScrollState())
            .padding(horizontal = Space.lg, vertical = Space.sm),
        horizontalArrangement = Arrangement.spacedBy(Space.sm)
    ) {
        Chip(SharedWords.pageAttach, {
            on(NewIssueEvent.Attaching(true))
        }, SharedWords.composeAttachShort, quiet = true) {
            Mark(TrackletIcons.Paperclip)
        }
        val status = directory.state(issue.stateId)
        Chip(
            SharedWords.pageField(SharedWords.propertyStatus, status?.name.orEmpty()),
            pick(IssueProperty.Status),
            status?.name ?: SharedWords.propertyStatus
        ) {
            StatusGlyph(status?.kind ?: StateKind.Backlog, "")
        }
        val unset = issue.priority == Priority.None
        Chip(
            SharedWords.propertyPriorityIs(issue.priority.label()),
            pick(IssueProperty.Priority),
            if (unset) SharedWords.propertyPriority else issue.priority.label(),
            quiet = unset
        ) { PriorityGlyph(issue.priority) }
        val assignee = directory.person(issue.assigneeId)
        Chip(
            SharedWords.pageField(SharedWords.propertyAssignee, assignee?.name ?: SharedWords.pageNone),
            pick(IssueProperty.Assignee),
            assignee?.name?.let(::shortName) ?: SharedWords.propertyAssignee,
            quiet = assignee == null
        ) {
            if (assignee != null) Avatar(assignee, size = 20.dp) else Mark(TrackletIcons.Person)
        }
        val labels = issue.labelIds.mapNotNull(directory::label)
        Chip(
            SharedWords.pageField(
                SharedWords.propertyLabels,
                labels.joinToString {
                    it.name
                }.ifEmpty { SharedWords.pageNone }
            ),
            pick(IssueProperty.Labels),
            labels.singleOrNull()?.name
                ?: if (labels.isEmpty()) SharedWords.propertyLabels else SharedWords.pageLabelCount(labels.size),
            quiet = labels.isEmpty()
        ) {
            labels.firstOrNull()?.let { Dot(it.color) } ?: Mark(TrackletIcons.Label)
        }
        val project = directory.project(issue.projectId)
        Chip(
            SharedWords.pageField(SharedWords.propertyProject, project?.name ?: SharedWords.pageNone),
            pick(IssueProperty.Project),
            project?.name ?: SharedWords.propertyProject,
            quiet = project == null
        ) { Mark(TrackletIcons.Projects) }
        val due = issue.dueOn
        val today = LocalWallClock.current.today()
        Chip(
            SharedWords.pageField(SharedWords.propertyDue, due?.let { formatDay(it, today) } ?: SharedWords.pageNone),
            pick(IssueProperty.Due),
            due?.let { formatDay(it, today) } ?: SharedWords.propertyDue,
            quiet = due == null
        ) { Mark(TrackletIcons.Calendar) }
    }
}

@Composable
private fun SubIssueFields(titles: List<String>, on: (NewIssueEvent) -> Unit) {
    titles.forEachIndexed { index, title ->
        Removable(SharedWords.composeRemoveSubIssue(index + 1), { on(NewIssueEvent.SubIssueRemoved(index)) }) {
            PlainField(
                title,
                { on(NewIssueEvent.SubIssueChanged(index, it)) },
                SharedWords.composeSubIssueTitle,
                style = Tracklet.type.body,
                keyboard = KeyboardOptions(capitalization = KeyboardCapitalization.Sentences),
                modifier = Modifier.fillMaxWidth()
            )
        }
    }
    // A word button's own margin would set it in from the fields above.
    Box(Modifier.offset(x = -Space.lg)) {
        WordButton(SharedWords.composeAddSubIssue, { on(NewIssueEvent.SubIssueAdded) }, quiet = true)
    }
}

/** A part of the draft with the button that takes it out. */

/** A file picked for the draft: its mark, its name and its size. */
@Composable
private fun PickedFile(file: DraftFile, fileBytes: suspend (id: String) -> ByteArray?) {
    val type = contentTypeFor(file.name).orEmpty()
    val bytes by produceState<ByteArray?>(null, file.id) {
        value = if (hasThumbnail(type)) fileBytes(file.id) else null
    }
    Row(horizontalArrangement = Arrangement.spacedBy(Space.md), verticalAlignment = Alignment.CenterVertically) {
        FileMark(file.name, type, bytes = bytes)
        Text(
            file.name,
            style = Tracklet.type.secondary,
            color = Tracklet.colors.text,
            maxLines = 1,
            overflow = TextOverflow.MiddleEllipsis,
            modifier = Modifier.weight(1f)
        )
        // A draft kept by an earlier version did not say its size.
        if (file.size >
            0
        ) {
            Text(fileSize(file.size), style = Tracklet.type.caption, color = Tracklet.colors.textTertiary)
        }
    }
}

@Composable
private fun Removable(label: String, onRemove: () -> Unit, content: @Composable () -> Unit) {
    Row(Modifier.fillMaxWidth(), verticalAlignment = Alignment.CenterVertically) {
        Box(Modifier.weight(1f)) { content() }
        GlyphButton(TrackletIcons.Close, label, onRemove, tint = Tracklet.colors.textTertiary)
    }
}

@Composable
private fun Mark(image: ImageVector) {
    Icon(image, contentDescription = null, tint = Tracklet.colors.textTertiary, modifier = Modifier.size(18.dp))
}

@OptIn(ExperimentalMaterial3ExpressiveApi::class)
@Composable
private fun TeamChoice(state: NewIssueState, on: (NewIssueEvent) -> Unit) {
    var open by remember { mutableStateOf(false) }
    Box {
        FilledTonalButton(
            onClick = { open = true },
            shapes = ButtonDefaults.shapes(),
            modifier = Modifier.heightIn(min = Space.touch),
            colors = ButtonDefaults.filledTonalButtonColors(containerColor = Tracklet.colors.controlActive)
        ) {
            Text(
                state.team?.name ?: SharedWords.composeNoTeam,
                style = Tracklet.type.secondary,
                color = Tracklet.colors.text
            )
        }
        val teams = state.teams.map { team ->
            ScreenAction(team.name, { on(NewIssueEvent.TeamChosen(team)) }, checked = team.id == state.team?.id)
        }
        ActionMenu(teams, open) { open = false }
    }
}
