package app.tavren.tracklet.presentation

import app.tavren.tracklet.model.Priority
import app.tavren.tracklet.model.StateKind
import kotlin.test.Test
import kotlin.test.assertEquals
import kotlin.test.assertFalse
import kotlin.test.assertNull
import kotlin.test.assertTrue

class GroupDropTest {
    private fun row(id: String) = IssueRowState(id, "ENG-$id", id, StateKind.Todo, "Todo", Priority.None, null)

    private val sections = listOf(
        IssueSection("Todo", listOf(row("1"), row("2")), key = "todo"),
        IssueSection("Done", listOf(row("3")), key = "done")
    )

    @Test
    fun aHeadingAndItsRowsBelongToTheirGroup() {
        assertEquals("todo", groupOfKey(sections, SECTION_KEY_PREFIX + "todo"))
        assertEquals("todo", groupOfKey(sections, "2"))
        assertEquals("done", groupOfKey(sections, "3"))
    }

    @Test
    fun whatIsNotInTheListBelongsToNone() {
        assertNull(groupOfKey(sections, SECTION_KEY_PREFIX + "gone"))
        assertNull(groupOfKey(sections, "9"))
        assertNull(groupOfKey(sections, null))
        assertNull(groupOfKey(sections, 4))
    }

    @Test
    fun anIssueMayNotBecomeItsOwnAncestor() {
        val parents = mapOf("a" to null, "b" to "a", "c" to "b")
        assertTrue(mayAdopt(parents, "c", "a"))
        assertFalse(mayAdopt(parents, "a", "a"))
        assertFalse(mayAdopt(parents, "a", "c"))
        assertFalse(mayAdopt(parents, "b", "c"))
    }
}
