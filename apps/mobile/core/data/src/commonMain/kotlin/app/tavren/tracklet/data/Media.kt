package app.tavren.tracklet.data

import app.tavren.tracklet.model.Diagram
import app.tavren.tracklet.model.TrackletException
import app.tavren.tracklet.model.attachedFile
import app.tavren.tracklet.model.isFlowchart
import app.tavren.tracklet.network.TrackletApi
import kotlinx.coroutines.flow.first
import kotlinx.coroutines.sync.Mutex
import kotlinx.coroutines.sync.withLock
import kotlinx.serialization.SerializationException
import kotlinx.serialization.json.Json

/** What texts and issues show that is not in them: attached files and drawn diagrams. */
interface Media {
    /**
     * An address the file `link` names can be had from now: a signed one for an attachment, the
     * link itself for a picture on the web. Null when it cannot be had.
     */
    suspend fun address(link: String): String?

    /** The drawing of a diagram written as text, or null when there is none to show. */
    suspend fun diagram(source: String): Diagram?
}

/** A little less than the server lets a signed address live. */
private const val ADDRESS_MILLIS = 4 * 60_000L

class DefaultMedia(private val api: TrackletApi, private val places: Places, private val fetches: Fetches) : Media {
    private val lock = Mutex()

    /** Signed addresses, by workspace and attachment, with when each was given. */
    private val addresses = mutableMapOf<String, Pair<String, Long>>()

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

    /** What cannot be had is shown as its name or its words instead. */
    private suspend fun <T> quietly(request: suspend () -> T): T? = try {
        fetches.owned(request)
    } catch (_: TrackletException) {
        null
    }
}
