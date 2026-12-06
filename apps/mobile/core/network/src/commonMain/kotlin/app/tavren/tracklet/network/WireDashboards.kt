/** Dashboards as `/api/web/records` writes them. */
package app.tavren.tracklet.network

import app.tavren.tracklet.model.DashTile
import app.tavren.tracklet.model.Dashboard
import app.tavren.tracklet.model.Grouping
import app.tavren.tracklet.model.InsightMeasure
import app.tavren.tracklet.model.TileKind
import app.tavren.tracklet.model.TileScope
import kotlinx.serialization.json.Json
import kotlinx.serialization.json.JsonArray
import kotlinx.serialization.json.JsonElement
import kotlinx.serialization.json.JsonObject
import kotlinx.serialization.json.JsonPrimitive
import kotlinx.serialization.json.contentOrNull

/** The charts a new dashboard starts with, as the desktop writes them. */
internal const val DEFAULT_TILES =
    """[{"kind":"columns","scope":"all","measure":"count","slice":"status","segment":null},""" +
        """{"kind":"trend","scope":"all","measure":"count","slice":"status","segment":null},""" +
        """{"kind":"columns","scope":"all","measure":"count","slice":"assignee","segment":"status"},""" +
        """{"kind":"columns","scope":"all","measure":"count","slice":"priority","segment":null}]"""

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

private fun tileOf(value: JsonElement): DashTile? {
    val tile = value as? JsonObject ?: return null
    val measure = InsightMeasure.entries.firstOrNull { it.wire == tile["measure"].text() }
    val kind = kinds[tile["kind"].text()]
    val scope = scopeOf(tile["scope"])
    return if (measure != null && kind != null && scope != null) {
        DashTile(kind, scope, measure, groupings[tile["slice"].text()], groupings[tile["segment"].text()])
    } else {
        null
    }
}

internal fun RecordsAnswer.toDashboards(): List<Dashboard> = rows.mapNotNull { row ->
    val id = row.words("id") ?: return@mapNotNull null
    val tiles = try {
        (Json.parseToJsonElement(row.words("tiles").orEmpty()) as? JsonArray).orEmpty().mapNotNull(::tileOf)
    } catch (_: kotlinx.serialization.SerializationException) {
        emptyList()
    }
    Dashboard(id, row.words("name").orEmpty(), row.words("creator_id").orEmpty(), tiles)
}.sortedBy { it.name.lowercase() }
