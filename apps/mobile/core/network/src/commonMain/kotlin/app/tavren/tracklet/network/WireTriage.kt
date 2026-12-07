/** A team's triage queue and archive as the server writes them. */
package app.tavren.tracklet.network

import app.tavren.tracklet.model.PutAway
import app.tavren.tracklet.model.PutAwayIssue
import app.tavren.tracklet.model.TeamArchive
import app.tavren.tracklet.model.TriageQueue
import app.tavren.tracklet.model.WaitingIssue
import kotlinx.serialization.json.JsonArray
import kotlinx.serialization.json.JsonElement
import kotlinx.serialization.json.JsonObject
import kotlinx.serialization.json.JsonPrimitive
import kotlinx.serialization.json.booleanOrNull
import kotlinx.serialization.json.contentOrNull
import kotlinx.serialization.json.intOrNull
import kotlinx.serialization.json.longOrNull

private fun JsonElement?.rows(): List<JsonObject> = (this as? JsonArray).orEmpty().mapNotNull { it as? JsonObject }

private fun JsonElement?.text(): String? = (this as? JsonPrimitive)?.takeIf { it.isString }?.contentOrNull

private fun JsonElement?.number(): Long? = (this as? JsonPrimitive)?.longOrNull

private fun JsonObject.str(key: String) = this[key].text().orEmpty()

internal fun JsonObject.toTriageQueue(): TriageQueue = TriageQueue(
    enabled = (this["enabled"] as? JsonPrimitive)?.booleanOrNull == true,
    requirePriority = (this["require_priority"] as? JsonPrimitive)?.booleanOrNull == true,
    snoozed = (this["snoozed"] as? JsonPrimitive)?.intOrNull ?: 0,
    waiting = this["waiting"].rows().mapNotNull { row ->
        val issue = row["issue"] as? JsonObject ?: return@mapNotNull null
        WaitingIssue(
            id = issue["id"].text() ?: return@mapNotNull null,
            identifier = issue.str("identifier"),
            title = issue.str("title"),
            priority = issue["priority"].number()?.toInt() ?: 0,
            stateId = issue.str("state_id"),
            snoozedUntil = row["snoozed_until"].number()
        )
    }
)

private fun JsonElement?.putAwayIssues(): List<PutAwayIssue> = rows().mapNotNull { row ->
    val issue = row["issue"] as? JsonObject ?: return@mapNotNull null
    PutAwayIssue(
        issue["id"].text() ?: return@mapNotNull null,
        issue.str("identifier"),
        issue.str("title"),
        row["at"].number() ?: 0
    )
}

private fun JsonElement?.putAways(): List<PutAway> = rows().mapNotNull { row ->
    PutAway(row["id"].text() ?: return@mapNotNull null, row.str("name"), row["at"].number() ?: 0)
}

internal fun JsonObject.toTeamArchive(): TeamArchive = TeamArchive(
    keptDays = this["kept_days"].number()?.toInt() ?: 0,
    issues = this["issues"].putAwayIssues(),
    deleted = this["deleted"].putAwayIssues(),
    projects = this["projects"].putAways(),
    cycles = this["cycles"].putAways()
)
