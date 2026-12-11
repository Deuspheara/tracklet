/**
 * Something is on its way: Material's expressive indicator, whose shape turns into others. A
 * picture of a screen holds it still, as it would otherwise never come to rest.
 */
package app.tavren.tracklet.designsystem

import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.BoxScope
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.size
import androidx.compose.material3.ContainedLoadingIndicator
import androidx.compose.material3.ExperimentalMaterial3ExpressiveApi
import androidx.compose.material3.LinearProgressIndicator
import androidx.compose.material3.LoadingIndicator
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.pulltorefresh.PullToRefreshBox
import androidx.compose.material3.pulltorefresh.PullToRefreshDefaults
import androidx.compose.material3.pulltorefresh.rememberPullToRefreshState
import androidx.compose.runtime.Composable
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.platform.LocalInspectionMode
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.unit.Dp
import androidx.compose.ui.unit.dp
import app.tavren.tracklet.designsystem.generated.TrackletIcons
import app.tavren.tracklet.presentation.SharedWords

/** The indicator on its own, small enough for a button or a field. `name` is read aloud. */
@OptIn(ExperimentalMaterial3ExpressiveApi::class)
@Composable
fun Loading(
    name: String = SharedWords.controlLoading,
    modifier: Modifier = Modifier,
    size: Dp = 28.dp,
    color: Color = Tracklet.colors.accent
) {
    val sized = modifier.size(size).semantics { contentDescription = name }
    if (LocalInspectionMode.current) {
        LoadingIndicator(progress = { 0f }, modifier = sized, color = color)
    } else {
        LoadingIndicator(sized, color = color)
    }
}

/** The indicator on its own ground, for a screen that has nothing else to show yet. */
@OptIn(ExperimentalMaterial3ExpressiveApi::class)
@Composable
fun ScreenLoading(name: String = SharedWords.controlLoading, modifier: Modifier = Modifier) {
    val sized = modifier.size(64.dp).semantics { contentDescription = name }
    val shape = Tracklet.colors.accent
    val ground = MaterialTheme.colorScheme.primaryContainer
    if (LocalInspectionMode.current) {
        ContainedLoadingIndicator({ 0f }, sized, containerColor = ground, indicatorColor = shape)
    } else {
        ContainedLoadingIndicator(sized, containerColor = ground, indicatorColor = shape)
    }
}

/**
 * What is pulled to be asked for again, with the same indicator coming down. A laptop scrolls with
 * a wheel or a trackpad, so nothing there is pulled: its pages ask again from their header
 * ([LaptopRefresh] or the menu), and a thin bar says that it is under way.
 */
@OptIn(ExperimentalMaterial3ExpressiveApi::class)
@Composable
fun Refreshable(
    refreshing: Boolean,
    onRefresh: () -> Unit,
    modifier: Modifier = Modifier,
    content: @Composable BoxScope.() -> Unit
) {
    if (LocalLook.current == Look.Desktop) {
        Box(modifier) {
            content()
            if (refreshing) RefreshBar(Modifier.align(Alignment.TopCenter))
        }
        return
    }
    val state = rememberPullToRefreshState()
    PullToRefreshBox(
        isRefreshing = refreshing,
        onRefresh = onRefresh,
        modifier = modifier,
        state = state,
        indicator = {
            PullToRefreshDefaults.LoadingIndicator(state, refreshing, Modifier.align(Alignment.TopCenter))
        },
        content = content
    )
}

@Composable
private fun RefreshBar(modifier: Modifier) {
    val bar = modifier.fillMaxWidth().semantics { contentDescription = SharedWords.controlRefreshing }
    if (LocalInspectionMode.current) {
        LinearProgressIndicator({ 0f }, bar, color = Tracklet.colors.accent)
    } else {
        LinearProgressIndicator(bar, color = Tracklet.colors.accent)
    }
}

/** A page's own way to ask again where nothing is pulled, as its menu entry; none elsewhere. */
@Composable
fun laptopRefresh(onRefresh: () -> Unit): List<ScreenAction> = if (LocalLook.current == Look.Desktop) {
    listOf(ScreenAction(SharedWords.pageRefresh, onRefresh, TrackletIcons.Cycle))
} else {
    emptyList()
}

/** The same as a header's button, for a head with no other action. */
@Composable
fun LaptopRefresh(onRefresh: () -> Unit) {
    laptopRefresh(onRefresh).firstOrNull()?.let { ScreenActions(primary = it) }
}
