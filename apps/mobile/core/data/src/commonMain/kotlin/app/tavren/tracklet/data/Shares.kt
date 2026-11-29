package app.tavren.tracklet.data

import app.tavren.tracklet.model.SharedContent
import kotlinx.coroutines.flow.MutableStateFlow
import kotlinx.coroutines.flow.asStateFlow
import kotlinx.coroutines.flow.getAndUpdate
import kotlinx.coroutines.flow.update

/** What other apps shared, held until the new issue sheet takes it: sharing often starts the app. */
class Shares {
    private val held = MutableStateFlow(emptyList<SharedContent>())

    /** What waits, the oldest first. */
    val waiting = held.asStateFlow()

    private val unanswered = MutableStateFlow(false)

    /**
     * Something arrived and the sheet has not been asked for yet. It is told apart from what
     * [waiting] holds, which an open sheet may take before the shell has looked.
     */
    val calling = unanswered.asStateFlow()

    fun receive(content: SharedContent) {
        if (content.isEmpty) return
        held.update { it + content }
        unanswered.value = true
    }

    /** The shell is showing the sheet. */
    fun answered() {
        unanswered.value = false
    }

    /** All that waits, which then no longer does. */
    fun take(): List<SharedContent> = held.getAndUpdate { emptyList() }
}
