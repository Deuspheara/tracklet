package app.tavren.tracklet.presentation

import app.tavren.tracklet.model.Initiative
import app.tavren.tracklet.model.InitiativeStatus
import app.tavren.tracklet.model.ProjectInfo

/** The initiatives of one status. */
data class InitiativeSection(val status: InitiativeStatus, val initiatives: List<Initiative>)

/** The statuses in the order a list shows them: what is going on first, what is over last. */
private val SHOWN = listOf(
    InitiativeStatus.Active,
    InitiativeStatus.Planned,
    InitiativeStatus.Proposed,
    InitiativeStatus.Completed,
    InitiativeStatus.Canceled
)

fun InitiativeStatus.label(): String = when (this) {
    InitiativeStatus.Planned -> SharedWords.initiativesPlanned
    InitiativeStatus.Active -> SharedWords.initiativesActive
    InitiativeStatus.Completed -> SharedWords.initiativesCompleted
    InitiativeStatus.Proposed -> SharedWords.initiativesProposed
    InitiativeStatus.Canceled -> SharedWords.initiativesCanceled
}

fun initiativeSections(initiatives: List<Initiative>): List<InitiativeSection> = SHOWN.mapNotNull { status ->
    initiatives.filter { it.status == status }
        .sortedBy { it.name.lowercase() }
        .takeIf { it.isNotEmpty() }
        ?.let { InitiativeSection(status, it) }
}

/** The initiatives right under `id`. */
fun subInitiatives(initiatives: List<Initiative>, id: String): List<Initiative> =
    initiatives.filter { it.parentId == id }.sortedBy { it.name.lowercase() }

/**
 * How far along an initiative is, in whole percent: the finished issues of its projects over all
 * of their issues. Null when its projects have no issues, or it has none.
 */
fun initiativeProgress(initiative: Initiative, projects: Map<String, ProjectInfo>): Int? {
    val own = initiative.projectIds.mapNotNull { projects[it] }
    val issues = own.sumOf { it.issues }
    return if (issues == 0) null else own.sumOf { it.done } * 100 / issues
}
