/** The phone's way between places: a floating bar at the foot of the screen. */
package app.tavren.tracklet.shared

import androidx.compose.foundation.background
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.navigationBarsPadding
import androidx.compose.foundation.layout.offset
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.selection.selectable
import androidx.compose.foundation.selection.selectableGroup
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.material3.Icon
import androidx.compose.runtime.Composable
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.graphics.vector.ImageVector
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.unit.Dp
import androidx.compose.ui.unit.dp
import app.tavren.tracklet.designsystem.Space
import app.tavren.tracklet.designsystem.Tracklet
import app.tavren.tracklet.designsystem.floating
import app.tavren.tracklet.designsystem.generated.TrackletIcons
import app.tavren.tracklet.presentation.SharedWords

private val BarItem = 52.dp
private val BarPadding = 6.dp
private val BarMargin = 8.dp

/** The room the bar takes above the system's navigation, which lists keep free. */
val FloatingBarHeight: Dp = BarItem + BarPadding * 2 + BarMargin * 2

/**
 * Places and switcher in a capsule, search in its own circle. `places` are the bar's own; the
 * switcher's button stands for any other.
 */
@Composable
fun FloatingBar(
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
                    if (tab == AppTab.Inbox && unread > 0) SharedWords.navUnread(tab.title, unread) else tab.title,
                    selected = tab == selected,
                    Modifier.weight(1f),
                    marked = tab == AppTab.Inbox && unread > 0
                ) { onSelect(tab) }
            }
            // Somewhere only the switcher leads, its button says where.
            val behind = selected.takeIf { it !in places && it != AppTab.Search }
            BarButton(
                behind?.let(::tabIcon) ?: TrackletIcons.Switcher,
                behind?.let { SharedWords.navSwitchViewIn(it.title) } ?: SharedWords.navSwitchView,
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
