/** Dashboards as `/api/web/records` writes them. */
package app.tavren.tracklet.network

import app.tavren.tracklet.model.DashTile
import app.tavren.tracklet.model.Dashboard
import app.tavren.tracklet.model.Grouping
import app.tavren.tracklet.model.InsightMeasure
import app.tavren.tracklet.model.TileEdit
import app.tavren.tracklet.model.TileKind
import app.tavren.tracklet.model.TileScope
import kotlinx.serialization.json.Json
import kotlinx.serialization.json.JsonArray
import kotlinx.serialization.json.JsonElement
import kotlinx.serialization.json.JsonNull
import kotlinx.serialization.json.JsonObject
import kotlinx.serialization.json.JsonPrimitive
import kotlinx.serialization.json.contentOrNull

/** The charts a new dashboard starts with, as the desktop writes them. */
internal const val DEFAULT_TILES =
    """[{"kind":"columns","scope":"all","measure":"count","slice":"status","segment":null},""" +
        """{"kind":"trend","scope":"all","measure":"count","slice":"status","segment":null},""" +
        """{"kind":"columns","scope":"all","measure":"count","slice":"assignee","segment":"status"},""" +
        """{"kind":"columns","scope":"all","measure":"count","slice":"priority","segment":null}]"""

/** The chart "Add chart" puts at the end, as the desktop does. */
private const val NEW_TILE = """{"kind":"columns","scope":"all","measure":"count","slice":"status","segment":null}"""

private val kinds = mapOf("columns" to TileKind.Columns, "trend" to TileKind.Trend, "number" to TileKind.Number)

private val groupings = mapOf(
    "status" to Grouping.Status,
    "assignee" to Grouping.Assignee,
    "priority" to Grouping.Priority,
    "project" to Grouping.Project,
    "cycle" to Grouping.Cycle,
    "team" to Grouping.Team
)

private fun JsonElement?.text(): String? = (this as? JsonPrimitive)?.contentOrNull

private fun scopeOf(value: JsonElement?): TileScope? = when (value) {
    is JsonPrimitive -> TileScope.All.takeIf { value.contentOrNull == "all" }

    is JsonObject -> value.entries.singleOrNull()?.let { (kind, id) ->
        val own = id.text() ?: return null
        when (kind) {
            "team" -> TileScope.Team(own)
            "project" -> TileScope.Project(own)
            "view" -> TileScope.View(own)
            else -> null
        }
    }

    else -> null
}

private fun tileOf(at: Int, value: JsonElement): DashTile? {
    val tile = value as? JsonObject ?: return null
    val measure = InsightMeasure.entries.firstOrNull { it.wire == tile["measure"].text() }
    val kind = kinds[tile["kind"].text()]
    val scope = scopeOf(tile["scope"])
    return if (measure != null && kind != null && scope != null) {
        DashTile(kind, scope, measure, groupings[tile["slice"].text()], groupings[tile["segment"].text()], at)
    } else {
        null
    }
}

internal fun RecordsAnswer.toDashboards(): List<Dashboard> = rows.mapNotNull { row ->
    val id = row.words("id") ?: return@mapNotNull null
    val tiles = rawTiles(row.words("tiles")).mapIndexedNotNull(::tileOf)
    Dashboard(id, row.words("name").orEmpty(), row.words("creator_id").orEmpty(), tiles)
}.sortedBy { it.name.lowercase() }

private fun rawTiles(text: String?): List<JsonElement> = try {
    (Json.parseToJsonElement(text.orEmpty()) as? JsonArray).orEmpty()
} catch (_: kotlinx.serialization.SerializationException) {
    emptyList()
}

/** The words of a dashboard's `tiles`, or null if it is not among the rows. */
internal fun RecordsAnswer.tilesOf(id: String): String? = rows.firstOrNull { it.words("id") == id }?.words("tiles")

/**
 * The words of `tiles` after `edit`. Charts and fields this build does not know are kept as they
 * were. A change to a chart that is no longer there changes nothing.
 */
fun editTiles(tiles: String, edit: TileEdit): String {
    val all = rawTiles(tiles).toMutableList()
    fun set(at: Int, field: String, value: JsonElement) {
        val tile = all.getOrNull(at) as? JsonObject ?: return
        all[at] = JsonObject(tile + (field to value))
    }
    when (edit) {
        TileEdit.Add -> all.add(Json.parseToJsonElement(NEW_TILE))

        is TileEdit.Kind -> set(edit.at, "kind", JsonPrimitive(edit.kind.name.lowercase()))

        is TileEdit.Scope -> set(edit.at, "scope", edit.scope.wire())

        is TileEdit.Measure -> set(edit.at, "measure", JsonPrimitive(edit.measure.wire))

        is TileEdit.Slice -> set(edit.at, "slice", JsonPrimitive(edit.slice.name.lowercase()))

        is TileEdit.Segment -> set(
            edit.at,
            "segment",
            if (edit.segment == Grouping.None) JsonNull else JsonPrimitive(edit.segment.name.lowercase())
        )

        is TileEdit.Duplicate -> all.getOrNull(edit.at)?.let { all.add(edit.at + 1, it) }

        is TileEdit.Move -> if (edit.at in all.indices && edit.at + edit.by in all.indices) {
            all[edit.at] = all.set(edit.at + edit.by, all[edit.at])
        }

        is TileEdit.Remove -> if (edit.at in all.indices) all.removeAt(edit.at)
    }
    return JsonArray(all).toString()
}

private fun TileScope.wire(): JsonElement = when (this) {
    TileScope.All -> JsonPrimitive("all")
    is TileScope.Team -> JsonObject(mapOf("team" to JsonPrimitive(id)))
    is TileScope.Project -> JsonObject(mapOf("project" to JsonPrimitive(id)))
    is TileScope.View -> JsonObject(mapOf("view" to JsonPrimitive(id)))
}
