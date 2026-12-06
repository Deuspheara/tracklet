/** A CSV import's report as the server writes it. */
package app.tavren.tracklet.network

import app.tavren.tracklet.model.ImportColumn
import app.tavren.tracklet.model.ImportProblem
import app.tavren.tracklet.model.ImportReport
import kotlinx.serialization.json.JsonArray
import kotlinx.serialization.json.JsonElement
import kotlinx.serialization.json.JsonObject
import kotlinx.serialization.json.JsonPrimitive
import kotlinx.serialization.json.contentOrNull
import kotlinx.serialization.json.intOrNull

private fun JsonElement?.texts(): List<String> = (this as? JsonArray).orEmpty().mapNotNull {
    (it as? JsonPrimitive)?.takeIf { p -> p.isString }?.contentOrNull
}

internal fun JsonObject.toImportReport(): ImportReport = ImportReport(
    headers = this["headers"].texts(),
    columns = (this["columns"] as? JsonArray).orEmpty().map { ImportColumn.of((it as? JsonPrimitive)?.contentOrNull) },
    rows = (this["rows"] as? JsonPrimitive)?.intOrNull ?: 0,
    ready = (this["ready"] as? JsonPrimitive)?.intOrNull ?: 0,
    preview = this["preview"].texts(),
    problems = (this["problems"] as? JsonArray).orEmpty().mapNotNull { problem ->
        val row = problem as? JsonObject ?: return@mapNotNull null
        ImportProblem(
            (row["row"] as? JsonPrimitive)?.intOrNull ?: 0,
            (row["message"] as? JsonPrimitive)?.contentOrNull.orEmpty()
        )
    },
    newLabels = this["new_labels"].texts(),
    created = this["created"].texts()
)
