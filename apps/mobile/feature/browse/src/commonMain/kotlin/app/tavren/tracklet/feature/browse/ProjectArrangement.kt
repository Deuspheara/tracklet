package app.tavren.tracklet.feature.browse

import app.tavren.tracklet.model.Label
import app.tavren.tracklet.model.Priority
import app.tavren.tracklet.model.ProjectDependency
import app.tavren.tracklet.model.ProjectInfo
import app.tavren.tracklet.model.ProjectStatus
import app.tavren.tracklet.presentation.SharedWords
import app.tavren.tracklet.presentation.label

/** The headings a table of projects can stand under. */
enum class ProjectGrouping {
    Status,
    Priority,
    Label,
    None;

    val title: String
        get() = when (this) {
            Status -> SharedWords.propertyStatus
            Priority -> SharedWords.propertyPriority
            Label -> SharedWords.browseLabel
            None -> SharedWords.browseNoGrouping
        }
}

enum class ProjectOrdering {
    Name,
    Priority,
    Target;

    val title: String
        get() = when (this) {
            Name -> SharedWords.browseName
            Priority -> SharedWords.propertyPriority
            Target -> SharedWords.browseTargetDate
        }
}

/** How a project can be tied to others. */
enum class DependencyKind {
    Blocked,
    Blocking,
    Broken;

    val title: String
        get() = when (this) {
            Blocked -> SharedWords.browseBlocked
            Blocking -> SharedWords.browseBlocking
            Broken -> SharedWords.browseBrokenDependency
        }
}

/** Which projects a laptop's table shows, in which order and under which headings, as the web does. */
data class ProjectArrangement(
    val grouping: ProjectGrouping = ProjectGrouping.Status,
    val ordering: ProjectOrdering = ProjectOrdering.Name,
    val statuses: Set<ProjectStatus> = emptySet(),
    val priorities: Set<Priority> = emptySet(),
    val labelIds: Set<String> = emptySet(),
    val dependencies: Set<DependencyKind> = emptySet()
) {
    val isFiltered
        get() = statuses.isNotEmpty() || priorities.isNotEmpty() || labelIds.isNotEmpty() || dependencies.isNotEmpty()

    /** Everything shown again, laid out as before. */
    fun unfiltered() = ProjectArrangement(grouping, ordering)
}

/** What is under way first, then what comes, then what is over. */
private val statusOrder = listOf(
    ProjectStatus.InProgress,
    ProjectStatus.Planned,
    ProjectStatus.Backlog,
    ProjectStatus.Completed,
    ProjectStatus.Canceled
)

/** Urgent first, then high to low, then those without. */
private val priorityOrder = listOf(Priority.Urgent, Priority.High, Priority.Medium, Priority.Low, Priority.None)

/** The waiting project starts before an unfinished blocker is meant to finish. */
private fun broken(blocker: ProjectInfo, blocked: ProjectInfo): Boolean {
    val over = blocker.status == ProjectStatus.Completed || blocker.status == ProjectStatus.Canceled
    val end = blocker.targetOn ?: return false
    val start = blocked.startOn ?: return false
    return !over && start < end
}

/**
 * The projects that pass every filter (any of the values chosen for one passes it), ordered.
 * They come by name, which stays the order among equals.
 */
internal fun ProjectArrangement.pick(projects: List<ProjectInfo>, all: List<ProjectDependency>): List<ProjectInfo> {
    val byId = projects.associateBy { it.id }
    fun tied(kind: DependencyKind, project: ProjectInfo): Boolean {
        val waits = all.filter { it.projectId == project.id }
        return when (kind) {
            DependencyKind.Blocked -> waits.isNotEmpty()
            DependencyKind.Blocking -> all.any { it.blockerId == project.id }
            DependencyKind.Broken -> waits.any { wait -> byId[wait.blockerId]?.let { broken(it, project) } == true }
        }
    }
    val shown = projects.filter { project ->
        (statuses.isEmpty() || project.status in statuses) &&
            (priorities.isEmpty() || project.priority in priorities) &&
            (labelIds.isEmpty() || project.labelIds.any { it in labelIds }) &&
            (dependencies.isEmpty() || dependencies.any { tied(it, project) })
    }
    return when (ordering) {
        ProjectOrdering.Name -> shown
        ProjectOrdering.Priority -> shown.sortedBy { priorityOrder.indexOf(it.priority) }
        ProjectOrdering.Target -> shown.sortedBy { it.targetOn ?: Long.MAX_VALUE }
    }
}

/** The projects under their headings, without the empty ones; one with several labels is under each. */
internal fun ProjectArrangement.headed(
    projects: List<ProjectInfo>,
    labels: List<Label>
): List<Pair<String, List<ProjectInfo>>> = when (grouping) {
    ProjectGrouping.Status -> statusOrder.map { status -> status.label() to projects.filter { it.status == status } }

    ProjectGrouping.Priority -> priorityOrder.map { priority ->
        priority.label() to projects.filter { it.priority == priority }
    }

    ProjectGrouping.Label -> {
        val known = labels.map { it.id }.toSet()
        labels.map { label -> label.name to projects.filter { label.id in it.labelIds } } +
            (SharedWords.browseNoLabel to projects.filter { project -> project.labelIds.none { it in known } })
    }

    ProjectGrouping.None -> listOf("" to projects)
}.filter { it.second.isNotEmpty() }
