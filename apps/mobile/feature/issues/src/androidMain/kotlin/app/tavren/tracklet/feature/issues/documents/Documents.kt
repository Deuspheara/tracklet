/** Documents on a wide window: the list of them, and a page to read and to write. */
package app.tavren.tracklet.feature.issues.documents

import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.ColumnScope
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
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.foundation.text.BasicTextField
import androidx.compose.foundation.verticalScroll
import androidx.compose.material3.Icon
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.graphics.SolidColor
import androidx.compose.ui.platform.LocalDensity
import androidx.compose.ui.semantics.heading
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.dp
import androidx.lifecycle.compose.collectAsStateWithLifecycle
import app.tavren.tracklet.designsystem.Avatar
import app.tavren.tracklet.designsystem.CapsuleChoice
import app.tavren.tracklet.designsystem.DesktopBar
import app.tavren.tracklet.designsystem.ListBand
import app.tavren.tracklet.designsystem.ListLine
import app.tavren.tracklet.designsystem.LocalLook
import app.tavren.tracklet.designsystem.Look
import app.tavren.tracklet.designsystem.MarkupEditor
import app.tavren.tracklet.designsystem.Notice
import app.tavren.tracklet.designsystem.OnBack
import app.tavren.tracklet.designsystem.PageHeader
import app.tavren.tracklet.designsystem.PrimaryButton
import app.tavren.tracklet.designsystem.Refreshable
import app.tavren.tracklet.designsystem.RichText
import app.tavren.tracklet.designsystem.Screen
import app.tavren.tracklet.designsystem.ScreenAction
import app.tavren.tracklet.designsystem.ScreenActions
import app.tavren.tracklet.designsystem.ScreenHeader
import app.tavren.tracklet.designsystem.Space
import app.tavren.tracklet.designsystem.Tracklet
import app.tavren.tracklet.designsystem.WordButton
import app.tavren.tracklet.designsystem.bottomClearance
import app.tavren.tracklet.designsystem.generated.TrackletIcons
import app.tavren.tracklet.designsystem.laptopRefresh
import app.tavren.tracklet.designsystem.readingColumn
import app.tavren.tracklet.feature.issues.Narrow
import app.tavren.tracklet.model.Document
import app.tavren.tracklet.model.DocumentVersion
import app.tavren.tracklet.model.Person
import app.tavren.tracklet.presentation.SharedWords
import app.tavren.tracklet.presentation.ago
import app.tavren.tracklet.presentation.formatDay
import app.tavren.tracklet.presentation.message
import org.koin.compose.viewmodel.koinViewModel

/** What the documents' screens ask of their model. */
internal data class DocumentsActions(
    val show: (String?) -> Unit = {},
    val refresh: () -> Unit = {},
    val filter: (String?) -> Unit = {},
    val create: () -> Unit = {},
    val edit: () -> Unit = {},
    val retitle: (String) -> Unit = {},
    val type: (String) -> Unit = {},
    val mention: (Person) -> Unit = {},
    val save: () -> Unit = {},
    val cancel: () -> Unit = {},
    val archive: () -> Unit = {},
    val panel: (DocPanel?) -> Unit = {},
    val compose: (Passage?, String?) -> Unit = { _, _ -> },
    val cancelComposing: () -> Unit = {},
    val send: (String) -> Unit = {},
    val resolve: (String, Boolean) -> Unit = { _, _ -> },
    val preview: (String?) -> Unit = {},
    val restore: () -> Unit = {}
)

/** The documents of the workspace. */
@Composable
fun DocumentsScreen(model: DocumentsViewModel = koinViewModel()) {
    val state by model.state.collectAsStateWithLifecycle()
    val actions = remember(model) {
        DocumentsActions(
            model::show, model::refresh, model::filter, model::create, model::edit, model::retitle,
            model::type, model::mention, model::save, model::cancel, model::archive, model::panel, model::compose,
            model::cancelComposing, model::send, model::resolve, model::preview, model::restore
        )
    }
    DocumentsContent(state, actions)
}

@Composable
internal fun DocumentsContent(state: DocumentsState, actions: DocumentsActions) {
    val document = state.opened
    Screen {
        if (document != null) OnBack { actions.show(null) }
        Column(Modifier.fillMaxSize()) {
            if (document == null) DocumentList(state, actions) else DocumentPage(state, document, actions)
        }
    }
}

@Composable
private fun DocumentList(state: DocumentsState, actions: DocumentsActions) {
    ScreenHeader(SharedWords.navDocuments, TrackletIcons.File) {
        ScreenActions(
            primary = ScreenAction(SharedWords.documentsNew, actions.create, TrackletIcons.Plus),
            menu = laptopRefresh(actions.refresh)
        )
    }
    val choices =
        listOf<Pair<String?, String>>(null to SharedWords.foundAll) + state.teams.map { (id, name) -> id to name }
    if (LocalLook.current == Look.Desktop) {
        // A laptop also narrows to the workspace's own, which no team has.
        if (state.teams.isNotEmpty()) {
            val places = choices.take(1) + (WORKSPACE_ONLY to SharedWords.navWorkspace) + choices.drop(1)
            DesktopBar { CapsuleChoice(places, state.team, actions.filter) }
        }
    } else if (state.teams.size > 1) {
        Box(Modifier.padding(horizontal = Space.screen, vertical = Space.sm)) {
            CapsuleChoice(choices, state.team, actions.filter)
        }
    }
    val failure = state.failure
    val listed = state.listed
    when {
        state.documents.isEmpty() && state.loading -> Notice(SharedWords.documentsLoading, loading = true)

        state.documents.isEmpty() && failure != null -> Notice(failure.message()) {
            WordButton(SharedWords.listRetry, actions.refresh)
        }

        listed.isEmpty() -> Notice(SharedWords.documentsEmpty, SharedWords.documentsEmptyDetail) {
            WordButton(SharedWords.documentsNew, actions.create)
        }

        else -> Refreshable(false, actions.refresh, Modifier.fillMaxSize()) {
            // A laptop groups them by where they live.
            val table = LocalLook.current == Look.Desktop
            val groups = if (table) listed.groupBy { state.place(it) } else mapOf("" to listed)
            LazyColumn(Modifier.fillMaxSize(), contentPadding = PaddingValues(bottom = bottomClearance())) {
                groups.forEach { (place, documents) ->
                    if (table) item(key = "place-$place") { ListBand(place, documents.size) }
                    items(documents, key = { it.id }) { document ->
                        DocumentRow(state, document) { actions.show(document.id) }
                    }
                }
            }
        }
    }
}

@Composable
private fun DocumentRow(state: DocumentsState, document: Document, onClick: () -> Unit) {
    if (LocalLook.current == Look.Desktop) {
        ListLine(onClick) {
            Icon(TrackletIcons.File, null, Modifier.size(16.dp), tint = Tracklet.colors.textSecondary)
            Text(
                document.title.ifEmpty { SharedWords.documentsUntitled },
                Modifier.weight(1f),
                style = Tracklet.type.body,
                color = Tracklet.colors.text,
                maxLines = 1
            )
            if (document.template) {
                Text(
                    SharedWords.documentsTemplate,
                    style = Tracklet.type.caption,
                    color = Tracklet.colors.textTertiary
                )
            }
            Text(ago(document.createdAt), style = Tracklet.type.caption, color = Tracklet.colors.textTertiary)
            state.people.firstOrNull { it.id == document.creatorId }?.let { Avatar(it, size = 20.dp) }
        }
        return
    }
    val line = Modifier
        .fillMaxWidth()
        .clickable(onClick = onClick)
        .padding(horizontal = Space.screen, vertical = Space.md)
        .semantics(mergeDescendants = true) {}
    // At large text a title has little of the line left to itself: it takes more lines.
    val large = LocalDensity.current.fontScale > 1.3f
    val title = @Composable { modifier: Modifier, lines: Int ->
        Text(
            document.title.ifEmpty { SharedWords.documentsUntitled },
            modifier,
            style = Tracklet.type.body,
            color = Tracklet.colors.text,
            maxLines = lines,
            overflow = TextOverflow.Ellipsis
        )
    }
    val facts = @Composable {
        if (document.template) {
            Text(
                SharedWords.documentsTemplate,
                style = Tracklet.type.caption,
                color = Tracklet.colors.textTertiary
            )
        }
        Text(state.place(document), style = Tracklet.type.caption, color = Tracklet.colors.textSecondary)
        Text(
            formatDay(document.createdAt / MILLIS_A_DAY),
            style = Tracklet.type.caption,
            color = Tracklet.colors.textTertiary
        )
    }
    // On a phone's width the place and the date would leave the title no room: they go under it.
    Narrow { narrow ->
        if (narrow) {
            Column(line, verticalArrangement = Arrangement.spacedBy(Space.xs)) {
                title(Modifier, if (large) 3 else 2)
                FlowRow(horizontalArrangement = Arrangement.spacedBy(Space.md)) { facts() }
            }
        } else {
            Row(
                line,
                horizontalArrangement = Arrangement.spacedBy(Space.md),
                verticalAlignment = Alignment.CenterVertically
            ) {
                title(Modifier.weight(1f), if (large) 3 else 1)
                facts()
            }
        }
    }
}

@Composable
private fun ColumnScope.DocumentPage(state: DocumentsState, document: Document, actions: DocumentsActions) {
    val writing = state.edit
    val menu = listOf(
        ScreenAction(SharedWords.documentsEdit, actions.edit, TrackletIcons.Compose),
        ScreenAction(SharedWords.documentsComments, { actions.panel(DocPanel.Comments) }, TrackletIcons.Comment),
        ScreenAction(SharedWords.documentsVersions, { actions.panel(DocPanel.Versions) }, TrackletIcons.Clock),
        ScreenAction(SharedWords.listRefresh, actions.refresh, TrackletIcons.Cycle),
        ScreenAction(SharedWords.rowArchive, actions.archive, TrackletIcons.Archive)
    )
    PageHeader(document.title.ifEmpty { SharedWords.documentsUntitled }, { actions.show(null) }, TrackletIcons.File) {
        if (writing == null) {
            ScreenActions(primary = menu.first(), menu = menu)
        } else {
            Row(
                horizontalArrangement = Arrangement.spacedBy(Space.xs),
                verticalAlignment = Alignment.CenterVertically
            ) {
                WordButton(SharedWords.viewCancel, actions.cancel, quiet = true)
                WordButton(
                    if (writing.saving) SharedWords.describeSaving else SharedWords.describeSave,
                    actions.save,
                    enabled = !writing.saving
                )
            }
        }
    }
    // A laptop always has the rail, on its comments until the versions are asked for.
    val desktop = LocalLook.current == Look.Desktop
    LaunchedEffect(document.id, state.panel) {
        if (desktop && state.panel == null) actions.panel(DocPanel.Comments)
    }
    val panel = state.panel ?: DocPanel.Comments.takeIf { desktop }
    Narrow(Modifier.fillMaxSize()) { narrow ->
        Row(Modifier.fillMaxSize()) {
            // A phone has room for one: the page, or what is said about it. A version being read is the page.
            val covered = narrow && panel != null && writing == null && state.preview == null
            if (covered) OnBack { actions.panel(null) }
            if (narrow && state.preview != null) OnBack { actions.preview(null) }
            if (!covered) {
                Column(
                    Modifier
                        .weight(1f)
                        .fillMaxHeight()
                        .verticalScroll(rememberScrollState())
                        .readingColumn()
                        .padding(start = Space.screen, end = Space.screen, bottom = bottomClearance())
                        .widthIn(max = MEASURE),
                    verticalArrangement = Arrangement.spacedBy(Space.md)
                ) {
                    Text(state.place(document), style = Tracklet.type.caption, color = Tracklet.colors.textTertiary)
                    val version = state.preview
                    when {
                        writing != null -> Editing(state, writing, actions)

                        version != null -> Previewing(state, version, actions)

                        else -> {
                            Text(
                                document.title.ifEmpty { SharedWords.documentsUntitled },
                                style = Tracklet.type.title,
                                color = Tracklet.colors.text
                            )
                            RichText(document.text.lines, Modifier.fillMaxWidth())
                        }
                    }
                }
            }
            if (writing == null && (!narrow || covered)) {
                when (panel) {
                    DocPanel.Comments -> CommentsPanel(state, document, actions, covered)
                    DocPanel.Versions -> VersionsPanel(state, actions, covered)
                    null -> Unit
                }
            }
        }
    }
}

@Composable
private fun Editing(state: DocumentsState, writing: DocumentEdit, actions: DocumentsActions) {
    writing.failure?.let {
        Text(
            SharedWords.documentsNotSaved(it.message()),
            style = Tracklet.type.secondary,
            color = Tracklet.colors.danger
        )
    }
    if (writing.conflict) {
        Text(
            SharedWords.documentsConflict,
            style = Tracklet.type.secondary,
            color = Tracklet.colors.warn
        )
    }
    TitleField(writing.title, actions.retitle)
    MarkupEditor(
        writing.text,
        actions.type,
        SharedWords.documentsWrite,
        state.people.filter { it.isMember },
        actions.mention,
        modifier = Modifier.fillMaxWidth().padding(bottom = Space.xl)
    )
}

/** The text of a kept version, in place of the document's, with the way back and the way to restore it. */
@Composable
private fun Previewing(state: DocumentsState, version: DocumentVersion, actions: DocumentsActions) {
    Row(
        Modifier.fillMaxWidth().clip(RoundedCornerShape(Space.md)).background(Tracklet.colors.card).padding(Space.md),
        horizontalArrangement = Arrangement.spacedBy(Space.sm),
        verticalAlignment = Alignment.CenterVertically
    ) {
        Text(
            SharedWords.documentsVersionBy(state.author(version.authorId), formatDay(version.createdAt / MILLIS_A_DAY)),
            Modifier.weight(1f),
            style = Tracklet.type.secondary,
            color = Tracklet.colors.text
        )
        WordButton(SharedWords.documentsBackToNow, { actions.preview(null) }, quiet = true)
        WordButton(SharedWords.pageRestore, actions.restore)
    }
    Text(
        version.title.ifEmpty {
            SharedWords.documentsUntitled
        },
        style = Tracklet.type.title,
        color = Tracklet.colors.text
    )
    RichText(version.text.lines, Modifier.fillMaxWidth())
}

@Composable
private fun Rail(
    panel: DocPanel,
    actions: DocumentsActions,
    whole: Boolean,
    content: @Composable ColumnScope.() -> Unit
) {
    val desktop = LocalLook.current == Look.Desktop
    Column(
        Modifier
            .then(if (whole) Modifier.fillMaxWidth() else Modifier.width(RAIL_WIDTH))
            .fillMaxHeight()
            .background(Tracklet.colors.card)
            .verticalScroll(rememberScrollState())
            .padding(start = Space.lg, top = Space.lg, end = Space.lg, bottom = bottomClearance()),
        verticalArrangement = Arrangement.spacedBy(Space.md)
    ) {
        if (desktop) {
            CapsuleChoice(
                listOf(
                    DocPanel.Comments to SharedWords.documentsComments,
                    DocPanel.Versions to SharedWords.documentsVersions
                ),
                panel
            ) {
                if (it != panel) actions.panel(it)
            }
        }
        // Alone on a phone, the panel needs its own way back to the page.
        if (whole) WordButton(SharedWords.viewClose, { actions.panel(null) }, quiet = true)
        content()
    }
}

@Composable
private fun VersionsPanel(state: DocumentsState, actions: DocumentsActions, whole: Boolean) {
    Rail(DocPanel.Versions, actions, whole) {
        if (LocalLook.current != Look.Desktop) {
            Text(
                SharedWords.documentsVersions,
                Modifier.semantics { heading() },
                style = Tracklet.type.bodyStrong,
                color = Tracklet.colors.text
            )
        }
        when {
            state.panelLoading -> Text(
                SharedWords.pageLoading,
                style = Tracklet.type.caption,
                color = Tracklet.colors.textTertiary
            )

            state.versions.isEmpty() ->
                Text(
                    SharedWords.documentsNoVersions,
                    style = Tracklet.type.caption,
                    color = Tracklet.colors.textTertiary
                )

            else -> state.versions.forEach { version ->
                val chosen = version.id == state.previewing
                Column(
                    Modifier
                        .fillMaxWidth()
                        .clip(RoundedCornerShape(Space.sm))
                        .background(if (chosen) Tracklet.colors.controlActive else Tracklet.colors.card)
                        .clickable { actions.preview(version.id.takeIf { !chosen }) }
                        .padding(Space.sm)
                ) {
                    Text(
                        version.title.ifEmpty { SharedWords.documentsUntitled },
                        style = Tracklet.type.secondary,
                        color = Tracklet.colors.text,
                        maxLines = 1
                    )
                    Text(
                        "${state.author(version.authorId)}, ${formatDay(version.createdAt / MILLIS_A_DAY)}",
                        style = Tracklet.type.caption,
                        color = Tracklet.colors.textSecondary
                    )
                }
            }
        }
    }
}

@Composable
private fun CommentsPanel(state: DocumentsState, document: Document, actions: DocumentsActions, whole: Boolean) {
    Rail(DocPanel.Comments, actions, whole) {
        Row(horizontalArrangement = Arrangement.SpaceBetween, verticalAlignment = Alignment.CenterVertically) {
            if (LocalLook.current == Look.Desktop) {
                Box(Modifier.weight(1f))
            } else {
                Text(
                    SharedWords.documentsComments,
                    Modifier.weight(1f).semantics { heading() },
                    style = Tracklet.type.bodyStrong,
                    color = Tracklet.colors.text
                )
            }
            if (state.composing == null) WordButton(SharedWords.browseNew, { actions.compose(null, null) })
        }
        state.composing?.let { writing -> Composer(document, writing, actions) }
        when {
            state.panelLoading -> Text(
                SharedWords.pageLoading,
                style = Tracklet.type.caption,
                color = Tracklet.colors.textTertiary
            )

            state.threads.isEmpty() && state.composing == null ->
                Text(
                    SharedWords.documentsNoComments,
                    style = Tracklet.type.caption,
                    color = Tracklet.colors.textTertiary
                )

            else -> state.threads.forEach { thread -> ThreadCard(state, thread, actions) }
        }
    }
}

/** Pick the passage, then write. */
@Composable
private fun Composer(document: Document, writing: Composing, actions: DocumentsActions) {
    val passage = writing.passage
    if (passage == null && writing.parent == null) {
        Text(SharedWords.documentsChoosePassage, style = Tracklet.type.secondary, color = Tracklet.colors.textSecondary)
        document.passages().forEach { choice ->
            Text(
                choice.quote,
                Modifier.fillMaxWidth().clickable { actions.compose(choice, null) }.padding(vertical = Space.xs),
                style = Tracklet.type.caption,
                color = Tracklet.colors.text,
                maxLines = 2
            )
        }
        WordButton(SharedWords.viewCancel, actions.cancelComposing, quiet = true)
        return
    }
    passage?.let { Quote(it.quote) }
    var body by remember { mutableStateOf("") }
    Box(
        Modifier.fillMaxWidth().clip(RoundedCornerShape(Space.md)).background(Tracklet.colors.input).padding(Space.md)
    ) {
        BasicTextField(
            body,
            { body = it },
            Modifier.fillMaxWidth(),
            textStyle = Tracklet.type.secondary.copy(color = Tracklet.colors.text),
            cursorBrush = SolidColor(Tracklet.colors.accent),
            decorationBox = { field ->
                if (body.isEmpty()) {
                    Text(
                        if (writing.parent == null) SharedWords.documentsCommentPlaceholder else SharedWords.pageReply,
                        style = Tracklet.type.secondary,
                        color = Tracklet.colors.textTertiary
                    )
                }
                field()
            }
        )
    }
    Row(horizontalArrangement = Arrangement.spacedBy(Space.sm)) {
        PrimaryButton(SharedWords.documentsSend, { actions.send(body) }, enabled = body.isNotBlank())
        WordButton(SharedWords.viewCancel, actions.cancelComposing, quiet = true)
    }
}

@Composable
private fun Quote(words: String) {
    Text(
        "“$words”",
        Modifier.fillMaxWidth().clip(
            RoundedCornerShape(Space.sm)
        ).background(Tracklet.colors.controlActive).padding(Space.sm),
        style = Tracklet.type.caption,
        color = Tracklet.colors.textSecondary,
        maxLines = 3
    )
}

@Composable
private fun ThreadCard(state: DocumentsState, thread: DocThread, actions: DocumentsActions) {
    val settled = thread.root.resolvedAt != null
    Column(
        Modifier
            .fillMaxWidth()
            .clip(RoundedCornerShape(Space.md))
            .border(1.dp, Tracklet.colors.borderStrong, RoundedCornerShape(Space.md))
            .padding(Space.md),
        verticalArrangement = Arrangement.spacedBy(Space.xs)
    ) {
        if (thread.root.quote.isNotEmpty()) Quote(thread.root.quote)
        (listOf(thread.root) + thread.replies).forEach { comment ->
            Text(state.author(comment.authorId), style = Tracklet.type.caption, color = Tracklet.colors.textTertiary)
            Text(
                comment.body,
                style = Tracklet.type.secondary,
                color = if (settled) Tracklet.colors.textSecondary else Tracklet.colors.text
            )
        }
        Row(horizontalArrangement = Arrangement.spacedBy(Space.sm), verticalAlignment = Alignment.CenterVertically) {
            WordButton(SharedWords.pageReply, { actions.compose(null, thread.root.id) }, quiet = true)
            WordButton(if (settled) SharedWords.documentsReopen else SharedWords.documentsResolve, {
                actions.resolve(thread.root.id, !settled)
            }, quiet = true)
            if (settled) {
                Text(
                    SharedWords.documentsResolved,
                    style = Tracklet.type.caption,
                    color = Tracklet.colors.textTertiary
                )
            }
        }
    }
}

@Composable
private fun TitleField(title: String, onChange: (String) -> Unit) {
    BasicTextField(
        title,
        onChange,
        Modifier.fillMaxWidth(),
        singleLine = true,
        textStyle = Tracklet.type.title.copy(color = Tracklet.colors.text),
        cursorBrush = SolidColor(Tracklet.colors.accent),
        decorationBox = { field ->
            if (title.isEmpty()) {
                Text(
                    SharedWords.chooseTitle,
                    style = Tracklet.type.title,
                    color = Tracklet.colors.textTertiary
                )
            }
            field()
        }
    )
}

private val MEASURE = 720.dp
private val RAIL_WIDTH = 300.dp
private const val MILLIS_A_DAY = 86_400_000L
