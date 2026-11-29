package app.tavren.tracklet.shared

import androidx.compose.animation.AnimatedVisibility
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.padding
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberCoroutineScope
import androidx.compose.runtime.rememberUpdatedState
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.lifecycle.compose.collectAsStateWithLifecycle
import app.tavren.tracklet.data.Announcement
import app.tavren.tracklet.data.Announcements
import app.tavren.tracklet.data.InboxRepository
import app.tavren.tracklet.data.Shares
import app.tavren.tracklet.data.Sync
import app.tavren.tracklet.designsystem.ACTION_TOAST_MILLIS
import app.tavren.tracklet.designsystem.LocalFloatingBarHeight
import app.tavren.tracklet.designsystem.TOAST_MILLIS
import app.tavren.tracklet.designsystem.Toast
import app.tavren.tracklet.designsystem.ToastAction
import app.tavren.tracklet.designsystem.rises
import app.tavren.tracklet.designsystem.sinks
import kotlinx.coroutines.delay
import kotlinx.coroutines.flow.map
import kotlinx.coroutines.launch
import org.koin.compose.koinInject

/** How many notifications are unread, for the badge of the inbox. */
@Composable
fun unreadNotices(): Int {
    val inbox: InboxRepository = koinInject()
    val unread by remember(inbox) { inbox.inbox.map { it?.unread ?: 0 } }.collectAsStateWithLifecycle(0)
    return unread
}

/** Calls `show` when something shared with the app waits for the new issue sheet. */
@Composable
fun FollowShares(show: () -> Unit) {
    val shares: Shares = koinInject()
    val calling by shares.calling.collectAsStateWithLifecycle()
    val open by rememberUpdatedState(show)
    LaunchedEffect(calling) {
        if (calling) {
            open()
            shares.answered()
        }
    }
}

/**
 * What is said over whatever screen is shown: that the server would not take a change, which has
 * then been undone on the phone, and what a screen announced as it was left.
 */
@Composable
internal fun Messages() {
    val sync: Sync = koinInject()
    val announcements: Announcements = koinInject()
    val scope = rememberCoroutineScope()
    var said by remember { mutableStateOf<Announcement?>(null) }
    LaunchedEffect(sync) {
        sync.refusals.collect { said = Announcement(it.words) }
    }
    LaunchedEffect(announcements) { announcements.all.collect { said = it } }
    // On iOS each tab says it for itself: acted on in one, it is over in all.
    LaunchedEffect(announcements) { announcements.answered.collect { if (said === it) said = null } }
    LaunchedEffect(said) {
        val shown = said ?: return@LaunchedEffect
        delay(if (shown.action == null) TOAST_MILLIS else ACTION_TOAST_MILLIS)
        said = null
    }
    // What was said stays drawn while it leaves.
    var last by remember { mutableStateOf<Announcement?>(null) }
    said?.let { last = it }
    Box(
        Modifier.fillMaxSize().padding(bottom = LocalFloatingBarHeight.current),
        contentAlignment = Alignment.BottomCenter
    ) {
        AnimatedVisibility(visible = said != null, enter = rises, exit = sinks) {
            val shown = last ?: return@AnimatedVisibility
            Toast(
                shown.words,
                action = shown.action?.let { label ->
                    ToastAction(label) {
                        said = null
                        scope.launch { announcements.carryOut(shown) }
                    }
                }
            )
        }
    }
}
