package app.tavren.tracklet.data

import app.tavren.tracklet.model.TextDraft
import kotlinx.coroutines.flow.first
import kotlinx.serialization.KSerializer
import kotlinx.serialization.SerializationException
import kotlinx.serialization.json.Json

/** Words being written, kept on the phone until they are sent, each under a name. */
interface Drafts {
    /** The draft of that name; none while signed out. */
    suspend fun <T> read(name: String, shape: KSerializer<T>): T?

    /** Keep `draft`, or with null forget the one of that name. Signed out, there is nowhere to keep it. */
    suspend fun <T> keep(name: String, shape: KSerializer<T>, draft: T?)

    /** What a file that is part of a draft holds. */
    suspend fun keepFile(id: String, bytes: ByteArray)

    suspend fun file(id: String): ByteArray?

    suspend fun dropFile(id: String)

    suspend fun text(name: String): TextDraft? = read(name, TextDraft.serializer())

    suspend fun keepText(name: String, draft: TextDraft?) = keep(name, TextDraft.serializer(), draft)
}

class DefaultDrafts(private val places: Places) : Drafts {
    override suspend fun keepFile(id: String, bytes: ByteArray) = places.require().store.keepFile(id, bytes)

    override suspend fun file(id: String): ByteArray? = places.require().store.file(id)

    override suspend fun dropFile(id: String) = places.require().store.dropFile(id)

    override suspend fun <T> read(name: String, shape: KSerializer<T>): T? {
        // A screen can still be up as the app leaves a workspace: that is no failure.
        val kept = places.now.value?.store?.preference("draft:$name")?.first()
        if (kept.isNullOrEmpty()) return null
        return try {
            Json.decodeFromString(shape, kept)
        } catch (_: SerializationException) {
            // Written by another version in another shape: there is no draft.
            null
        }
    }

    override suspend fun <T> keep(name: String, shape: KSerializer<T>, draft: T?) {
        val store = places.now.value?.store ?: return
        store.savePreference("draft:$name", draft?.let { Json.encodeToString(shape, it) }.orEmpty())
    }
}
