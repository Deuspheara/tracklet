/**
 * What the share extension left for the app: one folder for each share in the app group's
 * container, holding `content.json` and the files it names.
 */
package app.tavren.tracklet.shared

import app.tavren.tracklet.database.protectWhileLocked
import app.tavren.tracklet.model.ATTACHMENT_BYTES_MAX
import app.tavren.tracklet.model.SharedContent
import app.tavren.tracklet.model.SharedFile
import kotlinx.cinterop.ExperimentalForeignApi
import kotlinx.cinterop.addressOf
import kotlinx.cinterop.usePinned
import kotlinx.serialization.Serializable
import kotlinx.serialization.SerializationException
import kotlinx.serialization.json.Json
import platform.Foundation.NSData
import platform.Foundation.NSFileManager
import platform.Foundation.NSString
import platform.Foundation.NSUTF8StringEncoding
import platform.Foundation.dataWithContentsOfFile
import platform.Foundation.stringWithContentsOfFile
import platform.posix.memcpy

/** The group the app and its share extension both belong to. */
private const val GROUP = "group.app.tavren.tracklet"

@Serializable
private data class Left(val title: String = "", val text: String = "", val files: List<String> = emptyList())

private val reading = Json { ignoreUnknownKeys = true }

/** `folder` is where the extension writes; nil when the app was built without the group. */
@OptIn(ExperimentalForeignApi::class)
internal class SharedFolder(
    private val folder: String? = NSFileManager.defaultManager
        .containerURLForSecurityApplicationGroupIdentifier(GROUP)
        ?.path
        ?.let { "$it/Shared" },
    private val protect: (String) -> Unit = { protectWhileLocked(it) }
) {
    /** Everything left, which is then removed. One still being written is left for next time. */
    fun drain(): List<SharedContent> {
        val root = folder ?: return emptyList()
        val files = NSFileManager.defaultManager
        // Also a share half written, or left by an earlier version of the app.
        protect(root)
        val shares = files.contentsOfDirectoryAtPath(root, null).orEmpty().map { it.toString() }.sorted()
        // The extension writes under a name beginning with a dot and renames when all is there.
        return shares.filterNot { it.startsWith(".") }.mapNotNull { name ->
            val share = "$root/$name"
            val content = read(share)
            files.removeItemAtPath(share, null)
            content
        }
    }

    private fun read(share: String): SharedContent? {
        val text = NSString.stringWithContentsOfFile("$share/content.json", NSUTF8StringEncoding, null) ?: return null
        val left = try {
            reading.decodeFromString(Left.serializer(), text)
        } catch (_: SerializationException) {
            return null
        }
        // A name is one of this folder's files, never a way out of it.
        val shared = left.files.filter { '/' !in it && it != ".." }.mapNotNull { name ->
            bytes("$share/$name")?.let { SharedFile(name, it) }
        }
        return SharedContent(left.title, left.text, shared)
    }

    private fun bytes(path: String): ByteArray? {
        val data = NSData.dataWithContentsOfFile(path) ?: return null
        // One byte over the limit is enough to have it refused in words.
        val length = data.length.toLong().coerceAtMost(ATTACHMENT_BYTES_MAX + 1L).toInt()
        if (length == 0) return ByteArray(0)
        return ByteArray(length).also { into ->
            into.usePinned { memcpy(it.addressOf(0), data.bytes, length.toULong()) }
        }
    }
}

/** Take up what was shared while the app was away. Swift calls it each time the app comes forward. */
fun receiveFromShareExtension() = SharedFolder().drain().forEach(::receiveShared)
