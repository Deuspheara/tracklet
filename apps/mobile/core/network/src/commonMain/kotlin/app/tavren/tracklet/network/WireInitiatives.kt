/** Initiatives as `/api/web/records` writes them. */
package app.tavren.tracklet.network

import app.tavren.tracklet.model.Health
import app.tavren.tracklet.model.Initiative
import app.tavren.tracklet.model.InitiativeStatus
import app.tavren.tracklet.model.ProjectUpdate
import kotlinx.serialization.Serializable

/** Several listings in one answer. */
@Serializable
internal data class ManyRecordsAnswer(val listings: List<RecordsAnswer>)

/** The kinds an initiative's page is made of, in the order they are asked for. */
internal const val INITIATIVE_LISTINGS = "initiative,initiative_project,initiative_update,initiative_plan"

private const val INITIATIVE_KINDS = 4

private val statuses = InitiativeStatus.entries
private val healths = listOf(Health.OnTrack, Health.AtRisk, Health.OffTrack)

internal fun ManyRecordsAnswer.toInitiatives(): List<Initiative> {
    val kinds = listings.map { it.rows } + List(INITIATIVE_KINDS) { emptyList() }
    val initiatives = kinds[0]
    val memberships = kinds[1]
    val updates = kinds[2]
    val plans = kinds[3]
    val projects = memberships.groupBy({ it.words("initiative_id") }, { it.words("project_id") })
    val written = updates.groupBy { it.words("initiative_id") }
    val parents = plans.associate { it.words("initiative_id") to it.words("parent_id") }
    return initiatives.mapNotNull { row ->
        val id = row.words("id") ?: return@mapNotNull null
        // Archived initiatives are not listed.
        if (row.number("archived_at") != null) return@mapNotNull null
        Initiative(
            id = id,
            name = row.words("name").orEmpty(),
            summary = row.words("summary").orEmpty(),
            description = row.words("description").orEmpty(),
            status = statuses.getOrElse(row.number("status")?.toInt() ?: 0) { InitiativeStatus.Planned },
            ownerId = row.words("owner_id"),
            targetOn = row.number("target_date"),
            parentId = parents[id],
            projectIds = projects[id].orEmpty().filterNotNull().distinct(),
            updates = written[id].orEmpty().mapNotNull { update ->
                val at = update.number("created_at") ?: return@mapNotNull null
                val health = healths.getOrElse(update.number("health")?.toInt() ?: 0) { Health.OnTrack }
                ProjectUpdate(
                    update.words("id") ?: return@mapNotNull null,
                    update.words("author_id"),
                    health,
                    update.words("body").orEmpty(),
                    at
                )
            }.sortedByDescending { it.at }
        )
    }
}

internal fun Health.number(): Int = healths.indexOf(this)
