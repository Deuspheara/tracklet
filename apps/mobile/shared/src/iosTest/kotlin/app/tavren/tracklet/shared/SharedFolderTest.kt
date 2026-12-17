package app.tavren.tracklet.shared

import kotlin.test.AfterTest
import kotlin.test.Test
import kotlin.test.assertContentEquals
import kotlin.test.assertEquals
import kotlinx.cinterop.BetaInteropApi
import kotlinx.cinterop.ExperimentalForeignApi
import platform.Foundation.NSFileManager
import platform.Foundation.NSFileProtectionComplete
import platform.Foundation.NSFileProtectionKey
import platform.Foundation.NSString
import platform.Foundation.NSTemporaryDirectory
import platform.Foundation.NSUTF8StringEncoding
import platform.Foundation.create
import platform.Foundation.writeToFile

@OptIn(ExperimentalForeignApi::class, BetaInteropApi::class)
class SharedFolderTest {
    private val root = NSTemporaryDirectory() + "shared-folder-test"
    private val files = NSFileManager.defaultManager

    @AfterTest
    fun remove() {
        files.removeItemAtPath(root, null)
    }

    private fun leave(share: String, name: String, words: String) {
        files.createDirectoryAtPath("$root/$share", true, null, null)
        NSString.create(string = words).writeToFile("$root/$share/$name", true, NSUTF8StringEncoding, null)
    }

    @Test
    fun whatWasLeftIsTakenOnceOldestFirst() {
        leave("2-b", "content.json", """{"title":"","text":"second","files":[]}""")
        leave("1-a", "content.json", """{"title":"First","text":"words","files":["a.txt"]}""")
        leave("1-a", "a.txt", "abc")

        val taken = SharedFolder(root).drain()

        assertEquals(listOf("First" to "words", "" to "second"), taken.map { it.title to it.text })
        assertContentEquals("abc".encodeToByteArray(), taken.first().files.single().bytes)
        assertEquals(emptyList(), SharedFolder(root).drain())
    }

    @Test
    fun oneStillBeingWrittenWaitsAndANameCannotLeaveItsFolder() {
        leave(".3-c", "content.json", """{"text":"not yet"}""")
        leave("4-d", "content.json", """{"text":"mine","files":["../1.txt",".."]}""")

        val taken = SharedFolder(root).drain()

        assertEquals(listOf("mine"), taken.map { it.text })
        assertEquals(emptyList(), taken.single().files)
        assertEquals(true, files.fileExistsAtPath("$root/.3-c"))
        assertEquals(
            NSFileProtectionComplete,
            files.attributesOfItemAtPath("$root/.3-c/content.json", null)?.get(NSFileProtectionKey)
        )
    }
}
