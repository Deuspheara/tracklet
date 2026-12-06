/** What the agent's tools answered, read for showing: which card fits it. */
package app.tavren.tracklet.network

import app.tavren.tracklet.model.AgentApproval
import app.tavren.tracklet.model.AgentIssue
import app.tavren.tracklet.model.AgentProject
import app.tavren.tracklet.model.AgentResult
import kotlinx.serialization.json.JsonArray
import kotlinx.serialization.json.JsonElement
import kotlinx.serialization.json.JsonObject
import kotlinx.serialization.json.JsonPrimitive
import kotlinx.serialization.json.booleanOrNull
import kotlinx.serialization.json.contentOrNull
import kotlinx.serialization.json.intOrNull
import kotlinx.serialization.json.longOrNull

private fun JsonElement?.text(): String? = (this as? JsonPrimitive)?.takeIf { it.isString }?.contentOrNull

private fun JsonElement?.whole(): Int? = (this as? JsonPrimitive)?.intOrNull

private fun JsonElement?.objects(): List<JsonObject>? = (this as? JsonArray)?.mapNotNull { it as? JsonObject }

/** The lists that only need their names said. */
private val LISTS = listOf("teams", "labels", "cycles", "initiatives", "documents", "views", "dashboards")

private fun JsonObject.toIssue(): AgentIssue? {
    val identifier = this["identifier"].text() ?: return null
    val title = this["title"].text() ?: return null
    val state = this["state"]
    return AgentIssue(
        identifier,
        title,
        state = state.text() ?: (state as? JsonObject)?.get("name").text() ?: this["status"].text(),
        assignee = this["assignee"].text(),
        project = this["project"].text()
    )
}

private fun JsonObject.toProject(): AgentProject? = AgentProject(
    name = this["name"].text() ?: return null,
    status = this["status"].text(),
    done = this["done"].whole(),
    issues = this["issues"].whole()
)

/** The card that shows `result`, or null for what only needs saying. */
internal fun JsonElement?.toAgentResult(): AgentResult? {
    val answer = this as? JsonObject ?: return null
    val single = (answer["issue"] as? JsonObject ?: answer).toIssue()
    return answer["issues"].objects()?.let { rows ->
        val issues = rows.mapNotNull { it.toIssue() }
        AgentResult.Issues(issues, answer["total"].whole() ?: issues.size)
    } ?: single?.let { AgentResult.Issues(listOf(it), 1) }
        ?: answer["projects"].objects()?.let { rows -> AgentResult.Projects(rows.mapNotNull { it.toProject() }) }
        ?: answer.names()
}

/** The first of the lists that only need their names said. */
private fun JsonObject.names(): AgentResult? {
    val rows = LISTS.firstNotNullOfOrNull { this[it].objects() } ?: return null
    val names = rows.mapNotNull { it["name"].text() ?: it["title"].text() ?: it["key"].text() }
    return names.takeIf { it.isNotEmpty() }?.let { AgentResult.Names(it) }
}

internal fun JsonObject.toAgentApproval(): AgentApproval? = AgentApproval(
    id = this["id"].text() ?: return null,
    why = this["why"].text().orEmpty(),
    summary = this["summary"].text().orEmpty(),
    effect = this["effect"].text().orEmpty(),
    inRun = this["run_id"].text() != null,
    requestedFor = this["requested_for"].text().orEmpty(),
    requestedName = this["requested_name"].text(),
    expiresAt = (this["expires_at"] as? JsonPrimitive)?.longOrNull ?: 0,
    hidden = (this["hidden"] as? JsonPrimitive)?.booleanOrNull == true
)
