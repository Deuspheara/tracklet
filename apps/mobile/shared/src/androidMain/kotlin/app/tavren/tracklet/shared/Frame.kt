/**
 * The frame of a wide window: a rail of places from 600 points, the desktop app's sidebar from
 * 1200, and the page beside it as a card. A phone keeps its floating bar ([FloatingBar]).
 */
package app.tavren.tracklet.shared

import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.WindowInsets
import androidx.compose.foundation.layout.displayCutout
import androidx.compose.foundation.layout.fillMaxHeight
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.offset
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.systemBars
import androidx.compose.foundation.layout.union
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.layout.widthIn
import androidx.compose.foundation.layout.windowInsetsPadding
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.selection.selectable
import androidx.compose.foundation.selection.selectableGroup
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.foundation.verticalScroll
import androidx.compose.material3.Icon
import androidx.compose.material3.Text
import androidx.compose.material3.adaptive.currentWindowAdaptiveInfoV2
import androidx.compose.material3.adaptive.navigationsuite.NavigationSuiteScaffoldLayout
import androidx.compose.material3.adaptive.navigationsuite.NavigationSuiteType
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.saveable.rememberSaveable
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.draw.rotate
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.vector.ImageVector
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.semantics.clearAndSetSemantics
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.heading
import androidx.compose.ui.semantics.role
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.semantics.stateDescription
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import androidx.lifecycle.compose.collectAsStateWithLifecycle
import app.tavren.tracklet.data.BrowseRepository
import app.tavren.tracklet.data.DirectoryRepository
import app.tavren.tracklet.designsystem.Tracklet
import app.tavren.tracklet.designsystem.colorOf
import app.tavren.tracklet.designsystem.generated.TrackletIcons
import app.tavren.tracklet.model.Favorite
import app.tavren.tracklet.model.FavoriteKind
import app.tavren.tracklet.model.Team
import app.tavren.tracklet.presentation.generated.LayoutTokens
import app.tavren.tracklet.presentation.layout.FormFactor
import app.tavren.tracklet.presentation.layout.Navigation
import app.tavren.tracklet.presentation.layout.paneLayout
import org.koin.compose.koinInject

/** How the window's width has the places shown: a bar, a rail or a sidebar. */
@Composable
fun currentNavigation(): Navigation {
    // The size classes begin where the layout's breakpoints do, so their lower bound is enough.
    val width = currentWindowAdaptiveInfoV2().windowSizeClass.minWidthDp
    return paneLayout(width.toFloat(), FormFactor.Touch).navigation
}

/** Where the person is: the tab in front and the page open on top of it, if any. */
data class Here(val tab: AppTab, val kind: FavoriteKind? = null, val id: String? = null) {
    internal fun showing(target: Favorite) = kind == target.kind && id == target.id
}

/** Where `this` stack is. */
fun TabStack.here(): Here = (keys.lastOrNull() as? Route.Page).let { Here(tab, it?.kind, it?.id) }

/** `target` alone over the tab's first screen, as a row of the sidebar opens it. */
fun TabStack.show(target: Favorite) {
    popToRoot()
    open(target)
}

/** The places of the rail: all of them, the pinned project after the favorites. */
fun railTabs(pinned: Boolean): List<AppTab> = AppTab.entries.filter { pinned || it != AppTab.Pinned }

/** What the sidebar lists. */
data class SidebarFacts(
    val workspace: String = "",
    val unread: Int = 0,
    val favorites: List<Favorite> = emptyList(),
    /** The teams the person is in. */
    val teams: List<Team> = emptyList()
)

/** The sidebar's facts, as the phone knows them. */
@Composable
fun sidebarFacts(): SidebarFacts {
    val directory: DirectoryRepository = koinInject()
    val browse: BrowseRepository = koinInject()
    val names by directory.directory.collectAsStateWithLifecycle(null)
    val favorites by browse.favorites.collectAsStateWithLifecycle(emptyList())
    val unread = unreadNotices()
    val mine = names?.let { found -> found.teams.filter { found.myId in it.memberIds } }.orEmpty()
    return SidebarFacts(names?.workspaceName.orEmpty(), unread, favorites, mine)
}

/** What the rail and the sidebar do. */
class FrameActions(
    val onPlace: (AppTab) -> Unit = {},
    val onFavorite: (Favorite) -> Unit = {},
    val onTeam: (Team) -> Unit = {},
    val onCompose: () -> Unit = {},
    /** The workspaces, the settings and every place: the switcher's menu. */
    val onSwitch: () -> Unit = {}
)

/** `navigation` beside `content`, the page, drawn as a card on the window. */
@Composable
fun WideFrame(navigation: Navigation, side: @Composable () -> Unit, content: @Composable () -> Unit) {
    val insets = WindowInsets.systemBars.union(WindowInsets.displayCutout)
    Box(Modifier.fillMaxSize().background(Tracklet.colors.window).windowInsetsPadding(insets)) {
        NavigationSuiteScaffoldLayout(
            navigationSuite = side,
            navigationSuiteType = if (navigation == Navigation.Sidebar) {
                NavigationSuiteType.NavigationDrawer
            } else {
                NavigationSuiteType.WideNavigationRailCollapsed
            }
        ) {
            val shape = RoundedCornerShape(CardRadius)
            Box(
                Modifier
                    .fillMaxSize()
                    .padding(top = CardGap, end = CardGap, bottom = CardGap)
                    .clip(shape)
                    .border(1.dp, Tracklet.colors.borderPanel, shape)
                    .background(Tracklet.colors.canvas)
            ) { content() }
        }
    }
}

private val CardGap = 8.dp
private val CardRadius = 12.dp

// The rail: a column of places, each its glyph over its name.
private val RailWidth = 80.dp
private val RailPill = 32.dp

/** The rail, from 600 to 1199 points: every place, the new issue above and the switcher below. */
@Composable
fun NavRail(places: List<AppTab>, here: Here, unread: Int, actions: FrameActions) {
    val colors = Tracklet.colors
    Column(
        Modifier.width(RailWidth).fillMaxHeight().background(colors.window).padding(vertical = 12.dp),
        horizontalAlignment = Alignment.CenterHorizontally
    ) {
        NewIssueButton(actions.onCompose, Modifier.size(56.dp), RoundedCornerShape(16.dp), 24.dp)
        Column(
            Modifier.weight(1f).padding(top = 12.dp).verticalScroll(rememberScrollState()).selectableGroup(),
            horizontalAlignment = Alignment.CenterHorizontally,
            verticalArrangement = Arrangement.spacedBy(4.dp)
        ) {
            places.forEach { tab ->
                RailItem(
                    tab,
                    selected = here.tab == tab,
                    marked = tab == AppTab.Inbox && unread > 0,
                    name = if (tab == AppTab.Inbox && unread > 0) "${tab.title}, $unread unread" else tab.title
                ) { actions.onPlace(tab) }
            }
        }
        Box(
            Modifier
                .size(56.dp)
                .clip(CircleShape)
                .clickable(onClickLabel = "Open", onClick = actions.onSwitch)
                .semantics { contentDescription = "Workspace and settings" },
            contentAlignment = Alignment.Center
        ) {
            Icon(TrackletIcons.Workspace, contentDescription = null, tint = colors.textSecondary)
        }
    }
}

@Composable
private fun RailItem(tab: AppTab, selected: Boolean, marked: Boolean, name: String, onClick: () -> Unit) {
    val colors = Tracklet.colors
    Column(
        Modifier
            .width(RailWidth)
            .heightIn(min = 56.dp)
            .selectable(selected = selected, role = Role.Tab, onClick = onClick)
            .clearAndSetSemantics {
                contentDescription = name
                role = Role.Tab
                stateDescription = if (selected) "Selected" else ""
            },
        horizontalAlignment = Alignment.CenterHorizontally
    ) {
        Box(
            Modifier
                .padding(top = 4.dp)
                .size(width = 56.dp, height = RailPill)
                .clip(CircleShape)
                .then(if (selected) Modifier.background(colors.controlActive) else Modifier),
            contentAlignment = Alignment.Center
        ) {
            Icon(tabIcon(tab), contentDescription = null, tint = colors.text, modifier = Modifier.size(22.dp))
            if (marked) {
                Box(Modifier.offset(x = 11.dp, y = (-9).dp).size(8.dp).background(colors.accent, CircleShape))
            }
        }
        Text(
            if (tab == AppTab.Pinned) "Pinned" else tab.title,
            style = Tracklet.type.caption.copy(fontSize = 12.sp, lineHeight = 16.sp),
            color = if (selected) colors.text else colors.textSecondary,
            maxLines = 1,
            overflow = TextOverflow.Ellipsis,
            modifier = Modifier.padding(top = 2.dp, bottom = 4.dp, start = 2.dp, end = 2.dp)
        )
    }
}

@Composable
private fun NewIssueButton(
    onClick: () -> Unit,
    modifier: Modifier,
    shape: RoundedCornerShape,
    glyph: androidx.compose.ui.unit.Dp
) {
    val colors = Tracklet.colors
    Box(
        modifier
            .clip(shape)
            .background(colors.sidebarActive)
            .border(1.dp, colors.borderPanel, shape)
            .clickable(onClick = onClick)
            .semantics {
                contentDescription = "New issue"
                role = Role.Button
            },
        contentAlignment = Alignment.Center
    ) {
        Icon(
            TrackletIcons.Compose,
            contentDescription = null,
            tint = colors.textSecondary,
            modifier = Modifier.size(glyph)
        )
    }
}

// The sidebar, in the desktop app's measures where a finger allows them (`shell/sidebar.rs`).
private val SideMargin = 10.dp
private val RowHeight = 44.dp
private val RowRadius = 8.dp

/** The desktop app's sidebar, from 1200 points: header, inbox, my issues, then its sections. */
@Composable
fun Sidebar(facts: SidebarFacts, here: Here, actions: FrameActions) {
    val colors = Tracklet.colors
    Column(
        Modifier
            .width(LayoutTokens.SIDEBAR_WIDTH.dp)
            .fillMaxHeight()
            .background(colors.window)
            .padding(bottom = 8.dp)
    ) {
        SidebarHeader(facts.workspace, searching = here.tab == AppTab.Search, actions)
        Column(Modifier.selectableGroup()) {
            PlaceRow(AppTab.Inbox, here, actions, count = facts.unread)
            PlaceRow(AppTab.MyIssues, here, actions)
        }
        Column(Modifier.weight(1f).verticalScroll(rememberScrollState()).selectableGroup()) {
            Section("Workspace") {
                PlaceRow(AppTab.Projects, here, actions)
                PlaceRow(AppTab.Views, here, actions)
            }
            if (facts.favorites.isNotEmpty()) {
                Section("Favorites") {
                    facts.favorites.forEach { favorite ->
                        SideRow(
                            favorite.name,
                            glyphOf(favorite.kind),
                            selected = here.tab == AppTab.Favorites && here.showing(favorite)
                        ) { actions.onFavorite(favorite) }
                    }
                }
            }
            if (facts.teams.isNotEmpty()) {
                Section("Your teams") {
                    facts.teams.forEach { team ->
                        SideRow(
                            team.name,
                            TrackletIcons.Teams,
                            selected = here.tab == AppTab.Teams && here.kind == FavoriteKind.Team && here.id == team.id,
                            tint = team.color?.let(::colorOf)
                        ) { actions.onTeam(team) }
                    }
                }
            }
        }
    }
}

@Composable
private fun SidebarHeader(workspace: String, searching: Boolean, actions: FrameActions) {
    val colors = Tracklet.colors
    Row(
        Modifier.fillMaxWidth().height(56.dp).padding(start = SideMargin - 2.dp, end = SideMargin),
        verticalAlignment = Alignment.CenterVertically
    ) {
        // The workspace's name opens the switcher, as on the desktop.
        Row(
            Modifier
                .weight(1f)
                .height(RowHeight)
                .clip(RoundedCornerShape(RowRadius))
                .clickable(onClickLabel = "Switch workspace", onClick = actions.onSwitch)
                .padding(horizontal = 8.dp),
            verticalAlignment = Alignment.CenterVertically,
            horizontalArrangement = Arrangement.spacedBy(8.dp)
        ) {
            Box(
                Modifier.size(20.dp).background(colors.accent, RoundedCornerShape(6.dp)),
                contentAlignment = Alignment.Center
            ) {
                Icon(
                    TrackletIcons.Check,
                    contentDescription = null,
                    tint = colors.accentFg,
                    modifier = Modifier.size(13.dp)
                )
            }
            Text(
                workspace.ifEmpty { "Tracklet" },
                style = Tracklet.type.secondary.copy(fontWeight = FontWeight.Medium),
                color = colors.text,
                maxLines = 1,
                overflow = TextOverflow.Ellipsis,
                modifier = Modifier.weight(1f, fill = false).semantics { heading() }
            )
            Icon(
                TrackletIcons.ChevronDown,
                contentDescription = null,
                tint = colors.textMeta,
                modifier = Modifier.size(12.dp)
            )
        }
        Box(
            Modifier
                .size(44.dp)
                .clip(CircleShape)
                .then(if (searching) Modifier.background(colors.controlActive) else Modifier)
                .clickable { actions.onPlace(AppTab.Search) }
                .semantics {
                    contentDescription = AppTab.Search.title
                    role = Role.Button
                },
            contentAlignment = Alignment.Center
        ) {
            Icon(
                TrackletIcons.Search,
                contentDescription = null,
                tint = colors.textSecondary,
                modifier = Modifier.size(18.dp)
            )
        }
        NewIssueButton(actions.onCompose, Modifier.padding(start = 2.dp).size(44.dp), RoundedCornerShape(22.dp), 18.dp)
    }
}

/** A section the person can fold away, as the desktop's `Workspace` or `Your teams`. */
@Composable
private fun Section(title: String, rows: @Composable () -> Unit) {
    var open by rememberSaveable(title) { mutableStateOf(true) }
    val colors = Tracklet.colors
    Row(
        Modifier
            .padding(top = 12.dp)
            .padding(horizontal = SideMargin)
            .fillMaxWidth()
            .height(RowHeight)
            .clip(RoundedCornerShape(RowRadius))
            .clickable(onClickLabel = if (open) "Fold" else "Unfold") { open = !open }
            .semantics {
                heading()
                stateDescription = if (open) "Expanded" else "Collapsed"
            }
            .padding(horizontal = 8.dp),
        verticalAlignment = Alignment.CenterVertically,
        horizontalArrangement = Arrangement.spacedBy(4.dp)
    ) {
        Text(
            title,
            style = Tracklet.type.caption.copy(fontWeight = FontWeight.Medium),
            color = colors.navText
        )
        Icon(
            TrackletIcons.ChevronDown,
            contentDescription = null,
            tint = colors.navText,
            modifier = Modifier.size(10.dp).rotate(if (open) 0f else -90f)
        )
    }
    if (open) rows()
}

@Composable
private fun PlaceRow(tab: AppTab, here: Here, actions: FrameActions, count: Int = 0) {
    // A page opened from the place is still in it; a project or a team is a place of its own.
    val selected = here.tab == tab && (here.kind == null || here.kind == FavoriteKind.Issue)
    SideRow(tab.title, tabIcon(tab), selected, count = count) { actions.onPlace(tab) }
}

@Composable
private fun SideRow(
    label: String,
    image: ImageVector,
    selected: Boolean,
    tint: Color? = null,
    count: Int = 0,
    onClick: () -> Unit
) {
    val colors = Tracklet.colors
    val shape = RoundedCornerShape(RowRadius)
    Row(
        Modifier
            .padding(horizontal = SideMargin)
            .fillMaxWidth()
            .height(RowHeight)
            .clip(shape)
            .then(if (selected) Modifier.background(colors.sidebarActive) else Modifier)
            .selectable(selected = selected, role = Role.Tab, onClick = onClick)
            .semantics { if (count > 0) contentDescription = "$label, $count unread" }
            .padding(horizontal = 8.dp),
        verticalAlignment = Alignment.CenterVertically,
        horizontalArrangement = Arrangement.spacedBy(10.dp)
    ) {
        val ink = if (selected) colors.text else colors.navText
        Icon(image, contentDescription = null, tint = tint ?: ink, modifier = Modifier.size(18.dp))
        Text(
            label,
            style = Tracklet.type.secondary,
            color = ink,
            maxLines = 1,
            overflow = TextOverflow.Ellipsis,
            modifier = Modifier.weight(1f)
        )
        if (count > 0) {
            Box(
                Modifier
                    .heightIn(min = 20.dp)
                    .widthIn(min = 20.dp)
                    .background(colors.control, RoundedCornerShape(4.dp))
                    .padding(horizontal = 5.dp),
                contentAlignment = Alignment.Center
            ) {
                Text(count.toString(), style = Tracklet.type.caption, color = colors.text)
            }
        }
    }
}

private fun glyphOf(kind: FavoriteKind): ImageVector = when (kind) {
    FavoriteKind.Project -> TrackletIcons.Projects
    FavoriteKind.View -> TrackletIcons.Views
    FavoriteKind.Team -> TrackletIcons.Teams
    FavoriteKind.Issue -> TrackletIcons.MyIssues
}
