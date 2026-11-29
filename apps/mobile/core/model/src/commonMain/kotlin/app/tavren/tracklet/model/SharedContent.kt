/** What another app hands to Tracklet to make an issue of. */
package app.tavren.tracklet.model

/** A file shared with the app. */
class SharedFile(val name: String, val bytes: ByteArray)

/** `title` when the sharing app named what it shares, `text` its words or address. */
class SharedContent(val title: String = "", val text: String = "", val files: List<SharedFile> = emptyList()) {
    val isEmpty: Boolean get() = title.isBlank() && text.isBlank() && files.isEmpty()
}

/** The longest first line taken for a title. */
private const val TITLE_MAX = 200

/**
 * The title and description an issue made of this would start with. Without a name of its own, the
 * first line of the words is the title, unless it is an address or too long to be one.
 */
fun SharedContent.asIssue(): Pair<String, String> {
    val words = text.trim()
    val named = title.trim().replace("\n", " ")
    // Some apps give the same words as name and as text.
    if (named.isNotEmpty()) return named.take(TITLE_MAX) to words.takeIf { it != named }.orEmpty()
    val first = words.substringBefore('\n').trim()
    val isAddress = "://" in first && ' ' !in first
    if (first.isEmpty() || isAddress || first.length > TITLE_MAX) return "" to words
    return first to words.substringAfter('\n', "").trim()
}
