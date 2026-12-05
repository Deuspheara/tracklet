/**
 * Which links of a text get a preview card, as the web app picks them
 * (`apps/web/src/features/link-previews/links.ts`). Pure: nothing is asked here. The server decides
 * what a link previews as; this only spares it the links it would refuse anyway.
 */
package app.tavren.tracklet.model

/** Hosts of the allow-listed providers (Figma, Loom, YouTube, Vimeo, Miro). */
private val PREVIEW_HOSTS = setOf(
    "figma.com",
    "www.figma.com",
    "loom.com",
    "www.loom.com",
    "youtube.com",
    "www.youtube.com",
    "m.youtube.com",
    "youtu.be",
    "vimeo.com",
    "www.vimeo.com",
    "miro.com"
)

/** At most this many cards under one text. */
const val MAX_PREVIEW_CARDS = 4

private const val LONGEST_LINK = 2000

private val BARE = Regex("""https?://[^\s<>"']+""")
private val TRAILING = Regex("""[).,;:!?]+$""")

/**
 * The host of an http(s) link, lowercased, or null for any other link, one with a name and
 * password or a port, or one too long to be asked about.
 */
private fun hostOf(link: String): String? {
    val trimmed = link.trim()
    if (trimmed.length > LONGEST_LINK) return null
    val scheme = trimmed.substringBefore("://", "").lowercase()
    if (scheme != "http" && scheme != "https") return null
    val authority = trimmed.substringAfter("://").takeWhile { it != '/' && it != '?' && it != '#' }
    if ('@' in authority || ':' in authority || authority.isEmpty()) return null
    return authority.lowercase()
}

/** Whether the server may have a preview of `link`. */
fun mayPreview(link: String): Boolean = hostOf(link) in PREVIEW_HOSTS

/** The links of a text that may have a card, in order, once each, without their fragment. */
fun previewLinks(lines: List<Line>): List<String> {
    val found = mutableListOf<String>()
    fun add(link: String) {
        val clean = link.substringBefore('#').replace(TRAILING, "")
        if (mayPreview(clean) && clean !in found) found += clean
    }
    val spans = lines.filter { it.kind != LineKind.Code }.flatMap { it.spans }.filter { !it.code }
    for (span in spans) {
        val link = span.link
        if (link != null) add(link) else BARE.findAll(span.text).forEach { add(it.value) }
    }
    return found.take(MAX_PREVIEW_CARDS)
}
