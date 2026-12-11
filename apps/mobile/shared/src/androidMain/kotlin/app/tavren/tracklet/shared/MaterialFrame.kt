/**
 * A tablet's frame in Material 3 Expressive, as the validated prototype draws it (TRK-228, style
 * v2): a 96 point rail under 1200 points, and from 1200 the rail expanded to 280 with its labels.
 * The pages inside keep the desktop app's dense rows.
 */
package app.tavren.tracklet.shared

import androidx.compose.foundation.background
import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxHeight
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.offset
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.layout.widthIn
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.selection.selectable
import androidx.compose.foundation.selection.selectableGroup
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.foundation.verticalScroll
import androidx.compose.material3.Icon
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.draw.shadow
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.platform.LocalDensity
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.semantics.clearAndSetSemantics
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.heading
import androidx.compose.ui.semantics.role
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.semantics.stateDescription
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.style.TextAlign
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import app.tavren.tracklet.designsystem.Tracklet
import app.tavren.tracklet.designsystem.colorOf
import app.tavren.tracklet.designsystem.generated.TrackletIcons
import app.tavren.tracklet.designsystem.materialTones
import app.tavren.tracklet.model.FavoriteKind
import app.tavren.tracklet.presentation.SharedWords

// Material 3 Expressive's measures (m3.material.io, navigation rail and FAB).
private val RailWidth = 96.dp
private val ExpandedWidth = 280.dp
private val Indicator = 56.dp
private val IndicatorHeight = 32.dp
private val ItemHeight = 56.dp
private val FabSize = 56.dp
private val FabRadius = 16.dp
private val MenuSize = 48.dp
private val IconButtonSize = 40.dp

/** The rail, from 600 to 1199 points: the menu, the new issue button, then each place. */
@Composable
internal fun MaterialRail(places: List<AppTab>, here: Here, unread: Int, actions: FrameActions) {
    val colors = Tracklet.colors
    Column(
        Modifier.width(railWidth(RailWidth)).fillMaxHeight().background(colors.window).padding(vertical = 12.dp),
        horizontalAlignment = Alignment.CenterHorizontally
    ) {
        MenuButton(actions.onSwitch)
        Fab(actions.onCompose, Modifier.padding(top = 4.dp).size(FabSize), label = null)
        Column(
            Modifier.weight(1f).padding(top = 18.dp).verticalScroll(rememberScrollState()).selectableGroup(),
            horizontalAlignment = Alignment.CenterHorizontally,
            verticalArrangement = Arrangement.spacedBy(4.dp)
        ) {
            places.forEach { tab ->
                val count = if (tab == AppTab.Inbox) unread else 0
                RailItem(tab, selected = here.tab == tab, count = count) { actions.onPlace(tab) }
            }
        }
    }
}

@Composable
private fun RailItem(tab: AppTab, selected: Boolean, count: Int, onClick: () -> Unit) {
    val colors = Tracklet.colors
    val tones = materialTones()
    Column(
        Modifier
            .width(railWidth(RailWidth))
            .heightIn(min = ItemHeight)
            .selectable(selected = selected, role = Role.Tab, onClick = onClick)
            .clearAndSetSemantics {
                contentDescription = if (count > 0) SharedWords.navUnread(tab.title, count) else tab.title
                role = Role.Tab
                stateDescription = if (selected) SharedWords.navSelected else ""
            },
        horizontalAlignment = Alignment.CenterHorizontally,
        verticalArrangement = Arrangement.spacedBy(4.dp)
    ) {
        Box(
            Modifier
                .padding(top = 4.dp)
                .size(width = Indicator, height = IndicatorHeight)
                // Shaped, not clipped: the count hangs over the edge and grows with the text.
                .then(if (selected) Modifier.background(tones.secondary, CircleShape) else Modifier),
            contentAlignment = Alignment.Center
        ) {
            Icon(
                tabIcon(tab),
                contentDescription = null,
                tint = if (selected) tones.onSecondary else colors.textSecondary,
                modifier = Modifier.size(22.dp)
            )
            if (count > 0) Badge(count, Modifier.align(Alignment.TopStart).offset(x = 34.dp, y = (-2).dp))
        }
        Text(
            if (tab == AppTab.Pinned) SharedWords.navPinnedShort else tab.title,
            style = Tracklet.type.caption.copy(fontSize = 12.sp, lineHeight = 16.sp, fontWeight = FontWeight.Medium),
            color = if (selected) colors.text else colors.textMeta,
            // Two lines: "Boîte de réception" does not fit the rail on one.
            maxLines = 2,
            textAlign = TextAlign.Center,
            overflow = TextOverflow.Ellipsis,
            modifier = Modifier.padding(bottom = 4.dp, start = 2.dp, end = 2.dp)
        )
    }
}

/** The count of what is unread, on the place's glyph. */
@Composable
private fun Badge(count: Int, modifier: Modifier) {
    Box(
        modifier
            // At least: a fixed height cuts the number at large text.
            .heightIn(min = 16.dp)
            .widthIn(min = 16.dp)
            .background(Tracklet.colors.danger, CircleShape)
            .padding(horizontal = 4.dp),
        contentAlignment = Alignment.Center
    ) {
        Text(
            if (count > 99) "99+" else count.toString(),
            style = Tracklet.type.caption.copy(fontSize = 10.sp, lineHeight = 12.sp),
            color = Tracklet.colors.accentFg
        )
    }
}

/** The rail expanded, from 1200 points: the workspace, the new issue button and every place named. */
@Composable
internal fun MaterialSidebar(facts: SidebarFacts, here: Here, actions: FrameActions) {
    val colors = Tracklet.colors
    Column(
        Modifier
            .width(ExpandedWidth)
            .fillMaxHeight()
            .background(colors.window)
            .padding(start = 12.dp, end = 12.dp, top = 12.dp, bottom = 14.dp)
    ) {
        Header(facts.workspace, searching = here.tab == AppTab.Search, actions)
        Fab(
            actions.onCompose,
            Modifier.padding(top = 8.dp, bottom = 18.dp).height(FabSize),
            label = SharedWords.navNewIssue
        )
        Column(Modifier.weight(1f).verticalScroll(rememberScrollState()).selectableGroup()) {
            Place(AppTab.Inbox, here, actions, count = facts.unread)
            Place(AppTab.MyIssues, here, actions)
            SectionLabel(SharedWords.navWorkspace)
            Place(AppTab.Projects, here, actions)
            Place(AppTab.Views, here, actions)
            Place(AppTab.Cycles, here, actions)
            Place(AppTab.Initiatives, here, actions)
            Place(AppTab.Agent, here, actions)
            Place(AppTab.Triage, here, actions)
            Place(AppTab.Archive, here, actions)
            Place(AppTab.Drafts, here, actions)
            Place(AppTab.Import, here, actions)
            Place(AppTab.Dashboards, here, actions)
            Place(AppTab.Timeline, here, actions)
            Place(AppTab.Documents, here, actions)
            if (facts.favorites.isNotEmpty()) {
                SectionLabel(SharedWords.navFavorites)
                facts.favorites.forEach { favorite ->
                    val tint = facts.projectColors[favorite.id]?.takeIf { favorite.kind == FavoriteKind.Project }
                    Item(
                        favoriteLabel(favorite),
                        selected = here.tab == AppTab.Favorites && here.showing(favorite),
                        onClick = { actions.onFavorite(favorite) }
                    ) { ink -> FavoriteMark(favorite, facts, tint, ink) }
                }
            }
            if (facts.teams.isNotEmpty()) {
                SectionLabel(SharedWords.navYourTeams)
                facts.teams.forEach { team ->
                    Item(
                        team.name,
                        selected = here.tab == AppTab.Teams && here.kind == FavoriteKind.Team && here.id == team.id,
                        onClick = { actions.onTeam(team) }
                    ) { TeamBadge(team) }
                }
            }
        }
    }
}

@Composable
private fun Header(workspace: String, searching: Boolean, actions: FrameActions) {
    val colors = Tracklet.colors
    Row(Modifier.fillMaxWidth().height(56.dp), verticalAlignment = Alignment.CenterVertically) {
        MenuButton(actions.onSwitch)
        Text(
            workspace.ifEmpty { "Tracklet" },
            style = Tracklet.type.body.copy(fontSize = 16.sp, fontWeight = FontWeight.Medium),
            color = colors.text,
            maxLines = 1,
            overflow = TextOverflow.Ellipsis,
            modifier = Modifier.weight(1f).padding(start = 8.dp).semantics { heading() }
        )
        Box(
            Modifier
                .size(IconButtonSize)
                .clip(CircleShape)
                .then(if (searching) Modifier.background(materialTones().secondary) else Modifier)
                .clickable { actions.onPlace(AppTab.Search) }
                .semantics {
                    contentDescription = AppTab.Search.title
                    role = Role.Button
                },
            contentAlignment = Alignment.Center
        ) {
            Icon(TrackletIcons.Search, contentDescription = null, tint = colors.textSecondary)
        }
    }
}

/** The menu's button: the workspaces, the settings and every place. */
@Composable
private fun MenuButton(onClick: () -> Unit) {
    Box(
        Modifier
            .size(MenuSize)
            .clip(CircleShape)
            .clickable(onClickLabel = SharedWords.navOpen, onClick = onClick)
            .semantics { contentDescription = SharedWords.navWorkspaceAndSettings },
        contentAlignment = Alignment.Center
    ) {
        Icon(TrackletIcons.Menu, contentDescription = null, tint = Tracklet.colors.textSecondary)
    }
}

/** The new issue button: a FAB, square on the rail, extended with its `label` beside the places. */
@Composable
private fun Fab(onClick: () -> Unit, modifier: Modifier, label: String?) {
    val tones = materialTones()
    val shape = RoundedCornerShape(FabRadius)
    Row(
        modifier
            .shadow(3.dp, shape)
            .clip(shape)
            .background(tones.secondary)
            .clickable(onClick = onClick)
            .semantics {
                contentDescription = SharedWords.navNewIssue
                role = Role.Button
            }
            .then(if (label != null) Modifier.padding(start = 16.dp, end = 20.dp) else Modifier),
        verticalAlignment = Alignment.CenterVertically,
        horizontalArrangement = Arrangement.spacedBy(12.dp, Alignment.CenterHorizontally)
    ) {
        Icon(
            TrackletIcons.Compose,
            contentDescription = null,
            tint = tones.onSecondary,
            modifier = Modifier.size(24.dp)
        )
        if (label != null) {
            Text(
                label,
                style = Tracklet.type.body.copy(fontSize = 15.sp, fontWeight = FontWeight.Medium),
                color = tones.onSecondary,
                modifier = Modifier.clearAndSetSemantics {}
            )
        }
    }
}

@Composable
private fun SectionLabel(title: String) {
    Text(
        title,
        style = Tracklet.type.caption.copy(fontSize = 13.sp, fontWeight = FontWeight.Medium),
        color = Tracklet.colors.textMeta,
        modifier = Modifier.padding(start = 16.dp, end = 16.dp, top = 16.dp, bottom = 6.dp).semantics { heading() }
    )
}

@Composable
private fun Place(tab: AppTab, here: Here, actions: FrameActions, count: Int = 0) {
    // A page opened from the place is still in it; a project or a team is a place of its own.
    val selected = here.tab == tab && (here.kind == null || here.kind == FavoriteKind.Issue)
    Item(tab.title, selected, count = count, onClick = { actions.onPlace(tab) }) { ink -> Glyph(tabIcon(tab), ink) }
}

/** A place of the expanded rail: a 56 point pill, lit in the secondary container when it is here. */
@Composable
private fun Item(
    label: String,
    selected: Boolean,
    count: Int = 0,
    onClick: () -> Unit,
    mark: @Composable (Color) -> Unit
) {
    val colors = Tracklet.colors
    val tones = materialTones()
    Row(
        Modifier
            .fillMaxWidth()
            .height(ItemHeight)
            .clip(CircleShape)
            .then(if (selected) Modifier.background(tones.secondary) else Modifier)
            .selectable(selected = selected, role = Role.Tab, onClick = onClick)
            .semantics { if (count > 0) contentDescription = SharedWords.navUnread(label, count) }
            .padding(horizontal = 16.dp),
        verticalAlignment = Alignment.CenterVertically,
        horizontalArrangement = Arrangement.spacedBy(12.dp)
    ) {
        val ink = if (selected) tones.onSecondary else colors.textSecondary
        mark(ink)
        Text(
            label,
            style = Tracklet.type.secondary.copy(fontSize = 14.sp, fontWeight = FontWeight.Medium),
            color = ink,
            maxLines = 1,
            overflow = TextOverflow.Ellipsis,
            modifier = Modifier.weight(1f)
        )
        if (count > 0) Text(count.toString(), style = Tracklet.type.caption, color = ink)
    }
}
