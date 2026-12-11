package app.tavren.tracklet.shared

import androidx.compose.animation.AnimatedContent
import androidx.compose.animation.EnterExitState
import androidx.compose.animation.core.animateFloat
import androidx.compose.animation.core.tween
import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.material3.Text
import androidx.compose.material3.adaptive.ExperimentalMaterial3AdaptiveApi
import androidx.compose.material3.adaptive.layout.PaneScaffoldDirective
import androidx.compose.material3.adaptive.navigation.BackNavigationBehavior
import androidx.compose.material3.adaptive.navigation3.ListDetailSceneStrategy
import androidx.compose.material3.adaptive.navigation3.rememberListDetailSceneStrategy
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.SideEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberUpdatedState
import androidx.compose.runtime.saveable.rememberSaveable
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.unit.dp
import androidx.lifecycle.compose.collectAsStateWithLifecycle
import androidx.lifecycle.viewmodel.navigation3.rememberViewModelStoreNavEntryDecorator
import androidx.navigation3.runtime.NavEntry
import androidx.navigation3.runtime.NavKey
import androidx.navigation3.runtime.rememberDecoratedNavEntries
import androidx.navigation3.runtime.rememberSaveableStateHolderNavEntryDecorator
import androidx.navigation3.scene.SceneStrategy
import androidx.navigation3.scene.SinglePaneSceneStrategy
import androidx.navigation3.ui.LocalNavAnimatedContentScope
import androidx.navigation3.ui.NavDisplay
import androidx.navigationevent.NavigationEvent
import app.tavren.tracklet.data.BrowseRepository
import app.tavren.tracklet.data.LinkInbox
import app.tavren.tracklet.data.SessionRepository
import app.tavren.tracklet.designsystem.BackEasing
import app.tavren.tracklet.designsystem.CapsuleChoice
import app.tavren.tracklet.designsystem.DesktopBar
import app.tavren.tracklet.designsystem.LocalLook
import app.tavren.tracklet.designsystem.Look
import app.tavren.tracklet.designsystem.PAGE_MILLIS
import app.tavren.tracklet.designsystem.Tracklet
import app.tavren.tracklet.designsystem.backShape
import app.tavren.tracklet.designsystem.pageBack
import app.tavren.tracklet.designsystem.pageForward
import app.tavren.tracklet.designsystem.pagePredictiveBack
import app.tavren.tracklet.designsystem.tabChange
import app.tavren.tracklet.feature.browse.BrowseScreen
import app.tavren.tracklet.feature.browse.BrowseSection
import app.tavren.tracklet.feature.compose.DraftsScreen
import app.tavren.tracklet.feature.inbox.InboxScreen
import app.tavren.tracklet.feature.issues.agent.AgentScreen
import app.tavren.tracklet.feature.issues.archive.ArchiveScreen
import app.tavren.tracklet.feature.issues.csvimport.ImportScreen
import app.tavren.tracklet.feature.issues.cycles.CyclesScreen
import app.tavren.tracklet.feature.issues.dashboards.DashboardsScreen
import app.tavren.tracklet.feature.issues.documents.DocumentsScreen
import app.tavren.tracklet.feature.issues.initiatives.InitiativesScreen
import app.tavren.tracklet.feature.issues.list.ListRoutes
import app.tavren.tracklet.feature.issues.list.ListScreen
import app.tavren.tracklet.feature.issues.list.ListSubject
import app.tavren.tracklet.feature.issues.list.MyIssuesScreen
import app.tavren.tracklet.feature.issues.page.IssuePageRoutes
import app.tavren.tracklet.feature.issues.page.IssuePageScreen
import app.tavren.tracklet.feature.issues.project.ProjectScreen
import app.tavren.tracklet.feature.issues.timeline.TimelineScreen
import app.tavren.tracklet.feature.issues.triage.TriageScreen
import app.tavren.tracklet.feature.search.SearchScreen
import app.tavren.tracklet.model.AppLink
import app.tavren.tracklet.model.Favorite
import app.tavren.tracklet.model.FavoriteKind
import app.tavren.tracklet.presentation.SharedWords
import app.tavren.tracklet.presentation.generated.LayoutTokens
import app.tavren.tracklet.presentation.layout.Pane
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
    entryProvider = { key ->
        when (key) {
            is Route.Root -> NavEntry(key, metadata = listPane) {
                Leaving { FirstScreen(key.tab, Opener(stack, Pane.List), onCompose) }
            }

            is Route.Page -> {
                val list = key.open().isList
                NavEntry(key, metadata = if (list) listPane else detailPane) {
                    Leaving { Opened(key, Opener(stack, if (list) Pane.List else Pane.Detail), onCompose) }
                }
            }

            else -> error("not a route of a tab: $key")
        }
    }
)

/** Opens pages on `stack` from a screen standing in `pane`. */
private class Opener(val stack: TabStack, val pane: Pane) {
    fun issue(name: String) = stack.open(name, pane)

    fun page(target: Favorite) = stack.open(target, pane)
}

// Where each page stands when there is room for two: the lists on the left, as wide as the
// desktop's inbox list, and an issue or a project beside them. A phone shows one at a time.
@OptIn(ExperimentalMaterial3AdaptiveApi::class)
internal val listPane =
    ListDetailSceneStrategy.listPane(detailPlaceholder = { NothingOpen() }) +
        ListDetailSceneStrategy.preferredPaneSize(width = LayoutTokens.LIST_WIDTH.dp)

@OptIn(ExperimentalMaterial3AdaptiveApi::class)
internal val detailPane = ListDetailSceneStrategy.detailPane()

/** The detail's pane before anything is chosen in the list. */
@Composable
private fun NothingOpen() {
    Box(Modifier.fillMaxSize().background(Tracklet.colors.canvas), contentAlignment = Alignment.Center) {
        Text(SharedWords.navNoIssueOpen, style = Tracklet.type.secondary, color = Tracklet.colors.textTertiary)
    }
}

@Composable
private fun FirstScreen(tab: AppTab, opener: Opener, onCompose: () -> Unit) {
    val browse: @Composable (BrowseSection) -> Unit = { section ->
        BrowseScreen(section, onOpen = opener::page, onCompose = onCompose)
    }
    when (tab) {
        AppTab.Inbox -> InboxScreen(onOpen = opener::issue, onCompose = onCompose)

        AppTab.MyIssues -> MyIssuesScreen(onOpen = opener::issue, onCompose = onCompose)

        AppTab.Search -> SearchScreen(onOpen = opener::page, onCompose = onCompose)

        AppTab.Favorites -> browse(BrowseSection.Favorites)

        AppTab.Pinned -> {
            // Nothing is unpinned from here without another place to show: the favorites'.
            val pinned = pinnedProject()
            when {
                pinned == null -> Unit
                pinned.projectId == null -> browse(BrowseSection.Favorites)
                else -> ProjectScreen(pinned.projectId, ListRoutes(null, opener::issue, onCompose))
            }
        }

        AppTab.Projects -> ProjectsPlace(opener, onCompose)

        AppTab.Views -> browse(BrowseSection.Views)

        AppTab.Teams -> browse(BrowseSection.Teams)

        AppTab.Cycles -> CyclesScreen(onOpen = opener::issue, onCompose = onCompose)

        AppTab.Initiatives -> InitiativesScreen()

        AppTab.Documents -> DocumentsScreen()

        AppTab.Agent -> AgentScreen()

        AppTab.Triage -> TriageScreen()

        AppTab.Archive -> ArchiveScreen()

        AppTab.Drafts -> DraftsScreen(onOpen = onCompose)

        AppTab.Import -> ImportScreen()

        AppTab.Dashboards -> DashboardsScreen()

        AppTab.Timeline -> TimelineScreen(onOpen = opener::page)
    }
}

/** The projects; a laptop looks at them as a list or on the timeline. */
@Composable
private fun ProjectsPlace(opener: Opener, onCompose: () -> Unit) {
    if (LocalLook.current != Look.Desktop) {
        return BrowseScreen(BrowseSection.Projects, onOpen = opener::page, onCompose = onCompose)
    }
    var timeline by rememberSaveable { mutableStateOf(false) }
    val switch: @Composable () -> Unit = {
        CapsuleChoice(listOf(false to SharedWords.navList, true to SharedWords.navTimeline), timeline) { timeline = it }
    }
    if (timeline) {
        TimelineScreen(onOpen = opener::page, bar = { DesktopBar { switch() } })
    } else {
        BrowseScreen(BrowseSection.Projects, onOpen = opener::page, onCompose = onCompose, bar = switch)
    }
}

@Composable
private fun Opened(page: Route.Page, opener: Opener, onCompose: () -> Unit) {
    val stack = opener.stack
    val routes = ListRoutes(stack::back, opener::issue, onCompose)
    when (page.kind) {
        FavoriteKind.Issue -> IssuePageScreen(page.id, IssuePageRoutes(stack::back, opener::issue, onCompose))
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
fun TabDisplay(
    stack: TabStack,
    entries: List<NavEntry<NavKey>>,
    modifier: Modifier = Modifier,
    split: Boolean = false
) {
    SideEffect { stack.split = split }
    // What shows round a page as it shrinks away.
    Box(modifier.background(Tracklet.colors.window)) {
        // What each tab was last drawn from, for the one that is leaving.
        val drawn = remember { mutableMapOf<AppTab, Pair<TabStack, List<NavEntry<NavKey>>>>() }
        drawn[stack.tab] = stack to entries
        AnimatedContent(targetState = stack.tab, transitionSpec = { tabChange() }, label = "tab") { tab ->
            val (shown, pages) = if (tab == stack.tab) stack to entries else drawn.getValue(tab)
            val scenes: SceneStrategy<NavKey> = if (split) splitScenes() else single
            NavDisplay(
                entries = pages,
                modifier = Modifier.fillMaxSize(),
                sceneStrategies = listOf(scenes),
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

private val single = SinglePaneSceneStrategy<NavKey>()

/**
 * The list and the detail side by side: two panes, a hairline between them (the window's colour
 * showing through), whatever the window's size class says, since the shell decides when to split.
 */
@OptIn(ExperimentalMaterial3AdaptiveApi::class)
@Composable
internal fun <T : Any> splitScenes(): SceneStrategy<T> = rememberListDetailSceneStrategy(
    // Back takes off one page, as the header's arrow does. By default it would take off every page
    // that leaves the panes as they are, and with the detail's placeholder that is all of them.
    backNavigationBehavior = BackNavigationBehavior.PopLatest,
    directive = remember {
        PaneScaffoldDirective(
            maxHorizontalPartitions = 2,
            horizontalPartitionSpacerSize = 1.dp,
            maxVerticalPartitions = 1,
            verticalPartitionSpacerSize = 0.dp,
            defaultPanePreferredWidth = LayoutTokens.LIST_WIDTH.dp,
            excludedBounds = emptyList()
        )
    }
)
