package app.tavren.tracklet.data

import app.tavren.tracklet.model.AvatarLook
import kotlin.test.Test
import kotlin.test.assertEquals
import kotlinx.coroutines.test.runTest

class AvatarsTest {
    @Test
    fun anAvatarIsWrittenAndTheNamesAreAskedAgain() = runTest {
        val app = App(this)
        app.signIn()
        val directory = DefaultDirectoryRepository(app.api, app.places, app.fetches)
        app.api.asked.clear()

        directory.setAvatar(AvatarLook("ghost", "wow"))
        directory.setAvatar(null)
        directory.setColor("#dd3c8c")

        assertEquals(
            listOf(
                "avatar ghost/wow",
                "avatar null/null",
                "person-color #dd3c8c"
            ),
            app.api.asked
        )
    }

    @Test
    fun aProjectIconAndColourAreWritten() = runTest {
        val app = App(this)
        app.signIn()
        val directory = DefaultDirectoryRepository(app.api, app.places, app.fetches)
        app.api.asked.clear()

        directory.setProjectIcon("p1", "rocket-launch")
        directory.setProjectIcon("p1", null)
        directory.setProjectColor("p1", "#3c7fdd")

        assertEquals(
            listOf(
                "project-icon p1 rocket-launch",
                "project-icon p1 null",
                "project-color p1 #3c7fdd"
            ),
            app.api.asked
        )
    }
}
