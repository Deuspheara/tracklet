/** What is done to an issue as a whole, and what a text shows that is not in it. */
package app.tavren.tracklet.network

import app.tavren.tracklet.model.BoxShape
import app.tavren.tracklet.model.Diagram
import app.tavren.tracklet.model.DiagramBox
import app.tavren.tracklet.model.DiagramLine
import app.tavren.tracklet.model.DiagramPoint
import app.tavren.tracklet.model.LinkPreview
import app.tavren.tracklet.model.MailPrefs
import app.tavren.tracklet.model.Milestone
import app.tavren.tracklet.model.PreviewKind
import app.tavren.tracklet.model.RelationKind
import app.tavren.tracklet.model.Reminder
import kotlinx.serialization.SerialName
import kotlinx.serialization.Serializable
import kotlinx.serialization.json.JsonArray
import kotlinx.serialization.json.JsonObject
import kotlinx.serialization.json.JsonObjectBuilder
import kotlinx.serialization.json.JsonPrimitive
import kotlinx.serialization.json.booleanOrNull
import kotlinx.serialization.json.buildJsonObject
import kotlinx.serialization.json.contentOrNull
import kotlinx.serialization.json.jsonArray
import kotlinx.serialization.json.longOrNull
import kotlinx.serialization.json.put
import kotlinx.serialization.json.putJsonArray
import kotlinx.serialization.json.putJsonObject

@Serializable
internal data class RelationBody(val kind: String, val other: String)

/** The kind as the server writes it: `blocked_by` and the like. */
internal fun RelationKind.word(): String = name.fold(StringBuilder()) { word, letter ->
    if (letter.isUpperCase() && word.isNotEmpty()) word.append('_')
    word.append(letter.lowercaseChar())
}.toString()

/** One change of one row, as `POST records` takes it. */
internal fun rowWrite(
    action: String,
    model: String,
    id: String? = null,
    fields: (JsonObjectBuilder.() -> Unit)? = null
) = buildJsonObject {
    putJsonArray("writes") {
        add(
            buildJsonObject {
                put("action", action)
                put("model", model)
                if (id != null) put("id", id)
                if (fields != null) putJsonObject("fields", fields)
            }
        )
    }
}

/** Several changes sent as one: all of them or none. */
internal fun together(changes: List<JsonObject>) = buildJsonObject {
    put("writes", JsonArray(changes.flatMap { it.getValue("writes").jsonArray }))
}

/** Several rows made together: all of them or none. */
internal fun insertRows(vararg rows: Triple<String, String?, JsonObjectBuilder.() -> Unit>) = buildJsonObject {
    putJsonArray("writes") {
        rows.forEach { (model, id, fields) ->
            add(
                buildJsonObject {
                    // A row without an id of its own is one whose id the server derives.
                    put("action", if (id == null) "put" else "insert")
                    put("model", model)
                    if (id != null) put("id", id)
                    putJsonObject("fields", fields)
                }
            )
        }
    }
}

/** Rows of any kind come as their fields by name. */
@Serializable
internal data class RecordsAnswer(val rows: List<JsonObject>)

internal fun JsonObject.words(field: String): String? = (this[field] as? JsonPrimitive)?.contentOrNull

internal fun JsonObject.number(field: String): Long? = (this[field] as? JsonPrimitive)?.longOrNull

/** A row that lacks what a milestone needs is left out. */
internal fun RecordsAnswer.toMilestones(): List<Milestone> = rows
    .sortedBy { it.words("sort_key").orEmpty() }
    .mapNotNull { row ->
        val id = row.words("id") ?: return@mapNotNull null
        val project = row.words("project_id") ?: return@mapNotNull null
        Milestone(
            id,
            project,
            row.words("name").orEmpty(),
            row.number("target_date"),
            row.number("completed_at") != null
        )
    }

/** No row means nothing was chosen: the server's default. */
internal fun RecordsAnswer.toMailPrefs(): MailPrefs {
    val row = rows.firstOrNull() ?: return MailPrefs()
    val usual = MailPrefs()
    return MailPrefs(
        enabled = row.flag("enabled") ?: usual.enabled,
        digest = row.flag("digest") ?: usual.digest,
        kinds = row.number("kinds")?.toInt() ?: usual.kinds
    )
}

private fun JsonObject.flag(field: String): Boolean? = (this[field] as? JsonPrimitive)?.booleanOrNull

internal fun RecordsAnswer.toReminder(): Reminder? = rows.firstNotNullOfOrNull { row ->
    val id = row.words("id") ?: return@firstNotNullOfOrNull null
    row.number("due_at")?.let { Reminder(id, it) }
}

@Serializable
internal data class UploadAsk(
    val workspace: String,
    @SerialName("issue_id") val issueId: String,
    val filename: String,
    val size: Long,
    @SerialName("content_type") val contentType: String
)

/** Where to send a file, and the name the server will know it by. */
@Serializable
internal data class UploadSlot(val url: String, @SerialName("s3_key") val storageKey: String)

@Serializable
internal data class DiagramBody(val source: String)

@Serializable
internal data class DiagramAnswer(
    val width: Float,
    val height: Float,
    val boxes: List<BoxDto>,
    val lines: List<PathDto>
) {
    fun toModel() = Diagram(
        width,
        height,
        boxes.map { box ->
            // A shape a newer server adds is drawn as a plain box.
            val shape = BoxShape.entries.firstOrNull { it.name.equals(box.shape, ignoreCase = true) } ?: BoxShape.Box
            DiagramBox(box.x, box.y, box.w, box.h, box.label, shape)
        },
        lines.map { path ->
            val points = path.points.filter { it.size >= 2 }.map { DiagramPoint(it[0], it[1]) }
            DiagramLine(points, path.label, path.arrow)
        }
    )
}

@Serializable
internal data class BoxDto(val x: Float, val y: Float, val w: Float, val h: Float, val label: String, val shape: String)

@Serializable
internal data class PathDto(val points: List<List<Float>>, val label: String, @SerialName("arrow") val arrow: Boolean)

@Serializable
internal data class LinkPreviewAnswer(val preview: PreviewDto? = null)

@Serializable
internal data class PreviewDto(
    val id: String,
    val provider: String,
    @SerialName("provider_name") val providerName: String,
    val kind: String,
    val title: String? = null,
    val author: String? = null,
    @SerialName("has_thumbnail") val hasThumbnail: Boolean = false
) {
    fun toModel(): LinkPreview? {
        // A kind a newer server adds shows as nothing rather than as a wrong icon.
        val known = PreviewKind.entries.firstOrNull { it.name.equals(kind, ignoreCase = true) } ?: return null
        val shown = title?.ifBlank { null }
        return LinkPreview(id, provider, providerName, known, shown, author?.ifBlank { null }, hasThumbnail)
    }
}
