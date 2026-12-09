/** Projects, saved views and updates as `/api/web` writes them. */
package app.tavren.tracklet.network

import app.tavren.tracklet.model.Completed
import app.tavren.tracklet.model.Grouping
import app.tavren.tracklet.model.Health
import app.tavren.tracklet.model.ListView
import app.tavren.tracklet.model.Ordering
import app.tavren.tracklet.model.ProjectDependency
import app.tavren.tracklet.model.ProjectInfo
import app.tavren.tracklet.model.ProjectStatus
import app.tavren.tracklet.model.ProjectUpdate
import app.tavren.tracklet.model.SavedView
import kotlin.time.Clock
import kotlinx.datetime.TimeZone
import kotlinx.datetime.toLocalDateTime
import kotlinx.serialization.SerialName
import kotlinx.serialization.Serializable
import kotlinx.serialization.json.Json
import kotlinx.serialization.json.JsonObject
import kotlinx.serialization.json.JsonPrimitive
import kotlinx.serialization.json.booleanOrNull
import kotlinx.serialization.json.contentOrNull

@Serializable
internal data class ProjectInfoDto(
    val id: String,
    val name: String,
    val summary: String,
    val status: String,
    val color: String,
    val priority: Int,
    @SerialName("label_ids") val labelIds: List<String>,
    @SerialName("team_ids") val teamIds: List<String>,
    val progress: ProgressDto,
    @SerialName("lead_id") val leadId: String? = null,
    @SerialName("start_on") val startOn: Long? = null,
    @SerialName("target_on") val targetOn: Long? = null,
    val health: String? = null
) {
    fun toModel() = ProjectInfo(
        id = id,
        name = name,
        summary = summary,
        status = projectStatus(status),
        color = color,
        leadId = leadId,
        startOn = startOn,
        targetOn = targetOn,
        health = health?.let(::healthNamed),
        priority = priority(priority),
        labelIds = labelIds,
        teamIds = teamIds,
        issues = progress.total,
        done = progress.done
    )
}

/** `in_progress` and the like; a newer one reads as planned. */
internal fun projectStatus(word: String): ProjectStatus =
    ProjectStatus.entries.firstOrNull { it.name.lowercase() == word.replace("_", "") } ?: ProjectStatus.Planned

internal fun healthNamed(word: String): Health? =
    Health.entries.firstOrNull { it.name.lowercase() == word.replace("_", "") }

/** The date where the phone is, as days since 1970-01-01. */
internal fun today(): Long = Clock.System.now().toLocalDateTime(TimeZone.currentSystemDefault()).date.toEpochDays()

/** A row without what a view needs is left out. */
internal fun RecordsAnswer.toViews(): List<SavedView> = rows.mapNotNull { row ->
    val id = row.words("id") ?: return@mapNotNull null
    val owner = row.words("owner_id") ?: return@mapNotNull null
    val filter = row.words("filter").orEmpty()
    SavedView(
        id = id,
        name = row.words("name").orEmpty(),
        ownerId = owner,
        teamId = row.words("team_id"),
        shared = (row["shared"] as? JsonPrimitive)?.booleanOrNull == true,
        filter = filter,
        layout = layoutOf(filter)
    )
}.sortedBy { it.name.lowercase() }

/** How a stored view lays out its list, as far as the phone can: the rest stays the usual. */
internal fun layoutOf(filter: String): ListView {
    val display = runCatching { Json.parseToJsonElement(filter) }.getOrNull()
        .let { it as? JsonObject }?.get("display") as? JsonObject ?: return ListView()
    val usual = ListView()
    return ListView(
        grouping = Grouping.entries.firstOrNull { it.name == display.words("grouping") } ?: usual.grouping,
        ordering = Ordering.entries.firstOrNull { it.name == display.words("ordering") } ?: usual.ordering,
        completed = Completed.entries.firstOrNull { it.name == display.words("completed") } ?: usual.completed,
        subIssues = (display["show_sub_issues"] as? JsonPrimitive)?.booleanOrNull ?: usual.subIssues
    )
}

/** The kinds of health as the server numbers them. */
private val healths = listOf(Health.OnTrack, Health.AtRisk, Health.OffTrack)

internal fun RecordsAnswer.toDependencies(): List<ProjectDependency> = rows.mapNotNull { row ->
    val project = row.words("project_id") ?: return@mapNotNull null
    ProjectDependency(project, row.words("blocker_id") ?: return@mapNotNull null)
}

internal fun RecordsAnswer.toUpdates(): List<ProjectUpdate> = rows.mapNotNull { row ->
    val id = row.words("id") ?: return@mapNotNull null
    val at = row.number("created_at") ?: return@mapNotNull null
    val health = healths.getOrElse(row.number("health")?.toInt() ?: 0) { Health.OnTrack }
    ProjectUpdate(id, row.words("author_id"), health, row.words("body").orEmpty(), at)
}.sortedByDescending { it.at }
