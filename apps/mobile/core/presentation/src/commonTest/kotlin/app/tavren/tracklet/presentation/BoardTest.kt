package app.tavren.tracklet.presentation

import app.tavren.tracklet.model.Grouping
import app.tavren.tracklet.model.Person
import app.tavren.tracklet.model.Priority
import app.tavren.tracklet.model.StateKind
import kotlin.test.Test
import kotlin.test.assertEquals
import kotlin.test.assertNull

class BoardTest {
    private val grace = Person("g", "Grace", "#c97c3d", isAgent = false)

    private fun row(id: String, status: StateKind, priority: Priority, who: Person? = null) =
        IssueRowState(id, "ENG-$id", "Issue $id", status, status.name, priority, who)

    private val sections = listOf(
        IssueSection(
            "Todo",
            listOf(row("1", StateKind.Todo, Priority.High, grace), row("2", StateKind.Todo, Priority.Low))
        ),
        IssueSection("Started", listOf(row("3", StateKind.Started, Priority.High))),
        IssueSection(
            "Done",
            listOf(row("4", StateKind.Done, Priority.Low, grace), row("5", StateKind.Done, Priority.High))
        )
    )
    private val columns = boardColumns(sections)

    @Test
    fun theColumnsAreTheSectionsInTheirOrder() {
        assertEquals(listOf("Todo", "Started", "Done"), columns.map { it.name })
        assertEquals(listOf("1", "2"), columns.first().rows.map { it.id })
    }

    @Test
    fun lanesHoldTheCardsOfEachColumnThatShareTheirValue() {
        val lanes = boardLanes(columns, Grouping.Priority)

        // Most urgent first, whatever the order the cards were met in.
        assertEquals(listOf("High", "Low"), lanes.map { it.name })
        assertEquals(
            listOf(listOf("1"), listOf("3"), listOf("5")),
            lanes.first().cells.map { cells ->
                cells.map { it.id }
            }
        )
        assertEquals(
            listOf(listOf("2"), emptyList(), listOf("4")),
            lanes.last().cells.map { cells ->
                cells.map { it.id }
            }
        )
        assertEquals(3, lanes.first().count)
    }

    @Test
    fun anUnassignedCardIsALaneOfItsOwn() {
        val lanes = boardLanes(columns, Grouping.Assignee)

        assertEquals(listOf("Grace", "No assignee"), lanes.map { it.name })
    }

    @Test
    fun noLanesForAGroupingACardCannotAnswer() {
        assertEquals(emptyList(), boardLanes(columns, Grouping.None))
        assertEquals(emptyList(), boardLanes(columns, Grouping.Project))
    }

    @Test
    fun theCursorGoesAcrossKeepingItsPlaceAndDownWithinItsColumn() {
        assertEquals("1", moveOnBoard(columns, null, 0, 0))
        // Second card of the first column: across to a column of one, it lands on that one.
        assertEquals("3", moveOnBoard(columns, "2", 1, 0))
        assertEquals("5", moveOnBoard(columns, "2", 2, 0))
        assertEquals("1", moveOnBoard(columns, "3", -1, 0))
        // The ends stop it: no wrapping, no leaving the column down.
        assertEquals("4", moveOnBoard(columns, "4", 0, -1))
        assertEquals("5", moveOnBoard(columns, "4", 0, 1))
        assertEquals("5", moveOnBoard(columns, "5", 0, 1))
        assertEquals("1", moveOnBoard(columns, "1", -1, 0))
        assertNull(moveOnBoard(emptyList(), null, 1, 0))
    }
}
