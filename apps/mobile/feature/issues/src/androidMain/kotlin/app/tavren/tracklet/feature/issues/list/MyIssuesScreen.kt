package app.tavren.tracklet.feature.issues.list

import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.remember
import androidx.compose.runtime.staticCompositionLocalOf
import androidx.lifecycle.Lifecycle
import androidx.lifecycle.compose.LifecycleEventEffect
import androidx.lifecycle.compose.collectAsStateWithLifecycle
import app.tavren.tracklet.designsystem.CapsuleChoice
import app.tavren.tracklet.designsystem.DesktopButton
import app.tavren.tracklet.designsystem.LocalLook
import app.tavren.tracklet.designsystem.Look
import app.tavren.tracklet.designsystem.Screen
import app.tavren.tracklet.designsystem.ScreenAction
import app.tavren.tracklet.designsystem.ScreenActions
import app.tavren.tracklet.designsystem.ScreenHeader
import app.tavren.tracklet.designsystem.generated.TrackletIcons
import app.tavren.tracklet.model.MyIssuesFilter
import app.tavren.tracklet.presentation.SharedWords
import app.tavren.tracklet.presentation.label
import org.koin.compose.viewmodel.koinViewModel
import org.koin.core.parameter.parametersOf

/** Where a laptop's bell leads; null where there is none. */
val LocalNotifications = staticCompositionLocalOf<(() -> Unit)?> { null }

@Composable
fun MyIssuesScreen(
    onOpen: (id: String) -> Unit,
    onCompose: () -> Unit,
    model: IssueListViewModel = koinViewModel { parametersOf(ListSubject.Mine) }
) {
    val state by model.state.collectAsStateWithLifecycle()
    LifecycleEventEffect(Lifecycle.Event.ON_RESUME) { model.shown() }
    MyIssuesContent(state, remember(model, onOpen, onCompose) { model.actions(onOpen, onCompose) })
}

@Composable
internal fun MyIssuesContent(state: IssueListState, actions: IssueListActions) {
    // The cards cover the whole screen, so they are drawn after it.
    ListInput(actions, board = state.onBoard()) {
        Screen {
            ScreenHeader(SharedWords.navMyIssues, TrackletIcons.MyIssues) {
                val desktop = LocalLook.current == Look.Desktop
                val notifications = LocalNotifications.current
                if (desktop && notifications != null) {
                    DesktopButton(notifications, glyph = TrackletIcons.Bell, name = SharedWords.listNotifications)
                }
                ScreenActions(
                    primary = ScreenAction(
                        SharedWords.navNewIssue,
                        actions.compose,
                        TrackletIcons.Compose,
                        short = SharedWords.listNewShort
                    ),
                    // A laptop has Display and Filter in the bar below.
                    menu = listOfNotNull(
                        ScreenAction(SharedWords.listDisplayOptions, {
                            actions.show(ListOverlay.Display)
                        }, TrackletIcons.List)
                            .takeUnless { desktop },
                        ScreenAction(SharedWords.listFilter, { actions.show(ListOverlay.Filter) }, TrackletIcons.Filter)
                            .takeUnless { desktop },
                        state.insightsAction(actions).takeIf { LocalLook.current != Look.Phone },
                        ScreenAction(SharedWords.listRefresh, actions.refresh, TrackletIcons.Cycle)
                    )
                )
            }
            ViewBar(actions, narrows = true) {
                CapsuleChoice(
                    MyIssuesFilter.entries.map { it to it.label() },
                    selected = state.filter,
                    onSelect = actions.choose
                )
            }
            // In your own list the assignee is always you; a laptop's row has room to say so, as the desktop's.
            IssueListBody(
                state,
                actions,
                assignees =
                    state.filter != MyIssuesFilter.Assigned || LocalLook.current == Look.Desktop
            )
        }
        BulkBar(state, actions)
        IssueListOverlay(state, actions)
    }
}
