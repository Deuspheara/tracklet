package app.tavren.tracklet.feature.issues.list

import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.ui.Modifier
import androidx.lifecycle.Lifecycle
import androidx.lifecycle.compose.LifecycleEventEffect
import androidx.lifecycle.compose.collectAsStateWithLifecycle
import app.tavren.tracklet.designsystem.CapsuleChoice
import app.tavren.tracklet.designsystem.Screen
import app.tavren.tracklet.designsystem.ScreenAction
import app.tavren.tracklet.designsystem.ScreenActions
import app.tavren.tracklet.designsystem.ScreenHeader
import app.tavren.tracklet.designsystem.generated.TrackletIcons
import app.tavren.tracklet.model.MyIssuesFilter
import org.koin.compose.viewmodel.koinViewModel
import org.koin.core.parameter.parametersOf

@Composable
fun MyIssuesScreen(
    onOpen: (id: String) -> Unit,
    onCompose: () -> Unit,
    model: IssueListViewModel = koinViewModel { parametersOf(ListSubject.Mine) }
) {
    val state by model.state.collectAsStateWithLifecycle()
    LifecycleEventEffect(Lifecycle.Event.ON_RESUME) { model.shown() }
    MyIssuesContent(state, model.actions(onOpen, onCompose))
}

@Composable
internal fun MyIssuesContent(state: IssueListState, actions: IssueListActions) {
    // The cards cover the whole screen, so they are drawn after it.
    Box(Modifier.fillMaxSize()) {
        Screen {
            ScreenHeader("My issues") {
                ScreenActions(
                    primary = ScreenAction("New issue", actions.compose, TrackletIcons.Compose),
                    menu = listOf(
                        ScreenAction("Display options", { actions.show(ListOverlay.Display) }, TrackletIcons.List),
                        ScreenAction("Filter", { actions.show(ListOverlay.Filter) }, TrackletIcons.Filter),
                        ScreenAction("Refresh", actions.refresh, TrackletIcons.Cycle)
                    )
                )
            }
            CapsuleChoice(
                MyIssuesFilter.entries.map { it to it.name },
                selected = state.filter,
                onSelect = actions.choose
            )
            // In your own list the assignee is always you.
            IssueListBody(state, actions, assignees = state.filter != MyIssuesFilter.Assigned)
        }
        IssueListOverlay(state, actions)
    }
}
