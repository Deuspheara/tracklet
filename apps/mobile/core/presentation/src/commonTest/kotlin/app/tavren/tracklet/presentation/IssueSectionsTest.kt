package app.tavren.tracklet.presentation

import app.tavren.tracklet.model.Directory
import app.tavren.tracklet.model.Grouping
import app.tavren.tracklet.model.Issue
import app.tavren.tracklet.model.IssueGroup
import app.tavren.tracklet.model.Priority
import app.tavren.tracklet.model.Project
import app.tavren.tracklet.model.StateKind
import app.tavren.tracklet.model.Team
import app.tavren.tracklet.model.WorkflowState
import kotlin.test.Test
import kotlin.test.assertEquals
import kotlin.time.TimeSource

class IssueSectionsTest {
    private val states = listOf(
        WorkflowState("todo", "Todo", StateKind.Todo),
        WorkflowState("doing", "In Progress", StateKind.Started),
        WorkflowState("other-todo", "Todo", StateKind.Todo)
    )
    private val directory = Directory(
        "w",
        "Demo",
        "me",
        listOf(Team("team", "ENG", "Engineering", listOf("me"), states)),
        emptyList(),
        projects = listOf(Project("p", "Atlas", "#000000"), Project("q", "Atlas", "#ffffff"))
    )

    private fun issue(id: String, state: String = "todo", priority: Priority = Priority.None, project: String? = null) =
        Issue(id, "ENG-$id", "Issue $id", "team", state, priority, projectId = project)

    private fun listed(issues: List<Issue>, groups: List<IssueGroup>, grouping: Grouping = Grouping.Status) =
        issueSections(issues, groups, directory, grouping = grouping)
            .map { section -> section.name to section.rows.map { it.id } }

    private val doing = IssueGroup("In Progress", listOf("doing"), 1)
    private val todo = IssueGroup("Todo", listOf("todo"), 1)

    @Test
    fun issuesStandUnderTheServersHeadingsInItsOrder() {
        val issues = listOf(issue("1", "doing"), issue("2"))

        assertEquals(listOf("In Progress" to listOf("1"), "Todo" to listOf("2")), listed(issues, listOf(doing, todo)))
    }

    @Test
    fun anIssueMovedOnThePhoneGetsTheHeadingItNowHas() {
        val moved = listOf(issue("1", "doing"), issue("2", "other-todo"))

        // The list had neither heading for them; one of another team's status joins its name.
        assertEquals(
            listOf("Todo" to listOf("2"), "In Progress" to listOf("1")),
            listed(moved, listOf(todo))
        )
    }

    @Test
    fun prioritiesGroupByTheirNumberAndNoPriorityMayHaveNone() {
        val groups = listOf(
            IssueGroup("Urgent", emptyList(), 1, value = "1"),
            IssueGroup("No priority", emptyList(), 1)
        )
        val issues = listOf(issue("1", priority = Priority.Urgent), issue("2"))

        assertEquals(
            listOf("Urgent" to listOf("1"), "No priority" to listOf("2")),
            listed(issues, groups, Grouping.Priority)
        )
    }

    @Test
    fun twoProjectsOfOneNameStayApart() {
        val groups = listOf(
            IssueGroup("Atlas", emptyList(), 1, value = "p"),
            IssueGroup("Atlas", emptyList(), 1, value = "q")
        )
        val sections = issueSections(
            listOf(issue("1", project = "p"), issue("2", project = "q"), issue("3")),
            groups,
            directory,
            grouping = Grouping.Project
        )

        assertEquals(listOf("p", "q", "No project"), sections.map { it.key })
    }

    @Test
    fun anUngroupedListIsOneSection() {
        val issues = listOf(issue("1"), issue("2"))

        assertEquals(listOf("Issues" to listOf("1", "2")), listed(issues, emptyList(), Grouping.None))
    }

    @Test
    fun thousandsOfIssuesAreArrangedAtOnce() {
        val issues = (1..5_000).map { issue("$it", if (it % 2 == 0) "todo" else "doing") }
        val start = TimeSource.Monotonic.markNow()

        val sections = issueSections(issues, listOf(doing, todo), directory)

        assertEquals(5_000, sections.sumOf { it.rows.size })
        // Far above what it takes, and far below what would be felt if it grew with the square.
        assertEquals(true, start.elapsedNow().inWholeMilliseconds < 1_000)
    }
}
