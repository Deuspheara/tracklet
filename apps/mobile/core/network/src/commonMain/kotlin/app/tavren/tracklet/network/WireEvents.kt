/** The event stream of `/api/web`: Server-Sent Events and what they carry. */
package app.tavren.tracklet.network

import app.tavren.tracklet.model.Changes
import app.tavren.tracklet.model.LiveEvent
import kotlinx.serialization.SerialName
import kotlinx.serialization.Serializable
import kotlinx.serialization.SerializationException
import kotlinx.serialization.json.Json

/** A server older than this app sends the names of what changed, and nothing else. */
@Serializable
internal data class ChangeDto(
    val models: List<String> = emptyList(),
    val cursor: Long? = null,
    val removed: Map<String, List<String>> = emptyMap(),
    val issues: List<String>? = null
)

@Serializable
internal data class ReadyDto(val cursor: Long? = null, val resumed: Boolean = false)

private val json = Json { ignoreUnknownKeys = true }

/** Gathers the lines of a Server-Sent Events stream into the events they spell. */
internal class EventLines {
    private var name = ""
    private var id: String? = null
    private val data = StringBuilder()

    /** The event `line` completes, if it completes one the app knows. */
    fun read(line: String): LiveEvent? {
        if (line.isEmpty()) return finish()
        // A line starting with a colon only keeps the connection open.
        val field = line.substringBefore(':')
        val value = line.substringAfter(':', "").removePrefix(" ")
        when (field) {
            "event" -> name = value

            "id" -> id = value

            "data" -> {
                if (data.isNotEmpty()) data.append('\n')
                data.append(value)
            }
        }
        return null
    }

    private fun finish(): LiveEvent? {
        val event = liveEvent(name, data.toString(), id?.toLongOrNull())
        name = ""
        data.clear()
        return event
    }
}

private fun liveEvent(name: String, data: String, id: Long?): LiveEvent? = try {
    when (name) {
        "ready" -> json.decodeFromString(ReadyDto.serializer(), data)
            .let { LiveEvent.Ready(it.cursor ?: id, it.resumed) }

        "change" -> json.decodeFromString(ChangeDto.serializer(), data).let {
            LiveEvent.Changed(Changes(it.cursor ?: id, it.models.toSet(), it.removed, it.issues))
        }

        "resync" -> LiveEvent.Resync(id)

        // Presence, and whatever a newer server adds.
        else -> null
    }
} catch (_: SerializationException) {
    // An event this version cannot read says only that something happened.
    LiveEvent.Resync(id)
} catch (_: IllegalArgumentException) {
    LiveEvent.Resync(id)
}
