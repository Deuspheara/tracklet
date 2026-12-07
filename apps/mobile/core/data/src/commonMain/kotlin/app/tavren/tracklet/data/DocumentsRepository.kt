package app.tavren.tracklet.data

import app.tavren.tracklet.model.Document
import app.tavren.tracklet.model.DocumentComment
import app.tavren.tracklet.model.DocumentVersion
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

    /** The comments on a document, the oldest first. */
    suspend fun comments(documentId: String): List<DocumentComment>

    /** Write a comment on the passage `quote`, that began `offset` characters in; a reply names `parentId`. */
    suspend fun comment(document: Document, parentId: String?, quote: String, offset: Long, body: String, at: Long)

    /** Settle a thread, or open it again with a null `at`. */
    suspend fun resolve(commentId: String, at: Long?)

    /** The versions kept of a document, the newest first. */
    suspend fun versions(documentId: String): List<DocumentVersion>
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

    override suspend fun comments(documentId: String): List<DocumentComment> {
        val place = places.require()
        return fetches.owned { api.documentComments(place.workspace, documentId) }
    }

    override suspend fun comment(
        document: Document,
        parentId: String?,
        quote: String,
        offset: Long,
        body: String,
        at: Long
    ) {
        val place = places.require()
        val written = DocumentComment(Uuid.random().toString(), place.account, parentId, quote, offset, body, null, at)
        fetches.owned { api.addDocumentComment(place.workspace, document, written, key()) }
    }

    override suspend fun resolve(commentId: String, at: Long?) {
        val place = places.require()
        fetches.owned { api.resolveDocumentComment(place.workspace, commentId, at, key()) }
    }

    override suspend fun versions(documentId: String): List<DocumentVersion> {
        val place = places.require()
        return fetches.owned { api.documentVersions(place.workspace, documentId) }
    }

    private fun key() = Uuid.random().toString()
}
