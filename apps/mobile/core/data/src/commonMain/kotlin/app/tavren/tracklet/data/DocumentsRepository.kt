package app.tavren.tracklet.data

import app.tavren.tracklet.model.Document
import app.tavren.tracklet.model.Line
import app.tavren.tracklet.network.TrackletApi
import kotlin.uuid.ExperimentalUuidApi
import kotlin.uuid.Uuid

/** Documents, asked of the server when they are shown and changed there at once. */
interface DocumentsRepository {
    suspend fun documents(): List<Document>

    /** Make an empty document on `teamId`, or on none; gives its id. `at` is the moment, in milliseconds. */
    suspend fun create(teamId: String?, at: Long): String

    /** Keep a title and, when `lines` is not null, a text that was written from the version `base`. */
    suspend fun save(id: String, title: String?, lines: List<Line>?, base: String)

    suspend fun archive(id: String, at: Long)
}

@OptIn(ExperimentalUuidApi::class)
class DefaultDocumentsRepository(
    private val api: TrackletApi,
    private val places: Places,
    private val fetches: Fetches
) : DocumentsRepository {
    override suspend fun documents(): List<Document> {
        val place = places.require()
        return fetches.owned { api.documents(place.workspace) }
    }

    override suspend fun create(teamId: String?, at: Long): String {
        val place = places.require()
        val id = Uuid.random().toString()
        fetches.owned { api.createDocument(place.workspace, id, teamId, place.account, at, key()) }
        return id
    }

    override suspend fun save(id: String, title: String?, lines: List<Line>?, base: String) {
        val place = places.require()
        fetches.owned { api.saveDocument(place.workspace, id, title, lines, base, key()) }
    }

    override suspend fun archive(id: String, at: Long) {
        val place = places.require()
        fetches.owned { api.archiveDocument(place.workspace, id, at, key()) }
    }

    private fun key() = Uuid.random().toString()
}
