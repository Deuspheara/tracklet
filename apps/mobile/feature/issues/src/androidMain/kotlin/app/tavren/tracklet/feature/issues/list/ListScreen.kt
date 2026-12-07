package app.tavren.tracklet.feature.issues.list

import androidx.compose.foundation.layout.Spacer
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.remember
import androidx.compose.ui.Modifier
import androidx.lifecycle.Lifecycle
import androidx.lifecycle.compose.LifecycleEventEffect
import androidx.lifecycle.compose.collectAsStateWithLifecycle
import app.tavren.tracklet.designsystem.DesktopBar
import app.tavren.tracklet.designsystem.DesktopButton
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

/** A list's tabs, and on a laptop the bar they share with Filter and Display. */
@Composable
internal fun ViewBar(actions: IssueListActions, narrows: Boolean, tabs: @Composable () -> Unit) {
    if (LocalLook.current != Look.Desktop) return tabs()
    DesktopBar {
        tabs()
        Spacer(Modifier.weight(1f))
        if (narrows) {
            DesktopButton({ actions.show(ListOverlay.Filter) }, label = "Filter", glyph = TrackletIcons.Filter)
        }
        DesktopButton({ actions.show(ListOverlay.Display) }, label = "Display", glyph = TrackletIcons.List)
    }
}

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
                val desktop = LocalLook.current == Look.Desktop
                ScreenActions(
                    primary = ScreenAction("New issue", actions.compose, TrackletIcons.Compose, short = "New"),
                    menu = listOfNotNull(
                        ScreenAction("Display options", { actions.show(ListOverlay.Display) }, TrackletIcons.List)
                            .takeUnless { desktop },
                        ScreenAction("Filter", { actions.show(ListOverlay.Filter) }, TrackletIcons.Filter)
                            .takeIf { state.narrows && !desktop },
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
            if (LocalLook.current == Look.Desktop) ViewBar(actions, state.narrows) {}
            IssueListBody(state, actions)
        }
        BulkBar(state, actions)
        IssueListOverlay(state, actions)
    }
}
