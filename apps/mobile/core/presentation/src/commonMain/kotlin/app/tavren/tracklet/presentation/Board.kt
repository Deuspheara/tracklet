/** The columns and lanes of a board, made of the sections of a list. */
package app.tavren.tracklet.presentation

import app.tavren.tracklet.model.Directory
import app.tavren.tracklet.model.Grouping
import app.tavren.tracklet.model.Issue
import app.tavren.tracklet.model.IssueEdit
import app.tavren.tracklet.model.Priority
import app.tavren.tracklet.model.StateKind

/** One column: what the issues of it share, and them; `value` and `stateIds` are its section's. */
data class BoardColumn(
    val key: String,
    val name: String,
    val rows: List<IssueRowState>,
    val value: String? = null,
    val stateIds: List<String> = emptyList()
)

/** One lane across the columns: `cells` has one list of cards for each column, in their order. */
data class BoardLane(val name: String, val cells: List<List<IssueRowState>>) {
    val count: Int get() = cells.sumOf { it.size }
}

/** Started work first, then what is next, then the rest, as the server orders status headings. */
private fun StateKind.order(): Int = when (this) {
    StateKind.Started -> 0
    StateKind.Todo -> 1
    StateKind.Backlog -> 2
    StateKind.Done -> 3
    StateKind.Canceled -> 4
}

/** The section as a column, for what putting an issue in it does. */
fun IssueSection.asColumn() = BoardColumn(key, name, rows, value, stateIds)

/**
 * The columns of a board: the sections of its list, and, where the grouping has a fixed set of
 * values (the statuses of `teamIds`, the priorities), a column for each of them, empty or not, so
 * that a card can be put in one that has none yet. The server lists only the headings that have
 * issues.
 */
fun boardColumns(
    sections: List<IssueSection>,
    grouping: Grouping = Grouping.None,
    directory: Directory? = null,
    teamIds: Collection<String> = emptyList()
): List<BoardColumn> {
    val ordered: List<BoardColumn> = when (grouping) {
        Grouping.Status -> {
            val teams = directory?.teams.orEmpty().filter { it.id in teamIds }
            val states = teams.flatMap { it.states }
            states.distinctBy { it.name }.sortedBy { it.kind.order() }.map { first ->
                sections.firstOrNull { it.key == first.name }?.asColumn()
                    ?: BoardColumn(
                        first.name,
                        first.name,
                        emptyList(),
                        null,
                        states.filter {
                            it.name == first.name
                        }.map { it.id }
                    )
            }
        }

        Grouping.Priority -> listOf(
            Priority.Urgent,
            Priority.High,
            Priority.Medium,
            Priority.Low,
            Priority.None
        ).map { p ->
            sections.firstOrNull {
                it.value == p.ordinal.toString() || (p == Priority.None && it.value == null)
            }?.asColumn()
                ?: BoardColumn(p.ordinal.toString(), p.label(), emptyList(), p.ordinal.toString())
        }

        else -> emptyList()
    }
    // What the grouping did not name still has its column, after the others.
    val named = ordered.map { it.key }.toSet()
    return ordered + sections.map { it.asColumn() }.filter { it.key !in named }
}

/** What a card says of itself that a lane can be made of: the facts of a row. */
private fun IssueRowState.lane(by: Grouping): String? = when (by) {
    Grouping.Status -> statusName.ifEmpty { SharedWords.propertyNoStatus }
    Grouping.Priority -> priority.label()
    Grouping.Assignee -> assignee?.name ?: SharedWords.propertyNoAssignee
    else -> null
}

/** Whether a board can be cut into lanes by `by`: only by what a card knows. */
val Grouping.makesLanes: Boolean get() = this == Grouping.Status || this == Grouping.Priority ||
    this == Grouping.Assignee

/**
 * The lanes of `columns` by `by`, in the order the lanes are first met going down the first
 * column, then the others. Without lanes (or for a grouping that cannot make them) there are none.
 */
fun boardLanes(columns: List<BoardColumn>, by: Grouping): List<BoardLane> {
    if (!by.makesLanes) return emptyList()
    val rows = columns.flatMap { it.rows }
    // Urgent first and no priority last; statuses as a workflow goes; people as they were met.
    val ordered = when (by) {
        Grouping.Priority -> rows.sortedBy { if (it.priority == Priority.None) Int.MAX_VALUE else it.priority.ordinal }
        Grouping.Status -> rows.sortedBy { it.status.ordinal }
        else -> rows
    }
    val names = ordered.mapNotNull { it.lane(by) }.distinct()
    return names.map { name ->
        BoardLane(name, columns.map { column -> column.rows.filter { it.lane(by) == name } })
    }
}

/**
 * The card the cursor moves to: `across` columns to the right (or left when negative), keeping its
 * place in the column as far as the next one reaches, or `down` in its own column and no further
 * than its ends. Without a cursor the first card, of the first column that has one.
 */
fun moveOnBoard(columns: List<BoardColumn>, cursor: String?, across: Int, down: Int): String? {
    val filled = columns.filter { it.rows.isNotEmpty() }
    if (filled.isEmpty()) return null
    val at = filled.indexOfFirst { column -> column.rows.any { it.id == cursor } }
    if (at < 0) return filled.first().rows.first().id
    val place = filled[at].rows.indexOfFirst { it.id == cursor }
    val target = (at + across).coerceIn(0, filled.lastIndex)
    val rows = filled[target].rows
    val index = if (target == at) (place + down).coerceIn(0, rows.lastIndex) else place.coerceAtMost(rows.lastIndex)
    return rows[index].id
}

/** Where a card is put: the column and the place in it, counted without the card itself. */
data class CardMove(val issueId: String, val column: String, val index: Int)

/**
 * Where `issueId` goes when moved `across` columns or `down` its column, as the desktop moves a
 * card by key: the columns end it, the column's own end is a place, and a move that changes
 * nothing is none.
 */
fun cardMoveByKey(columns: List<BoardColumn>, issueId: String, across: Int, down: Int): CardMove? {
    val from = columns.indexOfFirst { column -> column.rows.any { it.id == issueId } }
    if (from < 0) return null
    val row = columns[from].rows.indexOfFirst { it.id == issueId }
    val to = (from + across).coerceIn(0, columns.lastIndex)
    val others = columns[to].rows.count { it.id != issueId }
    val index = (row + down).coerceIn(0, others)
    return if (to == from && index == row) null else CardMove(issueId, columns[to].key, index)
}

/** What putting a card in a column does to it. */
sealed interface Landing {
    /** It already has what the column stands for. */
    data object Stay : Landing

    data class Edit(val edit: IssueEdit) : Landing

    /** It cannot go there, and why. */
    data class Refused(val why: String) : Landing
}

/** What `issue` takes on when it goes into `column` of a board grouped by `grouping`. */
fun landing(grouping: Grouping, column: BoardColumn, issue: Issue, directory: Directory?): Landing = when (grouping) {
    Grouping.Status -> if (issue.stateId in column.stateIds) {
        Landing.Stay
    } else {
        val team = directory?.team(issue.teamId)
        team?.states?.firstOrNull { it.id in column.stateIds }?.let { Landing.Edit(IssueEdit.State(it.id)) }
            ?: Landing.Refused(SharedWords.listNoStatusIn(team?.name ?: SharedWords.listThisTeam, column.name))
    }

    Grouping.Priority -> Priority.entries[column.value?.toIntOrNull() ?: 0].let {
        if (issue.priority == it) Landing.Stay else Landing.Edit(IssueEdit.SetPriority(it))
    }

    Grouping.Assignee -> if (issue.assigneeId ==
        column.value
    ) {
        Landing.Stay
    } else {
        Landing.Edit(IssueEdit.Assignee(column.value))
    }

    Grouping.Project -> if (issue.projectId ==
        column.value
    ) {
        Landing.Stay
    } else {
        Landing.Edit(IssueEdit.InProject(column.value))
    }

    Grouping.Cycle -> if (issue.cycleId == column.value) Landing.Stay else Landing.Edit(IssueEdit.InCycle(column.value))

    else -> Landing.Refused(SharedWords.listNoMove)
}

/** The edit that puts back what `edit` changed of `issue`. */
fun undoing(edit: IssueEdit, issue: Issue): IssueEdit? = when (edit) {
    is IssueEdit.State -> IssueEdit.State(issue.stateId)
    is IssueEdit.SetPriority -> IssueEdit.SetPriority(issue.priority)
    is IssueEdit.Assignee -> IssueEdit.Assignee(issue.assigneeId)
    is IssueEdit.InProject -> IssueEdit.InProject(issue.projectId)
    is IssueEdit.InCycle -> IssueEdit.InCycle(issue.cycleId)
    is IssueEdit.Parent -> IssueEdit.Parent(issue.parentId)
    else -> null
}

/**
 * Whether `child` may become a sub-issue of `parent`: not of itself, nor of one of its own
 * sub-issues, however deep. `parents` maps an issue to its parent.
 */
fun mayAdopt(parents: Map<String, String?>, child: String, parent: String): Boolean {
    var at: String? = parent
    var hops = 0
    while (at != null) {
        if (at == child || hops++ > MAX_DEPTH) return false
        at = parents[at]
    }
    return true
}

private const val MAX_DEPTH = 1000
