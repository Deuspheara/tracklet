package app.tavren.tracklet.feature.issues.list

import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.remember
import androidx.lifecycle.Lifecycle
import androidx.lifecycle.compose.LifecycleEventEffect
import androidx.lifecycle.compose.collectAsStateWithLifecycle
import app.tavren.tracklet.designsystem.LocalLook
import app.tavren.tracklet.designsystem.Look
import app.tavren.tracklet.designsystem.PageHeader
import app.tavren.tracklet.designsystem.Screen
import app.tavren.tracklet.designsystem.ScreenAction
import app.tavren.tracklet.designsystem.ScreenActions
import app.tavren.tracklet.designsystem.generated.TrackletIcons
import org.koin.compose.viewmodel.koinViewModel
import org.koin.core.parameter.parametersOf

/** Where a page over a list leads. `back` is null where it is the first screen. */
data class ListRoutes(val back: (() -> Unit)?, val open: (id: String) -> Unit, val compose: () -> Unit)

/** The issues of a team or of a saved view. */
@Composable
fun ListScreen(
    subject: ListSubject,
    routes: ListRoutes,
    model: IssueListViewModel = koinViewModel { parametersOf(subject) }
) {
    val state by model.state.collectAsStateWithLifecycle()
    LifecycleEventEffect(Lifecycle.Event.ON_RESUME) { model.shown() }
    ListContent(subject, state, routes.back, remember(model, routes) { model.actions(routes.open, routes.compose) })
}

@Composable
internal fun ListContent(subject: ListSubject, state: IssueListState, back: (() -> Unit)?, actions: IssueListActions) {
    val noun = if (subject is ListSubject.View) "view" else "team"
    ListInput(actions, board = state.onBoard()) {
        Screen {
            PageHeader(state.title, back, glyph = if (noun == "view") TrackletIcons.Views else TrackletIcons.Teams) {
                ScreenActions(
                    primary = ScreenAction("New issue", actions.compose, TrackletIcons.Compose),
                    menu = listOfNotNull(
                        ScreenAction("Display options", { actions.show(ListOverlay.Display) }, TrackletIcons.List),
                        ScreenAction("Filter", { actions.show(ListOverlay.Filter) }, TrackletIcons.Filter)
                            .takeIf { state.narrows },
                        ScreenAction(
                            if (state.favorite) "Remove from favorites" else "Favorite $noun",
                            actions.favorite,
                            TrackletIcons.Star
                        ),
                        state.insightsAction(actions).takeIf { LocalLook.current != Look.Phone },
                        ScreenAction("Refresh", actions.refresh, TrackletIcons.Cycle)
                    )
                )
            }
            IssueListBody(state, actions)
        }
        BulkBar(state, actions)
        IssueListOverlay(state, actions)
    }
}
