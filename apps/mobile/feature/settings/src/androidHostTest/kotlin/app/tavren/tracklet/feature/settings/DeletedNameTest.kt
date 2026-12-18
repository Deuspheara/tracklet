package app.tavren.tracklet.feature.settings

import app.tavren.tracklet.testing.ScreenshotSuite
import kotlin.test.Test
import kotlin.test.assertTrue
import org.robolectric.RuntimeEnvironment

/** The server writes the deleted name in English; the page says it in the app's language. */
class DeletedNameTest : ScreenshotSuite() {
    private fun said(name: String) = DeletionWords.stays(deletable().copy(deletedName = name))

    @Test
    fun theDeletedNameIsSaidInTheAppsLanguage() {
        assertTrue("“Deleted user”" in said("Deleted user"))
        RuntimeEnvironment.setQualifiers("+fr")
        assertTrue("« Utilisateur supprimé »" in said("Deleted user"), said("Deleted user"))
        assertTrue("« Ada »" in said("Ada"))
    }
}
