package app.tavren.tracklet.model

import kotlinx.serialization.Serializable

/** What a list's headings are. */
@Serializable
enum class Grouping { Status, Priority, Project, Assignee, Cycle, Team, None }

/** Whether a wide window shows the headings as a list or as the columns of a board. */
@Serializable
enum class ListLayout { List, Board }

/** What puts the issues under a heading in order. */
@Serializable
enum class Ordering { Priority, Updated, Created, Due, Title }

/** Which finished issues are listed. */
@Serializable
enum class Completed { All, Week, Month, None }

/** How a list is laid out. The default is the server's. */
@Serializable
data class ListView(
    val grouping: Grouping = Grouping.Status,
    val ordering: Ordering = Ordering.Priority,
    val completed: Completed = Completed.All,
    val subIssues: Boolean = true,
    /** Kept on the device only: a saved view has no layout. */
    val layout: ListLayout = ListLayout.List,
    /** What a board's lanes are, across its columns; [Grouping.None] for no lanes. */
    val lanes: Grouping = Grouping.None
)

/** What the server is asked for: how a window draws the issues is not its business. */
fun ListView.served(): ListView = copy(layout = ListLayout.List, lanes = Grouping.None)

/** What narrows a list: an issue must satisfy every part that names something, by any of it. */
@Serializable
data class IssueFilter(
    val statuses: Set<StateKind> = emptySet(),
    val priorities: Set<Priority> = emptySet(),
    val labelIds: Set<String> = emptySet(),
    val projectIds: Set<String> = emptySet()
) {
    val isEmpty: Boolean
        get() = statuses.isEmpty() && priorities.isEmpty() && labelIds.isEmpty() && projectIds.isEmpty()

    /** How many of its parts narrow the list. */
    val parts: Int
        get() = listOf(statuses, priorities, labelIds, projectIds).count { it.isNotEmpty() }
}

/** A person's choice of how one list is shown, which the phone remembers. */
@Serializable
data class ListChoice(val view: ListView = ListView(), val filter: IssueFilter = IssueFilter())
