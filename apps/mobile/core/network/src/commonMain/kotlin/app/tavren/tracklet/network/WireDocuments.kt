/** Documents as `/api/web/records` gives and takes them. */
package app.tavren.tracklet.network

import app.tavren.tracklet.model.Description
import app.tavren.tracklet.model.Document
import app.tavren.tracklet.model.DocumentComment
import app.tavren.tracklet.model.DocumentVersion
import app.tavren.tracklet.model.Line
import kotlinx.serialization.SerializationException
import kotlinx.serialization.json.Json
import kotlinx.serialization.json.JsonArray
import kotlinx.serialization.json.JsonElement
import kotlinx.serialization.json.JsonObject
import kotlinx.serialization.json.JsonPrimitive
import kotlinx.serialization.json.booleanOrNull
import kotlinx.serialization.json.buildJsonObject
import kotlinx.serialization.json.put
import kotlinx.serialization.json.putJsonArray

private val reader = Json { ignoreUnknownKeys = true }

/** The text of a row's rich field, `{version, lines}`; empty when it cannot be read. */
private fun JsonObject.text(field: String): Description = try {
    this[field]?.let { reader.decodeFromJsonElement(DescriptionDto.serializer(), it).toModel() } ?: Description()
} catch (_: SerializationException) {
    Description()
}

/** The live documents, by title. */
internal fun RecordsAnswer.toDocuments(): List<Document> = rows.mapNotNull { row ->
    val id = row.words("id") ?: return@mapNotNull null
    if (row.number("archived_at") != null) return@mapNotNull null
    Document(
        id = id,
        title = row.words("title").orEmpty().trim(),
        teamId = row.words("team_id"),
        projectId = row.words("project_id"),
        issueId = row.words("issue_id"),
        creatorId = row.words("creator_id").orEmpty(),
        createdAt = row.number("created_at") ?: 0,
        template = (row["is_template"] as? JsonPrimitive)?.booleanOrNull == true,
        text = row.text("content")
    )
}.sortedBy { it.title.lowercase() }

/** Writes that give a document its title and, if `lines` is not null, its text, unless it changed since `base`. */
internal fun documentSave(id: String, title: String?, lines: List<Line>?, base: String): JsonObject = buildJsonObject {
    putJsonArray("writes") {
        if (title != null) {
            add(
                buildJsonObject {
                    put("action", "update")
                    put("model", "document")
                    put("id", id)
                    put("fields", buildJsonObject { put("title", title) })
                }
            )
        }
        if (lines != null) {
            add(
                buildJsonObject {
                    put("action", "text")
                    put("model", "document")
                    put("id", id)
                    put("field", "content")
                    put("lines", linesJson(lines))
                    put("base_version", base)
                }
            )
        }
    }
}

private fun linesJson(lines: List<Line>): JsonElement =
    JsonArray(lines.map { reader.encodeToJsonElement(LineDto.serializer(), it.toDto()) })

internal fun RecordsAnswer.toDocumentComments(): List<DocumentComment> = rows.mapNotNull { row ->
    val id = row.words("id") ?: return@mapNotNull null
    DocumentComment(
        id = id,
        authorId = row.words("author_id").orEmpty(),
        parentId = row.words("parent_id"),
        quote = row.words("quote").orEmpty(),
        offset = row.number("offset") ?: 0,
        body = row.words("body").orEmpty(),
        resolvedAt = row.number("resolved_at"),
        createdAt = row.number("created_at") ?: 0
    )
}.sortedBy { it.createdAt }

/** The versions of a document, the newest first. */
internal fun RecordsAnswer.toDocumentVersions(): List<DocumentVersion> = rows.mapNotNull { row ->
    val id = row.words("id") ?: return@mapNotNull null
    DocumentVersion(
        id = id,
        title = row.words("title").orEmpty(),
        authorId = row.words("author_id").orEmpty(),
        createdAt = row.number("created_at") ?: 0,
        text = row.text("content")
    )
}.sortedByDescending { it.createdAt }
