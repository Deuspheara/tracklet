package app.tavren.tracklet.android

import androidx.compose.animation.AnimatedVisibility
import androidx.compose.foundation.background
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.navigationBarsPadding
import androidx.compose.foundation.layout.offset
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.selection.selectable
import androidx.compose.foundation.selection.selectableGroup
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.foundation.verticalScroll
import androidx.compose.material3.ExperimentalMaterial3Api
import androidx.compose.material3.Icon
import androidx.compose.material3.ModalBottomSheet
import androidx.compose.material3.rememberModalBottomSheetState
import androidx.compose.runtime.Composable
import androidx.compose.runtime.CompositionLocalProvider
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.saveable.rememberSaveable
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.graphics.vector.ImageVector
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.hideFromAccessibility
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.unit.dp
import app.tavren.tracklet.designsystem.Covers
import app.tavren.tracklet.designsystem.LocalCovers
import app.tavren.tracklet.designsystem.LocalFloatingBarHeight
import app.tavren.tracklet.designsystem.Space
import app.tavren.tracklet.designsystem.Tracklet
import app.tavren.tracklet.designsystem.backShrinks
import app.tavren.tracklet.designsystem.floating
import app.tavren.tracklet.designsystem.generated.TrackletIcons
import app.tavren.tracklet.designsystem.rises
import app.tavren.tracklet.designsystem.sinks
import app.tavren.tracklet.shared.AppTab
import app.tavren.tracklet.shared.FollowPageLinks
import app.tavren.tracklet.shared.FollowShares
import app.tavren.tracklet.shared.NewIssueSheet
import app.tavren.tracklet.shared.SettingsSheet
import app.tavren.tracklet.shared.SwitcherMenu
import app.tavren.tracklet.shared.TabDisplay
import app.tavren.tracklet.shared.barTabs
import app.tavren.tracklet.shared.pinnedProject
import app.tavren.tracklet.shared.rememberTabEntries
import app.tavren.tracklet.shared.rememberTabStack
import app.tavren.tracklet.shared.tabIcon
import app.tavren.tracklet.shared.unreadNotices

private val BarItem = 52.dp
private val BarPadding = 6.dp
private val BarMargin = 8.dp

/**
 * Android's frame around the tabs: a floating bar drawn solid (places and switcher in a
 * capsule, search in its own circle), the switcher as a Material bottom sheet, and the new issue
 * sheet over everything.
 */
@OptIn(ExperimentalMaterial3Api::class)
@Composable
fun MainShell() {
    var tab by rememberSaveable { mutableStateOf(AppTab.MyIssues) }
    var composing by rememberSaveable { mutableStateOf(false) }
    var switching by rememberSaveable { mutableStateOf(false) }
    var settings by rememberSaveable { mutableStateOf(false) }
    // Every tab keeps its own stack and screens.
    val stacks = AppTab.entries.map { rememberTabStack(it) }
    val entries = stacks.map { stack -> rememberTabEntries(stack, onCompose = { composing = true }) }
    FollowPageLinks(stacks[AppTab.MyIssues.ordinal]) {
        tab = AppTab.MyIssues
        composing = false
        switching = false
        settings = false
    }
    // Something shared with the app is for the new issue sheet.
    FollowShares {
        switching = false
        settings = false
        composing = true
    }
    val choose = { chosen: AppTab ->
        if (chosen == tab) stacks[chosen.ordinal].popToRoot() else tab = chosen
    }
    val pinned = pinnedProject()
    // The project the bar showed was unpinned: its place is the favorites' again.
    LaunchedEffect(pinned) {
        if (tab == AppTab.Pinned && pinned != null && pinned.projectId == null) tab = AppTab.Favorites
    }

    // An issue's page takes the whole screen, and so does a card of choices.
    val covers = remember { Covers() }
    val showsBar = stacks[tab.ordinal].showsBar
    val showBar = showsBar && !covers.covered
    // The list keeps its room for the bar while a card is over it.
    val barHeight = if (showsBar) BarItem + BarPadding * 2 + BarMargin * 2 else 0.dp
    val unread = unreadNotices()

    Box(Modifier.fillMaxSize().background(Tracklet.colors.canvas)) {
        // A sheet covers all this: a screen reader must not walk what cannot be seen.
        Box(if (composing || settings) Modifier.semantics { hideFromAccessibility() } else Modifier) {
            CompositionLocalProvider(LocalFloatingBarHeight provides barHeight, LocalCovers provides covers) {
                TabDisplay(stacks[tab.ordinal], entries[tab.ordinal], Modifier.fillMaxSize())
            }
            AnimatedVisibility(
                visible = showBar,
                modifier = Modifier.align(Alignment.BottomCenter),
                enter = rises,
                exit = sinks
            ) {
                FloatingBar(
                    places = barTabs(pinned?.projectId != null),
                    selected = tab,
                    unread = unread,
                    onSelect = choose,
                    onSwitch = { switching = true }
                )
            }
        }
        if (switching) {
            ModalBottomSheet(
                onDismissRequest = { switching = false },
                // Every place is in view at once: half a sheet would hide the last ones.
                sheetState = rememberModalBottomSheetState(skipPartiallyExpanded = true),
                containerColor = Tracklet.colors.popover
            ) {
                Column(Modifier.verticalScroll(rememberScrollState())) {
                    SwitcherMenu(
                        tab,
                        onChoose = {
                            switching = false
                            choose(it)
                        },
                        onSettings = {
                            switching = false
                            settings = true
                        }
                    )
                }
            }
        }
        AnimatedVisibility(visible = settings, enter = rises, exit = sinks) {
            SettingsSheet(onClose = { settings = false })
        }
        AnimatedVisibility(visible = composing, enter = rises, exit = sinks) {
            Box(backShrinks { composing = false }) {
                NewIssueSheet(onClose = { composing = false })
            }
        }
    }
}

@Composable
private fun FloatingBar(
    places: List<AppTab>,
    selected: AppTab,
    unread: Int,
    onSelect: (AppTab) -> Unit,
    onSwitch: () -> Unit,
    modifier: Modifier = Modifier
) {
    Row(
        modifier
            .fillMaxWidth()
            .navigationBarsPadding()
            .padding(horizontal = Space.lg, vertical = BarMargin),
        horizontalArrangement = Arrangement.spacedBy(Space.sm),
        verticalAlignment = Alignment.CenterVertically
    ) {
        Row(
            Modifier.weight(1f).floating().padding(BarPadding).selectableGroup()
        ) {
            places.forEach { tab ->
                BarButton(
                    tabIcon(tab),
                    if (tab == AppTab.Inbox && unread > 0) "${tab.title}, $unread unread" else tab.title,
                    selected = tab == selected,
                    Modifier.weight(1f),
                    marked = tab == AppTab.Inbox && unread > 0
                ) { onSelect(tab) }
            }
            // Somewhere only the switcher leads, its button says where.
            val behind = selected.takeIf { it !in places && it != AppTab.Search }
            BarButton(
                behind?.let(::tabIcon) ?: TrackletIcons.Switcher,
                behind?.let { "Switch view, in ${it.title}" } ?: "Switch view",
                selected = behind != null,
                Modifier.weight(1f),
                onClick = onSwitch
            )
        }
        Box(Modifier.floating().padding(BarPadding)) {
            BarButton(
                tabIcon(AppTab.Search),
                AppTab.Search.title,
                selected = selected == AppTab.Search,
                Modifier.size(BarItem)
            ) { onSelect(AppTab.Search) }
        }
    }
}

@Composable
private fun BarButton(
    image: ImageVector,
    name: String,
    selected: Boolean,
    modifier: Modifier = Modifier,
    marked: Boolean = false,
    onClick: () -> Unit
) {
    val colors = Tracklet.colors
    Box(
        modifier
            .height(BarItem)
            .clip(CircleShape)
            .then(if (selected) Modifier.background(colors.controlActive) else Modifier)
            .selectable(selected = selected, role = Role.Tab, onClick = onClick)
            .semantics { contentDescription = name },
        contentAlignment = Alignment.Center
    ) {
        Icon(image, contentDescription = null, tint = colors.text, modifier = Modifier.size(24.dp))
        if (marked) {
            Box(Modifier.offset(x = 12.dp, y = (-10).dp).size(9.dp).background(colors.accent, CircleShape))
        }
    }
}
