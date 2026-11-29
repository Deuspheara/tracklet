package app.tavren.tracklet.data

import kotlinx.coroutines.flow.MutableSharedFlow
import kotlinx.coroutines.flow.asSharedFlow

/** Something said across screens, with perhaps one thing to do about it, such as undoing. */
data class Announcement(val words: String, val action: String? = null, val act: suspend () -> Unit = {})

/** What a screen says as it leaves, for the screen that follows to show. */
class Announcements {
    private val said = MutableSharedFlow<Announcement>(extraBufferCapacity = 4)
    val all = said.asSharedFlow()

    fun say(announcement: Announcement) {
        said.tryEmit(announcement)
    }

    private val closed = MutableSharedFlow<Announcement>(extraBufferCapacity = 4)

    /** Those answered on one screen, which every other screen then stops saying. */
    val answered = closed.asSharedFlow()

    fun answer(announcement: Announcement) {
        closed.tryEmit(announcement)
    }
}
