package app.tavren.tracklet.data

import app.tavren.tracklet.model.TrackletException
import kotlinx.coroutines.coroutineScope
import kotlinx.coroutines.launch

/**
 * Asks again for what is shown, and for what every screen relies on. Only what is marked old, or
 * has aged, is really asked of the server.
 */
class Shown(
    private val watched: Watched,
    private val directory: DirectoryRepository,
    private val issues: IssueRepository,
    private val inbox: InboxRepository
) {
    internal suspend fun refresh() = coroutineScope {
        val asks: List<suspend () -> Unit> = listOf<suspend () -> Unit>(
            { directory.refresh() },
            // The inbox is always shown: its tab counts what is unread.
            { inbox.refresh() }
        ) + watched.lists().map { query -> suspend { issues.refresh(query) } } +
            watched.details().map { name -> suspend { issues.refreshDetail(name) } } +
            watched.answers()
        asks.forEach { ask ->
            launch {
                try {
                    ask()
                } catch (_: TrackletException) {
                    // What is kept stays; the screen that needs it says why it is not newer.
                }
            }
        }
    }
}
