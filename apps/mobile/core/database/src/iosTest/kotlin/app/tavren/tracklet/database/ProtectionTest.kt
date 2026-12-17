package app.tavren.tracklet.database

import kotlin.test.AfterTest
import kotlin.test.Test
import kotlin.test.assertEquals
import kotlin.test.assertFalse
import kotlin.test.assertTrue
import kotlinx.cinterop.ExperimentalForeignApi
import kotlinx.coroutines.CoroutineStart
import kotlinx.coroutines.launch
import kotlinx.coroutines.runBlocking
import platform.Foundation.NSFileManager
import platform.Foundation.NSNotificationCenter
import platform.Foundation.NSTemporaryDirectory
import platform.UIKit.UIApplicationProtectedDataDidBecomeAvailable

@OptIn(ExperimentalForeignApi::class)
class ProtectionTest {
    private val root = NSTemporaryDirectory() + "protection-test"
    private val files = NSFileManager.defaultManager

    @AfterTest
    fun remove() {
        files.removeItemAtPath(root, null)
    }

    @Test
    fun whatWasAlreadyThereIsSealedToo() {
        files.createDirectoryAtPath("$root/inner", true, null, null)
        files.createFileAtPath("$root/inner/old.db-wal", null, null)
        val sealed = mutableListOf<String>()

        protectWhileLocked(root) { sealed += it }

        assertEquals(listOf(root, "$root/inner", "$root/inner/old.db-wal"), sealed.sorted())
    }

    @Test
    fun aLockedPhoneIsWaitedFor() = runBlocking {
        var available = false
        val waiting = launch(start = CoroutineStart.UNDISPATCHED) { awaitProtectedData { available } }
        assertFalse(waiting.isCompleted)

        available = true
        NSNotificationCenter.defaultCenter.postNotificationName(UIApplicationProtectedDataDidBecomeAvailable, null)
        waiting.join()
        assertTrue(waiting.isCompleted)
    }
}
