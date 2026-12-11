/** The draft of a new issue, as a page of a wide window: take it up or throw it away. */
package app.tavren.tracklet.feature.compose

import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.padding
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.remember
import androidx.compose.ui.Modifier
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.text.style.TextOverflow
import androidx.lifecycle.compose.collectAsStateWithLifecycle
import app.tavren.tracklet.designsystem.DesktopButton
import app.tavren.tracklet.designsystem.HoverRow
import app.tavren.tracklet.designsystem.LocalLook
import app.tavren.tracklet.designsystem.Look
import app.tavren.tracklet.designsystem.Notice
import app.tavren.tracklet.designsystem.Screen
import app.tavren.tracklet.designsystem.ScreenHeader
import app.tavren.tracklet.designsystem.Space
import app.tavren.tracklet.designsystem.Tracklet
import app.tavren.tracklet.designsystem.WordButton
import app.tavren.tracklet.designsystem.generated.TrackletIcons
import app.tavren.tracklet.presentation.SharedWords
import org.koin.compose.viewmodel.koinViewModel

/** `onOpen` takes the draft up in the sheet for a new issue. */
@Composable
fun DraftsScreen(onOpen: () -> Unit, model: DraftsViewModel = koinViewModel()) {
    val state by model.state.collectAsStateWithLifecycle()
    // Back from the sheet, the draft may be gone: look again whenever the page is shown.
    LaunchedEffect(model) { model.refresh() }
    DraftsContent(state, onOpen, model::discard)
}

@Composable
internal fun DraftsContent(state: DraftsState, onOpen: () -> Unit, onDiscard: () -> Unit) {
    Screen {
        Column(Modifier.fillMaxSize()) {
            ScreenHeader(SharedWords.navDrafts, TrackletIcons.Compose)
            val draft = state.draft
            when {
                state.loading -> Notice(SharedWords.pageLoading, loading = true)

                draft == null -> Notice(
                    SharedWords.draftsEmpty,
                    SharedWords.draftsEmptyDetail
                )

                LocalLook.current == Look.Desktop -> HoverRow(actions = {
                    DesktopButton(onOpen, label = SharedWords.draftsResume)
                    DesktopButton(onDiscard, label = SharedWords.describeDiscard)
                }) {
                    Text(
                        draft.issue.title.ifBlank { SharedWords.draftsUntitled },
                        style = Tracklet.type.body,
                        color = Tracklet.colors.text,
                        maxLines = 1
                    )
                    Text(
                        draft.description,
                        Modifier.weight(1f),
                        style = Tracklet.type.secondary,
                        color = Tracklet.colors.textTertiary,
                        maxLines = 1,
                        overflow = TextOverflow.Ellipsis
                    )
                }

                else -> Column(Modifier.fillMaxWidth().padding(horizontal = Space.screen, vertical = Space.md)) {
                    Column(
                        Modifier.semantics(mergeDescendants = true) {},
                        verticalArrangement = Arrangement.spacedBy(Space.xs)
                    ) {
                        Text(
                            draft.issue.title.ifBlank { SharedWords.draftsUntitled },
                            style = Tracklet.type.body,
                            color = Tracklet.colors.text,
                            maxLines = 2
                        )
                        if (draft.description.isNotBlank()) {
                            Text(
                                draft.description,
                                style = Tracklet.type.secondary,
                                color = Tracklet.colors.textSecondary,
                                maxLines = 3
                            )
                        }
                    }
                    Row(horizontalArrangement = Arrangement.spacedBy(Space.sm)) {
                        WordButton(SharedWords.navOpen, onOpen)
                        WordButton(SharedWords.describeDiscard, onDiscard, quiet = true)
                    }
                }
            }
        }
    }
}
