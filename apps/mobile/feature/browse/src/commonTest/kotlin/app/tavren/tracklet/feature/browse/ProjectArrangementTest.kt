package app.tavren.tracklet.feature.browse

import app.tavren.tracklet.model.Label
import app.tavren.tracklet.model.Priority
import app.tavren.tracklet.model.ProjectDependency
import app.tavren.tracklet.model.ProjectInfo
import app.tavren.tracklet.model.ProjectStatus
import kotlin.test.Test
import kotlin.test.assertEquals

class ProjectArrangementTest {
    private fun project(
        name: String,
        status: ProjectStatus = ProjectStatus.Planned,
        priority: Priority = Priority.None,
        labels: List<String> = emptyList(),
        start: Long? = null,
        target: Long? = null
    ) = ProjectInfo(
        name, name, "", status, "", startOn = start, targetOn = target, priority = priority, labelIds = labels
    )

    private val all = listOf(
        project("a", priority = Priority.Low, labels = listOf("x", "y"), target = 20),
        project("b", ProjectStatus.InProgress, start = 10),
        project("c", priority = Priority.Urgent, target = 5)
    )

    private val waits = listOf(ProjectDependency("b", "a"))

    private fun ProjectArrangement.names() = pick(all, waits).map { it.name }

    @Test
    fun anyValueOfAFilterPassesAndEveryFilterMustPass() {
        val priorities = setOf(Priority.Low, Priority.Urgent)

        assertEquals(listOf("a", "c"), ProjectArrangement(priorities = priorities).names())
        assertEquals(listOf("a"), ProjectArrangement(priorities = priorities, labelIds = setOf("y")).names())
        assertEquals(listOf("b"), ProjectArrangement(statuses = setOf(ProjectStatus.InProgress)).names())
    }

    @Test
    fun projectsAreNarrowedByHowTheyAreTied() {
        fun of(kind: DependencyKind) = ProjectArrangement(dependencies = setOf(kind)).names()

        assertEquals(listOf("b"), of(DependencyKind.Blocked))
        assertEquals(listOf("a"), of(DependencyKind.Blocking))
        assertEquals(listOf("b"), of(DependencyKind.Broken))
    }

    @Test
    fun thoseWithoutAPriorityOrATargetComeLast() {
        assertEquals(listOf("c", "a", "b"), ProjectArrangement(ordering = ProjectOrdering.Priority).names())
        assertEquals(listOf("c", "a", "b"), ProjectArrangement(ordering = ProjectOrdering.Target).names())
    }

    @Test
    fun aProjectStandsUnderEachOfItsLabels() {
        val labels = listOf(Label("x", "Mobile", ""), Label("y", "Web", ""))
        val headed = ProjectArrangement(ProjectGrouping.Label).headed(all, labels)

        assertEquals(
            listOf("Mobile" to listOf("a"), "Web" to listOf("a"), "No label" to listOf("b", "c")),
            headed.map { group -> group.first to group.second.map { it.name } }
        )
    }
}
