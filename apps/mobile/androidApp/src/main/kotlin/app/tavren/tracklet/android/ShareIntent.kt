/** Reading what another app shared with this one. */
package app.tavren.tracklet.android

import android.content.ContentResolver
import android.content.Intent
import android.net.Uri
import android.provider.OpenableColumns
import android.webkit.MimeTypeMap
import androidx.core.content.IntentCompat
import app.tavren.tracklet.model.ATTACHMENT_BYTES_MAX
import app.tavren.tracklet.model.SharedContent
import app.tavren.tracklet.model.SharedFile
import java.io.ByteArrayOutputStream
import java.io.IOException
import java.io.InputStream

/** The most files one share brings. */
private const val FILES_MAX = 10

private const val BLOCK = 64 * 1024

val Intent.isShare: Boolean get() = action == Intent.ACTION_SEND || action == Intent.ACTION_SEND_MULTIPLE

/** The files an intent offers. */
private fun Intent.streams(): List<Uri> = if (action == Intent.ACTION_SEND_MULTIPLE) {
    IntentCompat.getParcelableArrayListExtra(this, Intent.EXTRA_STREAM, Uri::class.java).orEmpty()
} else {
    listOfNotNull(IntentCompat.getParcelableExtra(this, Intent.EXTRA_STREAM, Uri::class.java))
}

/** What `intent` shares. Reads its files: not for the main thread. */
fun sharedBy(intent: Intent, resolver: ContentResolver, ownPackage: String): SharedContent {
    val files = intent.streams()
        // Only what another app's provider hands over: a path could name one of our own files.
        .filter { it.scheme == ContentResolver.SCHEME_CONTENT && it.authority?.startsWith(ownPackage) != true }
        .take(FILES_MAX)
        .mapNotNull { resolver.file(it) }
    return SharedContent(
        title = intent.getCharSequenceExtra(Intent.EXTRA_SUBJECT)?.toString().orEmpty(),
        text = intent.getCharSequenceExtra(Intent.EXTRA_TEXT)?.toString().orEmpty(),
        files = files
    )
}

/** The file at `address`, or null when it cannot be read. */
private fun ContentResolver.file(address: Uri): SharedFile? = try {
    openInputStream(address)?.use { SharedFile(nameOf(address), it.upToLimit()) }
} catch (_: IOException) {
    null
} catch (_: SecurityException) {
    // The permission to read it did not come with it.
    null
}

/** What the stream holds, or a little over the limit of it, which is enough to refuse it in words. */
private fun InputStream.upToLimit(): ByteArray {
    val read = ByteArrayOutputStream()
    val block = ByteArray(BLOCK)
    while (read.size() <= ATTACHMENT_BYTES_MAX) {
        val count = read(block)
        if (count < 0) break
        read.write(block, 0, count)
    }
    return read.toByteArray()
}

/** What the file is called, with the ending its kind calls for when it has none. */
private fun ContentResolver.nameOf(address: Uri): String {
    val said = query(address, arrayOf(OpenableColumns.DISPLAY_NAME), null, null, null)?.use { row ->
        if (row.moveToFirst()) row.getString(0) else null
    }
    val name = (said ?: address.lastPathSegment ?: "file").substringAfterLast('/')
    if ('.' in name) return name
    val ending = MimeTypeMap.getSingleton().getExtensionFromMimeType(getType(address))
    return if (ending == null) name else "$name.$ending"
}
