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
import platform.Foundation.NSFileProtectionComplete
import platform.Foundation.NSFileProtectionCompleteUntilFirstUserAuthentication
import platform.Foundation.NSFileProtectionKey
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

    private fun protection(path: String) = files.attributesOfItemAtPath(path, null)?.get(NSFileProtectionKey)

    @Test
    fun whatWasAlreadyThereIsSealedToo() {
        files.createDirectoryAtPath("$root/inner", true, null, null)
        val before: Map<Any?, *> = mapOf(NSFileProtectionKey to NSFileProtectionCompleteUntilFirstUserAuthentication)
        files.createFileAtPath("$root/inner/old.db-wal", null, before)

        protectWhileLocked(root)

        listOf(root, "$root/inner", "$root/inner/old.db-wal").forEach {
            assertEquals(NSFileProtectionComplete, protection(it), it)
        }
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
