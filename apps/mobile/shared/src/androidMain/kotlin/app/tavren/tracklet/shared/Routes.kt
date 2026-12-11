/** Where each tab is: its first screen and the pages open over it. */
package app.tavren.tracklet.shared

import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.setValue
import androidx.navigation3.runtime.NavBackStack
import androidx.navigation3.runtime.NavKey
import androidx.navigation3.runtime.rememberNavBackStack
import androidx.savedstate.serialization.SavedStateConfiguration
import app.tavren.tracklet.model.Favorite
import app.tavren.tracklet.model.FavoriteKind
import app.tavren.tracklet.presentation.SharedWords
import app.tavren.tracklet.presentation.layout.OpenPage
import app.tavren.tracklet.presentation.layout.Pane
import app.tavren.tracklet.presentation.layout.Panes
import kotlinx.serialization.Serializable
import kotlinx.serialization.modules.SerializersModule
import kotlinx.serialization.modules.polymorphic

/**
 * The places of the app. The bar shows the first two, then the favorites or the project pinned in
 * their place, and search on its own; the switcher's menu leads to the others.
 */
enum class AppTab {
    Inbox,
    MyIssues,
    Favorites,

    /** The project given the favorites' place in the bar. */
    Pinned,
    Projects,
    Views,
    Teams,

    /** A wide window's: phones do not have it. */
    Cycles,
    Initiatives,
    Documents,
    Agent,
    Triage,
    Archive,
    Drafts,
    Import,
    Dashboards,
    Timeline,

    /** Stands apart from the others, in its own circle. */
    Search;

    val title: String
        get() = when (this) {
            Inbox -> SharedWords.navInbox
            MyIssues -> SharedWords.navMyIssues
            Favorites -> SharedWords.navFavorites
            Pinned -> SharedWords.navPinned
            Projects -> SharedWords.navProjects
            Views -> SharedWords.navViews
            Teams -> SharedWords.navTeams
            Cycles -> SharedWords.navCycles
            Initiatives -> SharedWords.navInitiatives
            Documents -> SharedWords.navDocuments
            Agent -> SharedWords.navAgent
            Triage -> SharedWords.navTriage
            Archive -> SharedWords.navArchive
            Drafts -> SharedWords.navDrafts
            Import -> SharedWords.navImport
            Dashboards -> SharedWords.navDashboards
            Timeline -> SharedWords.navTimeline
            Search -> SharedWords.navSearch
        }
}

/** The places of the bar before the switcher's button; `pinned` when a project has been pinned. */
fun barTabs(pinned: Boolean): List<AppTab> =
    listOf(AppTab.Inbox, AppTab.MyIssues, if (pinned) AppTab.Pinned else AppTab.Favorites)

@Serializable
internal sealed interface Route : NavKey {
    /** The first screen of a tab. */
    @Serializable
    data class Root(val tab: AppTab) : Route

    /** A page over it. */
    @Serializable
    data class Page(val tab: AppTab, val kind: FavoriteKind, val id: String) : Route
}

// iOS cannot find serializers by reflection, so the routes are named.
private val savedRoutes = SavedStateConfiguration {
    serializersModule = SerializersModule {
        polymorphic(NavKey::class) {
            subclass(Route.Root::class, Route.Root.serializer())
            subclass(Route.Page::class, Route.Page.serializer())
        }
    }
}

/** A page as it is written down to be found again, `Issue:ENG-1`. */
private fun Route.Page.written() = "${kind.name}:$id"

/** The page `written` names; what has no kind is an issue. */
private fun pageOf(tab: AppTab, written: String): Route.Page {
    val kind = FavoriteKind.entries.firstOrNull { written.startsWith("${it.name}:") }
    return if (kind == null) {
        Route.Page(tab, FavoriteKind.Issue, written)
    } else {
        Route.Page(tab, kind, written.substringAfter(':'))
    }
}

/** The page as both apps' pane rules name it. */
internal fun Route.Page.open() = OpenPage(kind, id)

/** The back stack of one tab, kept while the person is elsewhere. */
class TabStack internal constructor(internal val tab: AppTab, internal val keys: NavBackStack<NavKey>) {
    /**
     * Shown as a list beside a detail: an issue chosen in the list then takes the detail's place
     * rather than going over it ([Panes.opening]). The same stack is read either way, so a window
     * keeps what it showed as it narrows to one pane and widens again.
     */
    internal var split by mutableStateOf(false)

    /** Showing the tab's first screen. */
    val atRoot: Boolean get() = keys.size <= 1

    /** The bar stays under lists; an issue's page takes the whole screen. */
    val showsBar: Boolean get() = (keys.lastOrNull() as? Route.Page)?.kind != FavoriteKind.Issue

    /** Back to the tab's first screen, as when its button is pressed again. */
    fun popToRoot() {
        while (keys.size > 1) keys.removeLastOrNull()
    }

    internal fun back() {
        keys.removeLastOrNull()
    }

    /** The pages open over the first screen, the topmost last, as [pageOf] reads them. */
    internal val pages: List<String> get() = keys.filterIsInstance<Route.Page>().map { it.written() }

    /** Open an issue by its id or identifier, from a screen standing in `pane`. */
    internal fun open(name: String, pane: Pane = Pane.Single) = push(Route.Page(tab, FavoriteKind.Issue, name), pane)

    /** Open what a row of a list is of, from a screen standing in `pane`. */
    internal fun open(target: Favorite, pane: Pane = Pane.Single) = push(Route.Page(tab, target.kind, target.id), pane)

    private fun push(page: Route.Page, pane: Pane) {
        if (keys.lastOrNull() == page) return
        if (split && pane == Pane.List) {
            // What was beside the list goes; the lists stay, with what they remember.
            val open = keys.filterIsInstance<Route.Page>()
            val kept = Panes.opening(open.map { it.open() }, page.open(), Pane.List).dropLast(1).toSet()
            keys.removeAll { it is Route.Page && it.open() !in kept }
        }
        keys.add(page)
    }
}

@Composable
fun rememberTabStack(tab: AppTab): TabStack = rememberTabStack(tab, emptyList())

/** A stack that begins with the pages `open` over the tab's first screen, unless a saved one comes back. */
// Navigation takes the first keys one by one; a stack is a handful of them, made once.
@Suppress("SpreadOperator")
@Composable
internal fun rememberTabStack(tab: AppTab, open: List<String>): TabStack {
    val keys = rememberNavBackStack(
        savedRoutes,
        *(listOf(Route.Root(tab)) + open.map { pageOf(tab, it) }).toTypedArray()
    )
    return TabStack(tab, keys)
}
