package app.tavren.tracklet.shared

import java.io.File
import kotlin.test.Test
import kotlin.test.assertEquals
import kotlin.test.assertTrue

/** What the app keeps stays in the storage the system opens only once the person has unlocked. */
class StorageTest {
    private val beforeUnlock = listOf(
        "directBootAware=\"true\"",
        "defaultToDeviceProtectedStorage",
        "createDeviceProtectedStorageContext",
        "moveDatabaseFrom",
        "moveSharedPreferencesFrom"
    )

    @Test
    fun nothingAsksForStorageThatIsOpenBeforeTheFirstUnlock() {
        // Tests run in their module's folder.
        val mobile = File("..").canonicalFile
        val read = mobile.walkTopDown()
            .onEnter { it.name != "build" && !it.name.startsWith(".") }
            .filter { it.extension in listOf("kt", "java", "xml") }
            .filter { "/src/" in it.path && !it.path.substringAfter("/src/").contains("Test") }
            .toList()
        assertTrue(read.any { it.name == "AndroidManifest.xml" }, "no sources under $mobile")

        val asking = read.filter { file -> file.readText().let { text -> beforeUnlock.any { it in text } } }
        assertEquals(emptyList(), asking.map { it.relativeTo(mobile).path })
    }
}
