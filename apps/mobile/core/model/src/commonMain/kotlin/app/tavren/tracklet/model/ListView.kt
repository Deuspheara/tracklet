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
enum class Ordering { Priority, Updated, Created, Due, Title, Manual }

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

/**
 * What the server is asked for. A window's drawing of the issues is not its business, except that
 * a board lists each column in the order cards were put in by hand.
 */
fun ListView.served(): ListView = copy(
    ordering = if (layout == ListLayout.Board) Ordering.Manual else ordering,
    layout = ListLayout.List,
    lanes = Grouping.None
)

/** What narrows a list: an issue must satisfy every part that names something, by any of it. */
@Serializable
data class IssueFilter(
    val statuses: Set<StateKind> = emptySet(),
    val priorities: Set<Priority> = emptySet(),
    val labelIds: Set<String> = emptySet(),
    val projectIds: Set<String> = emptySet(),
    /** Members' ids, and [UNASSIGNED] for the issues nobody has. */
    val assigneeIds: Set<String> = emptySet()
) {
    val isEmpty: Boolean
        get() = statuses.isEmpty() && priorities.isEmpty() && labelIds.isEmpty() && projectIds.isEmpty() &&
            assigneeIds.isEmpty()

    /** How many of its parts narrow the list. */
    val parts: Int
        get() = listOf(statuses, priorities, labelIds, projectIds, assigneeIds).count { it.isNotEmpty() }

    companion object {
        /** The server's word for "no assignee". */
        const val UNASSIGNED = "none"
    }
}

/** A person's choice of how one list is shown, which the phone remembers. */
@Serializable
data class ListChoice(val view: ListView = ListView(), val filter: IssueFilter = IssueFilter())
