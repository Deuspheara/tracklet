/**
 * The frame of a wide window: a rail of places from 600 points, the desktop app's sidebar from
 * 1200, and the page beside it as a card. A phone keeps its floating bar ([FloatingBar]).
 */
package app.tavren.tracklet.shared

import android.content.pm.PackageManager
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
import androidx.compose.material3.ExperimentalMaterial3ExpressiveApi
import androidx.compose.material3.FilledTonalIconButton
import androidx.compose.material3.Icon
import androidx.compose.material3.IconButtonDefaults
import androidx.compose.material3.Text
import androidx.compose.material3.adaptive.currentWindowAdaptiveInfoV2
import androidx.compose.material3.adaptive.navigationsuite.NavigationSuiteScaffoldLayout
import androidx.compose.material3.adaptive.navigationsuite.NavigationSuiteType
import androidx.compose.runtime.Composable
import androidx.compose.runtime.CompositionLocalProvider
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
import androidx.compose.ui.graphics.luminance
import androidx.compose.ui.graphics.vector.ImageVector
import androidx.compose.ui.input.pointer.PointerIcon
import androidx.compose.ui.input.pointer.pointerHoverIcon
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.platform.LocalDensity
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.semantics.clearAndSetSemantics
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.heading
import androidx.compose.ui.semantics.role
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.semantics.stateDescription
import androidx.compose.ui.text.TextStyle
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.style.TextAlign
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.Dp
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import androidx.lifecycle.compose.collectAsStateWithLifecycle
import app.tavren.tracklet.data.BrowseRepository
import app.tavren.tracklet.data.DirectoryRepository
import app.tavren.tracklet.designsystem.LocalLook
import app.tavren.tracklet.designsystem.LocalMenuAnchor
import app.tavren.tracklet.designsystem.Look
import app.tavren.tracklet.designsystem.MenuAnchor
import app.tavren.tracklet.designsystem.Tracklet
import app.tavren.tracklet.designsystem.colorOf
import app.tavren.tracklet.designsystem.generated.TrackletIcons
import app.tavren.tracklet.designsystem.menuAnchoring
import app.tavren.tracklet.model.Favorite
import app.tavren.tracklet.model.FavoriteKind
import app.tavren.tracklet.model.Team
import app.tavren.tracklet.presentation.SharedWords
import app.tavren.tracklet.presentation.generated.LayoutTokens
import app.tavren.tracklet.presentation.layout.FormFactor
import app.tavren.tracklet.presentation.layout.Navigation
import app.tavren.tracklet.presentation.layout.PaneLayout
import app.tavren.tracklet.presentation.layout.paneLayout
import kotlin.math.abs
import org.koin.compose.koinInject

/**
 * How the window lays the app out: by its width, and whether it is a laptop's (a Googlebook, a
 * desktop window), which keeps the desktop app's layout, or a tablet's.
 */
@Composable
fun currentPaneLayout(): PaneLayout {
    // The size classes begin where the layout's breakpoints do, so their lower bound is enough.
    val width = currentWindowAdaptiveInfoV2().windowSizeClass.minWidthDp
    return paneLayout(width.toFloat(), currentFormFactor())
}

/** A laptop (a Googlebook, a desktop window) or a device held in the hand. */
@Composable
fun currentFormFactor(): FormFactor {
    val context = LocalContext.current
    return remember(context) {
        if (context.packageManager.hasSystemFeature(PackageManager.FEATURE_PC)) FormFactor.Laptop else FormFactor.Touch
    }
}

/** The look of a wide window's frame: a laptop keeps the desktop app's, a tablet takes Material's. */
@Composable
fun currentLook(): Look = if (currentFormFactor() == FormFactor.Laptop) Look.Desktop else Look.Material

/**
 * Whether `tab` shows its list beside the issue open from it: on a tablet from 840 points, for the
 * places that are a list; on a laptop, as on the desktop, only the inbox does, and an issue takes
 * the list's place elsewhere.
 */
fun PaneLayout.splits(tab: AppTab): Boolean = (issueBesideList && tab.isList) || (tab == AppTab.Inbox && inboxSplit)

/** The other places are whole pages (a timeline, a calendar): a list's narrow pane would crush them. */
private val AppTab.isList: Boolean
    get() = when (this) {
        AppTab.Inbox, AppTab.MyIssues, AppTab.Favorites, AppTab.Pinned, AppTab.Projects,
        AppTab.Views, AppTab.Teams, AppTab.Search -> true

        AppTab.Cycles, AppTab.Initiatives, AppTab.Documents, AppTab.Agent, AppTab.Triage,
        AppTab.Archive, AppTab.Drafts, AppTab.Import, AppTab.Dashboards, AppTab.Timeline -> false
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
    val teams: List<Team> = emptyList(),
    /** Each project's colour, `#rrggbb`, which tints its favorite. */
    val projectColors: Map<String, String> = emptyMap(),
    /** Each project's icon, a Phosphor name; a project not listed wears the default of its id. */
    val projectIcons: Map<String, String> = emptyMap()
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
    val tints = names?.projects?.associate { it.id to it.color }.orEmpty()
    val icons = names?.projects?.associate { it.id to it.icon }.orEmpty()
    return SidebarFacts(names?.workspaceName.orEmpty(), unread, favorites, mine, tints, icons)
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

/**
 * `navigation` beside `content`, the page, drawn as a card on the window, both in `look`'s look:
 * a tablet's card is rounder and sits closer under the status bar.
 */
@Composable
fun WideFrame(
    navigation: Navigation,
    side: @Composable () -> Unit,
    look: Look = currentLook(),
    content: @Composable () -> Unit
) {
    val insets = WindowInsets.systemBars.union(WindowInsets.displayCutout)
    val material = look == Look.Material
    val anchor = remember { MenuAnchor() }
    Box(
        Modifier.fillMaxSize().menuAnchoring(anchor).background(Tracklet.colors.window).windowInsetsPadding(insets)
    ) {
        CompositionLocalProvider(LocalLook provides look, LocalMenuAnchor provides anchor) {
            NavigationSuiteScaffoldLayout(
                navigationSuite = side,
                navigationSuiteType = if (navigation == Navigation.Sidebar) {
                    NavigationSuiteType.NavigationDrawer
                } else {
                    NavigationSuiteType.WideNavigationRailCollapsed
                }
            ) {
                val shape = RoundedCornerShape(if (material) MaterialCardRadius else CardRadius)
                Box(
                    Modifier
                        .fillMaxSize()
                        .padding(top = if (material) MaterialCardTop else CardGap, end = CardGap, bottom = CardGap)
                        .clip(shape)
                        .border(1.dp, Tracklet.colors.borderPanel, shape)
                        .background(Tracklet.colors.canvas)
                ) { content() }
            }
        }
    }
}

private val CardGap = 8.dp
private val CardRadius = 12.dp
private val MaterialCardRadius = 24.dp
private val MaterialCardTop = 4.dp

// The rail: a column of places, each its glyph over its name.
private val RailWidth = 80.dp

/** A rail widens with the text, to a point, so a label is not broken inside a word. */
@Composable
internal fun railWidth(base: Dp) = base * LocalDensity.current.fontScale.coerceIn(1f, 1.5f)
private val RailPill = 32.dp

/** The rail, from 600 to 1199 points: every place, the new issue above and the switcher below. */
@Composable
fun NavRail(places: List<AppTab>, here: Here, unread: Int, actions: FrameActions) {
    if (LocalLook.current == Look.Material) return MaterialRail(places, here, unread, actions)
    val colors = Tracklet.colors
    Column(
        Modifier.width(railWidth(RailWidth)).fillMaxHeight().background(colors.window).padding(vertical = 12.dp),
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
                    name = if (tab == AppTab.Inbox &&
                        unread > 0
                    ) {
                        SharedWords.navUnread(tab.title, unread)
                    } else {
                        tab.title
                    }
                ) { actions.onPlace(tab) }
            }
        }
        Box(
            Modifier
                .size(56.dp)
                .clip(CircleShape)
                .clickable(onClickLabel = SharedWords.navOpen, onClick = actions.onSwitch)
                .semantics { contentDescription = SharedWords.navWorkspaceAndSettings },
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
            .width(railWidth(RailWidth))
            .heightIn(min = 56.dp)
            .selectable(selected = selected, role = Role.Tab, onClick = onClick)
            .clearAndSetSemantics {
                contentDescription = name
                role = Role.Tab
                stateDescription = if (selected) SharedWords.navSelected else ""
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
            if (tab == AppTab.Pinned) SharedWords.navPinnedShort else tab.title,
            style = Tracklet.type.caption.copy(fontSize = 12.sp, lineHeight = 16.sp),
            color = if (selected) colors.text else colors.textSecondary,
            // Two lines: "Boîte de réception" does not fit the rail on one.
            maxLines = 2,
            textAlign = TextAlign.Center,
            overflow = TextOverflow.Ellipsis,
            modifier = Modifier.padding(top = 2.dp, bottom = 4.dp, start = 2.dp, end = 2.dp)
        )
    }
}

@OptIn(ExperimentalMaterial3ExpressiveApi::class)
@Composable
internal fun NewIssueButton(
    onClick: () -> Unit,
    modifier: Modifier,
    shape: RoundedCornerShape,
    glyph: androidx.compose.ui.unit.Dp
) {
    val colors = Tracklet.colors
    if (LocalLook.current == Look.Desktop) {
        FilledTonalIconButton(
            onClick = onClick,
            shapes = IconButtonDefaults.shapes(),
            modifier = modifier.pointerHoverIcon(PointerIcon.Hand).semantics {
                contentDescription =
                    SharedWords.navNewIssue
            },
            colors = IconButtonDefaults.filledTonalIconButtonColors(
                containerColor = colors.sidebarActive,
                contentColor = colors.text
            )
        ) { Icon(TrackletIcons.Compose, contentDescription = null, modifier = Modifier.size(glyph)) }
        return
    }
    Box(
        modifier
            .clip(shape)
            .background(colors.sidebarActive)
            .border(1.dp, colors.borderPanel, shape)
            .pointerHoverIcon(PointerIcon.Hand)
            .clickable(onClick = onClick)
            .semantics {
                contentDescription = SharedWords.navNewIssue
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
