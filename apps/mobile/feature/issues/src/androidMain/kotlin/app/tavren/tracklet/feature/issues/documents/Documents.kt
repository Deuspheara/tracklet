/** Documents on a wide window: the list of them, and a page to read and to write. */
package app.tavren.tracklet.feature.issues.documents

import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.ColumnScope
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.widthIn
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.lazy.items
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.text.BasicTextField
import androidx.compose.foundation.verticalScroll
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.remember
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.graphics.SolidColor
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.unit.dp
import androidx.lifecycle.compose.collectAsStateWithLifecycle
import app.tavren.tracklet.designsystem.CapsuleChoice
import app.tavren.tracklet.designsystem.MarkupEditor
import app.tavren.tracklet.designsystem.Notice
import app.tavren.tracklet.designsystem.PageHeader
import app.tavren.tracklet.designsystem.Refreshable
import app.tavren.tracklet.designsystem.RichText
import app.tavren.tracklet.designsystem.Screen
import app.tavren.tracklet.designsystem.ScreenAction
import app.tavren.tracklet.designsystem.ScreenActions
import app.tavren.tracklet.designsystem.ScreenHeader
import app.tavren.tracklet.designsystem.Space
import app.tavren.tracklet.designsystem.Tracklet
import app.tavren.tracklet.designsystem.WordButton
import app.tavren.tracklet.designsystem.generated.TrackletIcons
import app.tavren.tracklet.model.Document
import app.tavren.tracklet.model.Person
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
    val archive: () -> Unit = {}
)

/** The documents of the workspace. */
@Composable
fun DocumentsScreen(model: DocumentsViewModel = koinViewModel()) {
    val state by model.state.collectAsStateWithLifecycle()
    val actions = remember(model) {
        DocumentsActions(
            model::show, model::refresh, model::filter, model::create, model::edit, model::retitle,
            model::type, model::mention, model::save, model::cancel, model::archive
        )
    }
    DocumentsContent(state, actions)
}

@Composable
internal fun DocumentsContent(state: DocumentsState, actions: DocumentsActions) {
    val document = state.opened
    Screen {
        Column(Modifier.fillMaxSize()) {
            if (document == null) DocumentList(state, actions) else DocumentPage(state, document, actions)
        }
    }
}

@Composable
private fun DocumentList(state: DocumentsState, actions: DocumentsActions) {
    ScreenHeader("Documents") {
        ScreenActions(primary = ScreenAction("New document", actions.create, TrackletIcons.Plus))
    }
    if (state.teams.size > 1) {
        Box(Modifier.padding(horizontal = Space.screen, vertical = Space.sm)) {
            val choices = listOf<Pair<String?, String>>(null to "All") + state.teams.map { (id, name) -> id to name }
            CapsuleChoice(choices, state.team, actions.filter)
        }
    }
    val failure = state.failure
    val listed = state.listed
    when {
        state.documents.isEmpty() && state.loading -> Notice("Loading documents…", loading = true)

        state.documents.isEmpty() && failure != null -> Notice(failure.message()) {
            WordButton("Try again", actions.refresh)
        }

        listed.isEmpty() -> Notice("No documents yet", "Write specs, notes and plans.") {
            WordButton("New document", actions.create)
        }

        else -> Refreshable(false, actions.refresh, Modifier.fillMaxSize()) {
            LazyColumn(Modifier.fillMaxSize()) {
                items(listed, key = {
                    it.id
                }) { document -> DocumentRow(state, document) { actions.show(document.id) } }
            }
        }
    }
}

@Composable
private fun DocumentRow(state: DocumentsState, document: Document, onClick: () -> Unit) {
    Row(
        Modifier
            .fillMaxWidth()
            .clickable(onClick = onClick)
            .padding(horizontal = Space.screen, vertical = Space.md)
            .semantics(mergeDescendants = true) {},
        horizontalArrangement = Arrangement.spacedBy(Space.md),
        verticalAlignment = Alignment.CenterVertically
    ) {
        Text(
            document.title.ifEmpty { "Untitled" },
            Modifier.weight(1f),
            style = Tracklet.type.body,
            color = Tracklet.colors.text,
            maxLines = 1
        )
        if (document.template) Text("Template", style = Tracklet.type.caption, color = Tracklet.colors.textTertiary)
        Text(state.place(document), style = Tracklet.type.caption, color = Tracklet.colors.textSecondary)
        Text(
            formatDay(document.createdAt / MILLIS_A_DAY),
            style = Tracklet.type.caption,
            color = Tracklet.colors.textTertiary
        )
    }
}

@Composable
private fun ColumnScope.DocumentPage(state: DocumentsState, document: Document, actions: DocumentsActions) {
    val writing = state.edit
    val menu = listOf(
        ScreenAction("Edit", actions.edit, TrackletIcons.Compose),
        ScreenAction("Refresh", actions.refresh, TrackletIcons.Cycle),
        ScreenAction("Archive", actions.archive, TrackletIcons.Archive)
    )
    PageHeader(document.title.ifEmpty { "Untitled" }, { actions.show(null) }, TrackletIcons.Issue) {
        if (writing == null) {
            ScreenActions(primary = menu.first(), menu = menu)
        } else {
            Row(
                horizontalArrangement = Arrangement.spacedBy(Space.xs),
                verticalAlignment = Alignment.CenterVertically
            ) {
                WordButton("Cancel", actions.cancel, quiet = true)
                WordButton(if (writing.saving) "Saving…" else "Save", actions.save, enabled = !writing.saving)
            }
        }
    }
    Column(
        Modifier
            .fillMaxSize()
            .verticalScroll(rememberScrollState())
            .padding(horizontal = Space.screen)
            .widthIn(max = MEASURE),
        verticalArrangement = Arrangement.spacedBy(Space.md)
    ) {
        Text(state.place(document), style = Tracklet.type.caption, color = Tracklet.colors.textTertiary)
        if (writing == null) {
            Text(
                document.title.ifEmpty { "Untitled" },
                style = Tracklet.type.title,
                color = Tracklet.colors.text
            )
            RichText(document.text.lines, Modifier.fillMaxWidth())
        } else {
            writing.failure?.let {
                Text("Not saved. ${it.message()}", style = Tracklet.type.secondary, color = Tracklet.colors.danger)
            }
            if (writing.conflict) {
                Text(
                    "Someone changed this text while you wrote. Saving replaces their change.",
                    style = Tracklet.type.secondary,
                    color = Tracklet.colors.warn
                )
            }
            TitleField(writing.title, actions.retitle)
            MarkupEditor(
                writing.text,
                actions.type,
                "Write…",
                state.people,
                actions.mention,
                modifier = Modifier.fillMaxWidth().padding(bottom = Space.xl)
            )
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
            if (title.isEmpty()) Text("Title", style = Tracklet.type.title, color = Tracklet.colors.textTertiary)
            field()
        }
    )
}

private val MEASURE = 720.dp
private const val MILLIS_A_DAY = 86_400_000L
