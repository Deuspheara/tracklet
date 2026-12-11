/**
 * The desktop app's sidebar on a window 1200 points wide or more (`shell/sidebar.rs`): the
 * workspace, the inbox and my issues, then the sections the person can fold away.
 */
package app.tavren.tracklet.shared

import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.clickable
import androidx.compose.foundation.gestures.Orientation
import androidx.compose.foundation.gestures.draggable
import androidx.compose.foundation.gestures.rememberDraggableState
import androidx.compose.foundation.interaction.MutableInteractionSource
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.BoxScope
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
import androidx.compose.runtime.key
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
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.Dp
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import androidx.lifecycle.compose.collectAsStateWithLifecycle
import app.tavren.tracklet.data.BrowseRepository
import app.tavren.tracklet.data.DirectoryRepository
import app.tavren.tracklet.designsystem.LocalLook
import app.tavren.tracklet.designsystem.Look
import app.tavren.tracklet.designsystem.ProjectMark
import app.tavren.tracklet.designsystem.Tracklet
import app.tavren.tracklet.designsystem.colorOf
import app.tavren.tracklet.designsystem.desktopHover
import app.tavren.tracklet.designsystem.generated.TrackletIcons
import app.tavren.tracklet.designsystem.rememberReorder
import app.tavren.tracklet.designsystem.reorderable
import app.tavren.tracklet.model.Companions
import app.tavren.tracklet.model.Favorite
import app.tavren.tracklet.model.FavoriteKind
import app.tavren.tracklet.model.Team
import app.tavren.tracklet.presentation.SharedWords
import app.tavren.tracklet.presentation.favoriteKey
import app.tavren.tracklet.presentation.generated.LayoutTokens
import app.tavren.tracklet.presentation.inOrder
import app.tavren.tracklet.presentation.layout.FormFactor
import app.tavren.tracklet.presentation.layout.Navigation
import app.tavren.tracklet.presentation.layout.paneLayout
import app.tavren.tracklet.presentation.moving
import kotlin.math.abs
import org.koin.compose.koinInject

// The sidebar, in the desktop app's measures (`shell/sidebar.rs`): it is a laptop's.
private val SideMargin = 14.dp
private val RowInset = 6.dp
private val RowHeight = 29.dp
private val RowRadius = 8.dp
private val TeamRowIndent = 14.dp
private val HandleWidth = 10.dp

/** The desktop app's sidebar, from 1200 points: header, inbox, my issues, then its sections. */
@Composable
fun Sidebar(facts: SidebarFacts, here: Here, actions: FrameActions) {
    if (LocalLook.current == Look.Material) return MaterialSidebar(facts, here, actions)
    val colors = Tracklet.colors
    val width = rememberedWidth(LayoutTokens.SIDEBAR_WIDTH)
    Box(Modifier.width(width.value.dp).fillMaxHeight().background(colors.window)) {
        SidebarBody(facts, here, actions)
        ResizeHandle(width)
    }
}

/** A strip on the sidebar's edge to drag: it widens or narrows the sidebar, and is remembered. */
@Composable
private fun BoxScope.ResizeHandle(width: Remembered<Float>) {
    val density = LocalDensity.current
    Box(
        Modifier
            .align(Alignment.CenterEnd)
            .width(HandleWidth)
            .fillMaxHeight()
            .draggable(
                rememberDraggableState { delta -> width.preview(clampSidebar(width.value + delta / density.density)) },
                Orientation.Horizontal,
                onDragStopped = { width.value = width.value }
            )
            .semantics {
                contentDescription = SharedWords.navSidebarWidth
                role = Role.Button
            }
    )
}

@Composable
private fun SidebarBody(facts: SidebarFacts, here: Here, actions: FrameActions) {
    Column(Modifier.fillMaxSize().padding(bottom = 8.dp)) {
        SidebarHeader(facts.workspace, searching = here.tab == AppTab.Search, actions)
        Column(Modifier.selectableGroup()) {
            PlaceRow(AppTab.Inbox, here, actions, count = facts.unread)
            PlaceRow(AppTab.MyIssues, here, actions)
            PlaceRow(AppTab.Agent, here, actions)
            PlaceRow(AppTab.Drafts, here, actions)
        }
        Column(Modifier.weight(1f).verticalScroll(rememberScrollState()).selectableGroup()) {
            Section(SharedWords.navWorkspace, "Workspace") {
                PlaceRow(AppTab.Initiatives, here, actions)
                PlaceRow(AppTab.Projects, here, actions)
                PlaceRow(AppTab.Views, here, actions)
                PlaceRow(AppTab.Cycles, here, actions)
                PlaceRow(AppTab.Documents, here, actions)
                PlaceRow(AppTab.Dashboards, here, actions)
            }
            if (facts.favorites.isNotEmpty()) {
                Section(SharedWords.navFavorites, "Favorites") { FavoriteRows(facts, here, actions) }
            }
            if (facts.teams.isNotEmpty()) {
                Section(SharedWords.navYourTeams, "Your teams") {
                    facts.teams.forEach { team -> TeamFolder(team, here, actions) }
                }
            }
        }
    }
}

/**
 * The favorites in the order the person put them in, which a drag changes: a row pulled up or
 * down goes where it is let go, and the order is kept on the device, as the desktop keeps it.
 */
@Composable
private fun FavoriteRows(facts: SidebarFacts, here: Here, actions: FrameActions) {
    val order = remembered(
        "favorites",
        emptyList<String>(),
        { saved -> saved.split("\n").filter { it.isNotEmpty() } },
        { it.joinToString("\n") }
    )
    val shown = facts.favorites.inOrder(order.value)
    val step = with(LocalDensity.current) { RowHeight.toPx() }
    val reorder = rememberReorder()
    shown.forEachIndexed { index, favorite ->
        key(favoriteKey(favorite)) {
            val tint = facts.projectColors[favorite.id]?.takeIf { favorite.kind == FavoriteKind.Project }
            SideRow(
                favoriteLabel(favorite),
                selected = here.tab == AppTab.Favorites && here.showing(favorite),
                onClick = { actions.onFavorite(favorite) },
                modifier = Modifier.reorderable(reorder, favoriteKey(favorite), index, shown.size, step) { from, to ->
                    order.value = shown.map(::favoriteKey).moving(from, to)
                }
            ) { ink -> FavoriteMark(favorite, facts, tint, ink) }
        }
    }
}

/** A team as a folder, as the desktop's: its name with a caret, and its rows when it is open. */
@Composable
private fun TeamFolder(team: Team, here: Here, actions: FrameActions) {
    val inTeam = here.tab == AppTab.Teams && here.kind == FavoriteKind.Team && here.id == team.id
    val folder = rememberedOpen("team:${team.id}", inTeam)
    val open = folder.value
    val colors = Tracklet.colors
    SideRow(
        team.name,
        selected = false,
        onClick = { folder.value = !open },
        modifier = Modifier.semantics {
            stateDescription =
                if (open) SharedWords.navExpanded else SharedWords.navCollapsed
        },
        trailing = {
            Icon(
                TrackletIcons.CaretDown,
                contentDescription = null,
                tint = colors.navText,
                modifier = Modifier.size(10.dp).rotate(if (open) 0f else -90f)
            )
        }
    ) { TeamBadge(team) }
    if (open) {
        SideRow(SharedWords.navIssues, inTeam, onClick = { actions.onTeam(team) }, indent = TeamRowIndent) {
            Glyph(TrackletIcons.Issue, if (inTeam) colors.text else colors.navText)
        }
        // These places list the whole workspace for now: a team's own pages come later.
        listOf(AppTab.Triage, AppTab.Cycles, AppTab.Projects, AppTab.Views, AppTab.Archive).forEach { tab ->
            SideRow(
                tab.title,
                selected = false,
                onClick = { actions.onPlace(tab) },
                indent = TeamRowIndent
            ) { ink -> Glyph(tabIcon(tab), ink) }
        }
    }
}

@Composable
private fun SidebarHeader(workspace: String, searching: Boolean, actions: FrameActions) {
    val colors = Tracklet.colors
    Row(
        Modifier.fillMaxWidth().height(56.dp).padding(start = 10.dp, end = SideMargin),
        verticalAlignment = Alignment.CenterVertically
    ) {
        // The workspace's name opens the switcher, as on the desktop.
        Row(
            Modifier
                .weight(1f)
                .height(RowHeight)
                .clip(RoundedCornerShape(RowRadius))
                .clickable(onClickLabel = SharedWords.navSwitchWorkspace, onClick = actions.onSwitch)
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
                .then(
                    if (searching) {
                        Modifier.background(colors.sidebarActive).border(1.dp, colors.borderPanel, CircleShape)
                    } else {
                        Modifier
                    }
                )
                .pointerHoverIcon(PointerIcon.Hand)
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
private fun Section(title: String, key: String, rows: @Composable () -> Unit) {
    // Kept under a name that does not change with the language.
    val memory = rememberedOpen("section:$key", true)
    val open = memory.value
    val colors = Tracklet.colors
    Row(
        Modifier
            .padding(top = 12.dp)
            .padding(horizontal = SideMargin)
            .fillMaxWidth()
            .height(RowHeight)
            .clip(RoundedCornerShape(RowRadius))
            .clickable(onClickLabel = if (open) SharedWords.navFold else SharedWords.navUnfold) { memory.value = !open }
            .semantics {
                heading()
                stateDescription = if (open) SharedWords.navExpanded else SharedWords.navCollapsed
            }
            .padding(horizontal = 4.dp),
        verticalAlignment = Alignment.CenterVertically,
        horizontalArrangement = Arrangement.spacedBy(4.dp)
    ) {
        Text(
            title,
            style = Tracklet.type.caption.copy(fontWeight = FontWeight.Medium),
            color = colors.navText
        )
        Icon(
            TrackletIcons.CaretDown,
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
    SideRow(tab.title, selected, count = count, onClick = { actions.onPlace(tab) }) { ink -> Glyph(tabIcon(tab), ink) }
}

/** A row of the sidebar: its `mark`, given the row's ink, then its label and an unread count. */
@Composable
private fun SideRow(
    label: String,
    selected: Boolean,
    count: Int = 0,
    onClick: () -> Unit,
    modifier: Modifier = Modifier,
    indent: Dp = 0.dp,
    trailing: (@Composable () -> Unit)? = null,
    mark: @Composable (Color) -> Unit
) {
    val colors = Tracklet.colors
    val shape = RoundedCornerShape(RowRadius)
    val interactions = remember { MutableInteractionSource() }
    Row(
        modifier
            .padding(start = SideMargin + indent, end = SideMargin)
            .fillMaxWidth()
            .height(RowHeight)
            .clip(shape)
            .then(if (selected) Modifier.background(colors.sidebarActive) else Modifier)
            .desktopHover(interactions, shape)
            .selectable(selected, interactions, indication = null, role = Role.Tab, onClick = onClick)
            .semantics { if (count > 0) contentDescription = SharedWords.navUnread(label, count) }
            .padding(horizontal = RowInset),
        verticalAlignment = Alignment.CenterVertically,
        horizontalArrangement = Arrangement.spacedBy(10.dp)
    ) {
        val ink = if (selected) colors.text else colors.navText
        mark(ink)
        Text(
            label,
            style = Tracklet.type.secondary,
            color = ink,
            maxLines = 1,
            overflow = TextOverflow.Ellipsis,
            modifier = Modifier.weight(1f)
        )
        trailing?.invoke()
        if (count > 0) {
            // The desktop's pill: 18 high, square-ish.
            Box(
                Modifier
                    .height(18.dp)
                    .widthIn(min = 18.dp)
                    .background(colors.control, RoundedCornerShape(4.dp))
                    .padding(horizontal = 4.dp),
                contentAlignment = Alignment.Center
            ) {
                Text(count.toString(), style = Tracklet.type.caption, color = colors.text)
            }
        }
    }
}

@Composable
internal fun Glyph(image: ImageVector, tint: Color) {
    Icon(image, contentDescription = null, tint = tint, modifier = Modifier.size(18.dp))
}

/**
 * A team's mark, as the desktop's `team_badge` draws a team without an icon: its initial in its
 * colour, made lighter on a dark window and darker on a light one so that it reads.
 */
@Composable
internal fun TeamBadge(team: Team) {
    val dark = Tracklet.colors.window.luminance() < 0.5f
    Box(Modifier.size(18.dp), contentAlignment = Alignment.Center) {
        Text(
            team.name.take(1),
            style = TextStyle(fontSize = 13.sp, lineHeight = 18.sp, fontWeight = FontWeight.Medium),
            color = teamInk(team.color, team.name, dark)
        )
    }
}

/** The ink of a team's initial: its colour, or the one its name gives, kept off the window's. */
internal fun teamInk(hex: String?, name: String, dark: Boolean): Color {
    val (hue, saturation, lightness) = hex?.let { hslOf(colorOf(it)) } ?: avatarHsl(name)
    return Color.hsl(hue, saturation, if (dark) maxOf(lightness, 0.68f) else minOf(lightness, 0.40f))
}

/** The desktop's `avatar_color`: a hue from the name, the same on every device. */
private fun avatarHsl(name: String): Triple<Float, Float, Float> {
    val hash = name.encodeToByteArray().fold(7u) { a, b -> a * 31u + b.toUByte().toUInt() }
    return Triple((hash % 360u).toFloat(), 0.45f, 0.46f)
}

private fun hslOf(color: Color): Triple<Float, Float, Float> {
    val (r, g, b) = Triple(color.red, color.green, color.blue)
    val high = maxOf(r, g, b)
    val low = minOf(r, g, b)
    val lightness = (high + low) / 2
    val chroma = high - low
    if (chroma == 0f) return Triple(0f, 0f, lightness)
    val saturation = chroma / (1 - abs(2 * lightness - 1))
    val sixth = when (high) {
        r -> ((g - b) / chroma).mod(6f)
        g -> (b - r) / chroma + 2
        else -> (r - g) / chroma + 4
    }
    return Triple(sixth * 60f, saturation.coerceIn(0f, 1f), lightness)
}

/** As the desktop writes a favorite issue: its identifier, two spaces, its title. */
internal fun favoriteLabel(favorite: Favorite): String =
    if (favorite.kind == FavoriteKind.Issue) favorite.name.replaceFirst(" ", "  ") else favorite.name

internal fun glyphOf(kind: FavoriteKind): ImageVector = when (kind) {
    FavoriteKind.Project -> TrackletIcons.Projects
    FavoriteKind.View -> TrackletIcons.Views
    FavoriteKind.Team -> TrackletIcons.Teams
    FavoriteKind.Issue -> TrackletIcons.Issue
}

/** A favorite's mark: a project's own icon on its colour, the place's glyph for the others. */
@Composable
internal fun FavoriteMark(favorite: Favorite, facts: SidebarFacts, tint: String?, ink: Color) {
    if (favorite.kind == FavoriteKind.Project) {
        val icon = facts.projectIcons[favorite.id] ?: Companions.icon(favorite.id)
        ProjectMark(icon, tint.orEmpty(), size = 16.dp)
    } else {
        Glyph(glyphOf(favorite.kind), ink)
    }
}
