package app.tavren.tracklet.shared

import androidx.compose.animation.AnimatedContent
import androidx.compose.animation.EnterExitState
import androidx.compose.animation.core.animateFloat
import androidx.compose.animation.core.tween
import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberUpdatedState
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.unit.dp
import androidx.lifecycle.compose.collectAsStateWithLifecycle
import androidx.lifecycle.viewmodel.navigation3.rememberViewModelStoreNavEntryDecorator
import androidx.navigation3.runtime.NavEntry
import androidx.navigation3.runtime.NavKey
import androidx.navigation3.runtime.entryProvider
import androidx.navigation3.runtime.rememberDecoratedNavEntries
import androidx.navigation3.runtime.rememberSaveableStateHolderNavEntryDecorator
import androidx.navigation3.ui.LocalNavAnimatedContentScope
import androidx.navigation3.ui.NavDisplay
import androidx.navigationevent.NavigationEvent
import app.tavren.tracklet.data.BrowseRepository
import app.tavren.tracklet.data.LinkInbox
import app.tavren.tracklet.data.SessionRepository
import app.tavren.tracklet.designsystem.BackEasing
import app.tavren.tracklet.designsystem.PAGE_MILLIS
import app.tavren.tracklet.designsystem.Tracklet
import app.tavren.tracklet.designsystem.backShape
import app.tavren.tracklet.designsystem.pageBack
import app.tavren.tracklet.designsystem.pageForward
import app.tavren.tracklet.designsystem.pagePredictiveBack
import app.tavren.tracklet.designsystem.tabChange
import app.tavren.tracklet.feature.browse.BrowseScreen
import app.tavren.tracklet.feature.browse.BrowseSection
import app.tavren.tracklet.feature.inbox.InboxScreen
import app.tavren.tracklet.feature.issues.list.ListRoutes
import app.tavren.tracklet.feature.issues.list.ListScreen
import app.tavren.tracklet.feature.issues.list.ListSubject
import app.tavren.tracklet.feature.issues.list.MyIssuesScreen
import app.tavren.tracklet.feature.issues.page.IssuePageRoutes
import app.tavren.tracklet.feature.issues.page.IssuePageScreen
import app.tavren.tracklet.feature.issues.project.ProjectScreen
import app.tavren.tracklet.feature.search.SearchScreen
import app.tavren.tracklet.model.AppLink
import app.tavren.tracklet.model.FavoriteKind
import kotlinx.coroutines.flow.filterIsInstance
import kotlinx.coroutines.flow.map
import org.koin.compose.koinInject

/** The screens of a tab's stack, each keeping its state while it is not shown. */
@Composable
fun rememberTabEntries(stack: TabStack, onCompose: () -> Unit): List<NavEntry<NavKey>> = rememberDecoratedNavEntries(
    backStack = stack.keys,
    entryDecorators = listOf(
        rememberSaveableStateHolderNavEntryDecorator(),
        rememberViewModelStoreNavEntryDecorator()
    ),
    entryProvider = entryProvider {
        entry<Route.Root> { route -> Leaving { FirstScreen(route.tab, stack, onCompose) } }
        entry<Route.Page> { route -> Leaving { Opened(route, stack, onCompose) } }
    }
)

@Composable
private fun FirstScreen(tab: AppTab, stack: TabStack, onCompose: () -> Unit) {
    val browse: @Composable (BrowseSection) -> Unit = { section ->
        BrowseScreen(section, onOpen = stack::open, onCompose = onCompose)
    }
    when (tab) {
        AppTab.Inbox -> InboxScreen(onOpen = stack::open, onCompose = onCompose)

        AppTab.MyIssues -> MyIssuesScreen(onOpen = stack::open, onCompose = onCompose)

        AppTab.Search -> SearchScreen(onOpen = stack::open, onCompose = onCompose)

        AppTab.Favorites -> browse(BrowseSection.Favorites)

        AppTab.Pinned -> {
            // Nothing is unpinned from here without another place to show: the favorites'.
            val pinned = pinnedProject()
            when {
                pinned == null -> Unit
                pinned.projectId == null -> browse(BrowseSection.Favorites)
                else -> ProjectScreen(pinned.projectId, ListRoutes(null, stack::open, onCompose))
            }
        }

        AppTab.Projects -> browse(BrowseSection.Projects)

        AppTab.Views -> browse(BrowseSection.Views)

        AppTab.Teams -> browse(BrowseSection.Teams)
    }
}

@Composable
private fun Opened(page: Route.Page, stack: TabStack, onCompose: () -> Unit) {
    val routes = ListRoutes(stack::back, stack::open, onCompose)
    when (page.kind) {
        FavoriteKind.Issue -> IssuePageScreen(page.id, IssuePageRoutes(stack::back, stack::open, onCompose))
        FavoriteKind.Project -> ProjectScreen(page.id, routes)
        FavoriteKind.Team -> ListScreen(ListSubject.Team(page.id), routes)
        FavoriteKind.View -> ListScreen(ListSubject.View(page.id), routes)
    }
}

/** The project in the bar; `projectId` is null when there is none. */
data class Pinned(val projectId: String?)

/** What is pinned to the bar; null until the phone has said. */
@Composable
fun pinnedProject(): Pinned? {
    val browse: BrowseRepository = koinInject()
    val pinned by remember(browse) { browse.pinned.map(::Pinned) }.collectAsStateWithLifecycle(null)
    return pinned
}

/** Opens what a link names on `stack`. `onFollow` lets the shell show that stack. */
@Composable
fun FollowPageLinks(stack: TabStack, onFollow: () -> Unit = {}) {
    val links: LinkInbox = koinInject()
    val session: SessionRepository = koinInject()
    val follow by rememberUpdatedState(onFollow)
    LaunchedEffect(stack.keys) {
        links.link.filterIsInstance<AppLink.Page>().collect { link ->
            val page = pageAskedBy(link, session) ?: return@collect
            if (page.kind == FavoriteKind.Issue) stack.open(page.id) else stack.open(page)
            follow()
            links.done(link)
        }
    }
}

/**
 * Shows the stack of the tab in front: pages slide over one another, the system's way back moves
 * them as Android moves its screens, and one tab gives way to another.
 */
@Composable
fun TabDisplay(stack: TabStack, entries: List<NavEntry<NavKey>>, modifier: Modifier = Modifier) {
    // What shows round a page as it shrinks away.
    Box(modifier.background(Tracklet.colors.window)) {
        // What each tab was last drawn from, for the one that is leaving.
        val drawn = remember { mutableMapOf<AppTab, Pair<TabStack, List<NavEntry<NavKey>>>>() }
        drawn[stack.tab] = stack to entries
        AnimatedContent(targetState = stack.tab, transitionSpec = { tabChange() }, label = "tab") { tab ->
            val (shown, pages) = if (tab == stack.tab) stack to entries else drawn.getValue(tab)
            NavDisplay(
                entries = pages,
                modifier = Modifier.fillMaxSize(),
                transitionSpec = { pageForward() },
                popTransitionSpec = { pageBack() },
                predictivePopTransitionSpec = { edge -> pagePredictiveBack(edge == NavigationEvent.EDGE_RIGHT) },
                onBack = { shown.back() }
            )
        }
        Messages()
    }
}

/** A page as it leaves: its corners round while it is on its way, and an edge sets it apart. */
@Composable
private fun Leaving(content: @Composable () -> Unit) {
    val far by LocalNavAnimatedContentScope.current.transition.animateFloat(
        transitionSpec = { tween(PAGE_MILLIS, easing = BackEasing) },
        label = "page leaving"
    ) { if (it == EnterExitState.PostExit) 1f else 0f }
    val edge = Tracklet.colors.borderStrong
    Box(
        if (far > 0f) {
            Modifier.fillMaxSize().clip(backShape(far)).border(1.dp, edge, backShape(far))
        } else {
            Modifier.fillMaxSize()
        }
    ) { content() }
}
