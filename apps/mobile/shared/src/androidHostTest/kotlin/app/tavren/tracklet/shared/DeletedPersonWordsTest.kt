package app.tavren.tracklet.shared

import app.tavren.tracklet.model.DELETED_NAME
import app.tavren.tracklet.model.ReadableNames
import kotlin.test.assertEquals
import org.junit.Test
import org.junit.runner.RunWith
import org.koin.dsl.koinApplication
import org.robolectric.RobolectricTestRunner
import org.robolectric.RuntimeEnvironment

/** The app gives the data layer the deleted person's name in the device's language. */
@RunWith(RobolectricTestRunner::class)
class DeletedPersonWordsTest {
    @Test
    fun theAppSaysItInTheDevicesLanguage() {
        val app = koinApplication { modules(wordsModule) }
        val readable = app.koin.get<ReadableNames>()

        RuntimeEnvironment.setQualifiers("+en")
        assertEquals("Deleted user", readable.name(DELETED_NAME))
        RuntimeEnvironment.setQualifiers("+fr")
        assertEquals("Utilisateur supprimé", readable.name(DELETED_NAME))
        assertEquals("Ada", readable.name("Ada"))
        app.close()
    }
}
