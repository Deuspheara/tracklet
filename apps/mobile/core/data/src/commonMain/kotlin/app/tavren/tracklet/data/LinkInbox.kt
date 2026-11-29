package app.tavren.tracklet.data

import app.tavren.tracklet.model.AppLink
import kotlinx.coroutines.channels.BufferOverflow
import kotlinx.coroutines.flow.MutableSharedFlow
import kotlinx.coroutines.flow.MutableStateFlow
import kotlinx.coroutines.flow.asSharedFlow
import kotlinx.coroutines.flow.asStateFlow

/**
 * The link the system handed to the app, held until the screen that answers it is there: a link
 * often starts the app.
 */
class LinkInbox {
    private val current = MutableStateFlow<AppLink?>(null)
    val link = current.asStateFlow()

    private val asked = MutableSharedFlow<AppLink.Page>(
        extraBufferCapacity = 1,
        onBufferOverflow = BufferOverflow.DROP_OLDEST
    )

    /** Each page asked for, as it is asked, so that the shell can show where it will open. */
    val pages = asked.asSharedFlow()

    /** True when `address` is one the app knows. */
    fun open(address: String): Boolean {
        val parsed = AppLink.parse(address) ?: return false
        hold(parsed)
        return true
    }

    /** Show an issue the app itself has a reason to, by its id or identifier. */
    fun show(issue: String) = hold(AppLink.Issue(issue))

    /** `link` was answered; a newer one stays. */
    fun done(link: AppLink) {
        current.compareAndSet(link, null)
    }

    private fun hold(link: AppLink) {
        current.value = link
        if (link is AppLink.Page) asked.tryEmit(link)
    }
}
