package app.tavren.tracklet.data

import app.tavren.tracklet.model.Diagram
import app.tavren.tracklet.model.LinkPreview
import app.tavren.tracklet.model.TrackletException
import app.tavren.tracklet.model.attachedFile
import app.tavren.tracklet.model.isFlowchart
import app.tavren.tracklet.model.mayPreview
import app.tavren.tracklet.network.TrackletApi
import kotlinx.coroutines.flow.first
import kotlinx.coroutines.sync.Mutex
import kotlinx.coroutines.sync.withLock
import kotlinx.serialization.SerializationException
import kotlinx.serialization.json.Json

/** What texts and issues show that is not in them: attached files, drawn diagrams, link previews. */
interface Media {
    /**
     * An address the file `link` names can be had from now: a signed one for an attachment, the
     * link itself for a picture on the web. Null when it cannot be had.
     */
    suspend fun address(link: String): String?

    /** The drawing of a diagram written as text, or null when there is none to show. */
    suspend fun diagram(source: String): Diagram?

    /**
     * What the server says of a link to Figma, Loom, YouTube, Vimeo or Miro, kept for the session.
     * Null when it shows as a plain link, and when it cannot be asked: nothing is reported.
     */
    suspend fun preview(link: String): LinkPreview?

    /** The thumbnail of a preview, through the server; null when it cannot be had. */
    suspend fun thumbnail(previewId: String): ByteArray?
}

/** How many thumbnails are kept in memory. */
private const val KEPT_THUMBNAILS = 24

/** A little less than the server lets a signed address live. */
private const val ADDRESS_MILLIS = 4 * 60_000L

class DefaultMedia(private val api: TrackletApi, private val places: Places, private val fetches: Fetches) : Media {
    private val lock = Mutex()

    /** Signed addresses, by workspace and attachment, with when each was given. */
    private val addresses = mutableMapOf<String, Pair<String, Long>>()

    /** What the server said of each link, by workspace; an answer of no preview is kept too. */
    private val previews = mutableMapOf<String, LinkPreview?>()

    /** The latest thumbnails, the oldest first. */
    private val thumbnails = LinkedHashMap<String, ByteArray>()

    override suspend fun address(link: String): String? {
        val id = attachedFile(link) ?: return link.takeIf { it.startsWith("https://") }
        val place = places.now.value ?: return null
        val key = "${place.name}/$id"
        lock.withLock {
            addresses[key]?.takeIf { fetches.time() - it.second < ADDRESS_MILLIS }?.let { return it.first }
        }
        return quietly {
            api.attachmentLink(place.workspace, id).also { lock.withLock { addresses[key] = it to fetches.time() } }
        }
    }

    override suspend fun diagram(source: String): Diagram? {
        val place = places.now.value ?: return null
        if (!isFlowchart(source)) return null
        // The same text is always drawn the same way: once is enough.
        val name = "diagram:${source.hashCode()}:${source.length}"
        place.store.preference(name).first()?.let { kept ->
            try {
                return Json.decodeFromString(Diagram.serializer(), kept)
            } catch (_: SerializationException) {
                // Another version's shape: it is drawn again.
            }
        }
        return quietly {
            api.diagram(source).also {
                place.store.savePreference(name, Json.encodeToString(Diagram.serializer(), it))
            }
        }
    }

    override suspend fun preview(link: String): LinkPreview? {
        val place = places.now.value?.takeIf { mayPreview(link) } ?: return null
        val key = "${place.workspace}/$link"
        lock.withLock { if (key in previews) return previews[key] }
        // Failing to ask is not kept: the link is asked again the next time it is shown.
        val answer = try {
            fetches.owned { api.linkPreview(place.workspace, link) }
        } catch (_: TrackletException) {
            return null
        }
        lock.withLock { previews[key] = answer }
        return answer
    }

    override suspend fun thumbnail(previewId: String): ByteArray? {
        val place = places.now.value ?: return null
        val key = "${place.workspace}/$previewId"
        lock.withLock { thumbnails[key]?.let { return it } }
        val bytes = quietly { api.linkPreviewThumbnail(place.workspace, previewId) } ?: return null
        lock.withLock {
            thumbnails[key] = bytes
            if (thumbnails.size > KEPT_THUMBNAILS) thumbnails.remove(thumbnails.keys.first())
        }
        return bytes
    }

    /** What cannot be had is shown as its name or its words instead. */
    private suspend fun <T> quietly(request: suspend () -> T): T? = try {
        fetches.owned(request)
    } catch (_: TrackletException) {
        null
    }
}
