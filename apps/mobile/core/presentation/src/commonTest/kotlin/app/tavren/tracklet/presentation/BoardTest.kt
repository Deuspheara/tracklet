package app.tavren.tracklet.presentation

import app.tavren.tracklet.model.Directory
import app.tavren.tracklet.model.Grouping
import app.tavren.tracklet.model.Issue
import app.tavren.tracklet.model.IssueEdit
import app.tavren.tracklet.model.Person
import app.tavren.tracklet.model.Priority
import app.tavren.tracklet.model.StateKind
import app.tavren.tracklet.model.Team
import app.tavren.tracklet.model.WorkflowState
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

    private val team = Team(
        "t",
        "ENG",
        "Engineering",
        listOf("g"),
        listOf(
            WorkflowState("b", "Backlog", StateKind.Backlog),
            WorkflowState("d", "Done", StateKind.Done),
            WorkflowState("s", "In Progress", StateKind.Started),
            WorkflowState("o", "Todo", StateKind.Todo)
        )
    )
    private val directory = Directory("w", "Demo", "g", listOf(team), emptyList())

    @Test
    fun everyStatusOfTheTeamIsAColumnEvenWithoutIssuesInOrderOfTheWork() {
        val started =
            IssueSection("In Progress", listOf(row("3", StateKind.Started, Priority.High)), stateIds = listOf("s"))

        val named = boardColumns(listOf(started), Grouping.Status, directory, listOf("t"))

        assertEquals(listOf("In Progress", "Todo", "Backlog", "Done"), named.map { it.name })
        assertEquals(listOf("3"), named.first().rows.map { it.id })
        assertEquals(listOf("o"), named[1].stateIds)
    }

    @Test
    fun everyPriorityIsAColumnUrgentFirstAndNoPriorityLast() {
        val none = IssueSection("No priority", listOf(row("9", StateKind.Todo, Priority.None)))

        val named = boardColumns(listOf(none), Grouping.Priority, directory, emptyList())

        assertEquals(listOf("Urgent", "High", "Medium", "Low", "No priority"), named.map { it.name })
        assertEquals(listOf("9"), named.last().rows.map { it.id })
    }

    @Test
    fun aCardMovesByKeyWithinTheColumnsEndsAndIntoEmptyOnes() {
        val named =
            boardColumns(sections, Grouping.None, null, emptyList()) + BoardColumn("empty", "Empty", emptyList())

        assertEquals(CardMove("1", "Todo", 1), cardMoveByKey(named, "1", 0, 1))
        assertNull(cardMoveByKey(named, "1", 0, -1))
        assertNull(cardMoveByKey(named, "2", 0, 1))
        assertEquals(CardMove("5", "empty", 0), cardMoveByKey(named, "5", 1, 0))
        assertEquals(CardMove("1", "Started", 0), cardMoveByKey(named, "1", 1, 0))
        assertNull(cardMoveByKey(named, "missing", 1, 0))
    }

    private fun issue(status: String = "o", priority: Priority = Priority.None, assignee: String? = null) =
        Issue("1", "ENG-1", "Title", "t", status, priority, assigneeId = assignee)

    @Test
    fun aColumnSaysWhatItsCardsTakeOn() {
        val todo = BoardColumn("Todo", "Todo", emptyList(), null, listOf("o", "other-team-todo"))
        assertEquals(Landing.Stay, landing(Grouping.Status, todo, issue("o"), directory))
        assertEquals(Landing.Edit(IssueEdit.State("o")), landing(Grouping.Status, todo, issue("s"), directory))
        val elsewhere = BoardColumn("Review", "Review", emptyList(), null, listOf("x"))
        assertEquals(
            Landing.Refused("Engineering has no Review status"),
            landing(Grouping.Status, elsewhere, issue("o"), directory)
        )

        val urgent = BoardColumn("1", "Urgent", emptyList(), "1")
        assertEquals(
            Landing.Edit(IssueEdit.SetPriority(Priority.Urgent)),
            landing(Grouping.Priority, urgent, issue(), directory)
        )
        val none = BoardColumn("No priority", "No priority", emptyList(), null)
        assertEquals(Landing.Stay, landing(Grouping.Priority, none, issue(), directory))

        val grace = BoardColumn("g", "Grace", emptyList(), "g")
        assertEquals(Landing.Edit(IssueEdit.Assignee("g")), landing(Grouping.Assignee, grace, issue(), directory))
        assertEquals(Landing.Stay, landing(Grouping.Assignee, grace, issue(assignee = "g"), directory))
        assertEquals(
            Landing.Refused("Cards cannot be moved between these columns"),
            landing(Grouping.Team, grace, issue(), directory)
        )
    }

    @Test
    fun anEditIsUndoneByPuttingBackWhatItChanged() {
        val was = issue("s", Priority.High, "g")

        assertEquals(IssueEdit.State("s"), undoing(IssueEdit.State("o"), was))
        assertEquals(IssueEdit.SetPriority(Priority.High), undoing(IssueEdit.SetPriority(Priority.Low), was))
        assertEquals(IssueEdit.Assignee("g"), undoing(IssueEdit.Assignee(null), was))
        assertNull(undoing(IssueEdit.Title("x"), was))
    }
}
