/** The columns and lanes of a board, made of the sections of a list. */
package app.tavren.tracklet.presentation

import app.tavren.tracklet.model.Grouping
import app.tavren.tracklet.model.Priority

/** One column: what the issues of it share, and them. */
data class BoardColumn(val key: String, val name: String, val rows: List<IssueRowState>)

/** One lane across the columns: `cells` has one list of cards for each column, in their order. */
data class BoardLane(val name: String, val cells: List<List<IssueRowState>>) {
    val count: Int get() = cells.sumOf { it.size }
}

/** The columns of a board are the sections of its list, in the same order. */
fun boardColumns(sections: List<IssueSection>): List<BoardColumn> =
    sections.map { BoardColumn(it.key, it.name, it.rows) }

/** What a card says of itself that a lane can be made of: the facts of a row. */
private fun IssueRowState.lane(by: Grouping): String? = when (by) {
    Grouping.Status -> statusName.ifEmpty { "No status" }
    Grouping.Priority -> priority.label()
    Grouping.Assignee -> assignee?.name ?: "No assignee"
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
