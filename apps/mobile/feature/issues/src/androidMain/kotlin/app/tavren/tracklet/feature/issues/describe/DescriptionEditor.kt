package app.tavren.tracklet.feature.issues.describe

import androidx.compose.foundation.background
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.imePadding
import androidx.compose.foundation.layout.navigationBarsPadding
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.foundation.verticalScroll
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.semantics.heading
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.unit.dp
import androidx.lifecycle.compose.collectAsStateWithLifecycle
import app.tavren.tracklet.designsystem.CoversScreen
import app.tavren.tracklet.designsystem.MarkupEditor
import app.tavren.tracklet.designsystem.RichText
import app.tavren.tracklet.designsystem.Rising
import app.tavren.tracklet.designsystem.Screen
import app.tavren.tracklet.designsystem.ScreenLoading
import app.tavren.tracklet.designsystem.Space
import app.tavren.tracklet.designsystem.Tracklet
import app.tavren.tracklet.designsystem.WordButton
import app.tavren.tracklet.designsystem.backShrinks
import app.tavren.tracklet.presentation.SharedWords
import app.tavren.tracklet.presentation.message
import org.koin.compose.viewmodel.koinViewModel
import org.koin.core.parameter.parametersOf

/** The editor of an issue's description, over its page. */
@Composable
internal fun DescriptionEditor(
    name: String,
    onClose: () -> Unit,
    model: DescriptionViewModel = koinViewModel(key = "describe-$name") { parametersOf(name) }
) {
    LaunchedEffect(model) { model.open() }
    val state by model.state.collectAsStateWithLifecycle()
    LaunchedEffect(state.done) { if (state.done) onClose() }
    CoversScreen()
    val back = backShrinks(onBack = model::close)
    Rising { DescriptionContent(state, model, back) }
}

@Composable
internal fun DescriptionContent(state: DescriptionState, actions: DescriptionActions, back: Modifier = Modifier) {
    Screen(back.fillMaxSize()) {
        Column(Modifier.fillMaxSize().navigationBarsPadding().imePadding()) {
            Row(
                Modifier.fillMaxWidth().padding(horizontal = Space.sm, vertical = Space.xs),
                horizontalArrangement = Arrangement.SpaceBetween,
                verticalAlignment = Alignment.CenterVertically
            ) {
                WordButton(SharedWords.describeClose, actions::close, quiet = true)
                Text(
                    SharedWords.versionTitle,
                    style = Tracklet.type.bodyStrong,
                    color = Tracklet.colors.text,
                    modifier = Modifier.semantics { heading() }
                )
                WordButton(
                    if (state.saving) SharedWords.describeSaving else SharedWords.describeSave,
                    actions::save,
                    // A conflict is settled by its own choices.
                    enabled = state.text != null && !state.saving && state.theirs == null
                )
            }
            state.theirs?.let { Conflict(it, actions) }
            if (state.restored && state.theirs == null) {
                Banner(SharedWords.describeKept) { WordButton(SharedWords.describeDiscard, actions::discard) }
            }
            state.failure?.let {
                Text(
                    SharedWords.describeNotSaved(it.message()),
                    style = Tracklet.type.secondary,
                    color = Tracklet.colors.danger,
                    modifier = Modifier.padding(horizontal = Space.screen, vertical = Space.xs)
                )
            }
            val text = state.text
            if (text == null) {
                Box(Modifier.fillMaxSize(), contentAlignment = Alignment.Center) {
                    ScreenLoading(SharedWords.describeOpening)
                }
                return@Column
            }
            MarkupEditor(
                text,
                actions::type,
                SharedWords.pageAddDescription,
                state.people,
                actions::mention,
                modifier = Modifier.weight(1f).padding(horizontal = Space.screen),
                fieldModifier = Modifier.weight(1f, fill = true)
            )
        }
    }
}

@Composable
private fun Banner(words: String, actions: @Composable () -> Unit) {
    Column(
        Modifier
            .fillMaxWidth()
            .padding(horizontal = Space.md, vertical = Space.xs)
            .background(Tracklet.colors.controlActive, RoundedCornerShape(14.dp))
            .padding(horizontal = Space.md, vertical = Space.sm)
    ) {
        Text(words, style = Tracklet.type.secondary, color = Tracklet.colors.text)
        Row(horizontalArrangement = Arrangement.spacedBy(Space.sm)) { actions() }
    }
}

/** Someone else saved meanwhile: what is written is kept, and the writer chooses. */
@Composable
private fun Conflict(theirs: app.tavren.tracklet.model.Description, actions: DescriptionActions) {
    var shown by remember { mutableStateOf(false) }
    Banner(SharedWords.describeConflict) {
        WordButton(SharedWords.describeKeepMine, actions::replaceTheirs)
        WordButton(SharedWords.describeTakeTheirs, actions::takeTheirs)
        WordButton(if (shown) SharedWords.describeHideTheirs else SharedWords.describeSeeTheirs, {
            shown = !shown
        }, quiet = true)
    }
    if (shown) {
        Column(
            Modifier
                .fillMaxWidth()
                .heightIn(max = 220.dp)
                .verticalScroll(rememberScrollState())
                .padding(horizontal = Space.screen)
        ) { RichText(theirs.lines, style = Tracklet.type.secondary) }
    }
}
