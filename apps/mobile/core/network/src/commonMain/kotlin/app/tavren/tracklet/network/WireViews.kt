/** How a list is laid out and narrowed, in the JSON `/api/web` shares with saved views. */
package app.tavren.tracklet.network

import app.tavren.tracklet.model.IssueFilter
import app.tavren.tracklet.model.ListView
import kotlinx.serialization.json.JsonObject
import kotlinx.serialization.json.add
import kotlinx.serialization.json.addJsonObject
import kotlinx.serialization.json.buildJsonObject
import kotlinx.serialization.json.put
import kotlinx.serialization.json.putJsonArray

/** The `display` parameter; nothing for the server's own layout. */
internal fun ListView.parameter(): String? = takeIf { it != ListView() }?.let {
    buildJsonObject {
        put("grouping", it.grouping.name)
        put("ordering", it.ordering.name)
        put("completed", it.completed.name)
        put("show_sub_issues", it.subIssues)
    }.toString()
}

/** The `filter` parameter; nothing when nothing narrows. */
internal fun IssueFilter.parameter(cycle: String? = null): String? =
    takeIf { !it.isEmpty || cycle != null }?.let { asJson(cycle).toString() }

private fun IssueFilter.asJson(cycle: String? = null): JsonObject = buildJsonObject {
    putJsonArray("clauses") {
        fun clause(field: String, values: Collection<Any>) {
            if (values.isEmpty()) return
            addJsonObject {
                put("f", field)
                put("o", "is")
                putJsonArray("v") {
                    values.forEach { if (it is Int) add(it) else add(it.toString()) }
                }
            }
        }
        // The server names statuses and priorities by their numbers.
        clause("status", statuses.map { it.ordinal }.sorted())
        clause("priority", priorities.map { it.ordinal }.sorted())
        clause("label", labelIds.sorted())
        clause("project", projectIds.sorted())
        clause("assignee", assigneeIds.sorted())
        clause("cycle", listOfNotNull(cycle))
    }
}

/** What a saved view stores: the filter's JSON with the layout in its `display`. */
internal fun storedView(filter: IssueFilter, view: ListView): String = buildJsonObject {
    filter.asJson().forEach { (key, value) -> put(key, value) }
    put(
        "display",
        buildJsonObject {
            put("grouping", view.grouping.name)
            put("ordering", view.ordering.name)
            put("completed", view.completed.name)
            put("show_sub_issues", view.subIssues)
        }
    )
}.toString()
