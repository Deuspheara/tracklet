package app.tavren.tracklet.presentation.menu

import app.tavren.tracklet.presentation.commands.KeyStyle
import kotlin.test.Test
import kotlin.test.assertEquals
import kotlin.test.assertFalse
import kotlin.test.assertTrue

class IssueMenuTest {
    private fun entries(facts: MenuFacts) = issueMenu(facts).filterIsInstance<MenuItem.Entry>()
    private fun actions(facts: MenuFacts) = entries(facts).map { it.action }

    @Test
    fun oneIssueInAListHasTheDesktopsEntriesInItsOrder() {
        assertEquals(
            listOf(
                IssueAction.Status, IssueAction.Assign, IssueAction.AssignToMe, IssueAction.Priority,
                IssueAction.Labels, IssueAction.DueDate, IssueAction.Recurring, IssueAction.Remind,
                IssueAction.Estimate, IssueAction.Project, IssueAction.Cycle, IssueAction.AddSubIssue,
                IssueAction.AddRelation, IssueAction.Subscribe, IssueAction.Duplicate, IssueAction.AddFavorite,
                IssueAction.MoveToTeam, IssueAction.Copy, IssueAction.Open, IssueAction.Archive,
                IssueAction.Export, IssueAction.Delete
            ),
            actions(MenuFacts(count = 1, onIssuePage = false))
        )
    }

    @Test
    fun deleteIsLeftOutWhenItWouldBeRefused() {
        assertFalse(IssueAction.Delete in actions(MenuFacts(count = 1, onIssuePage = false, mayDelete = false)))
    }

    @Test
    fun severalIssuesSayHowManyAndLeaveOutWhatActsOnOne() {
        val menu = issueMenu(MenuFacts(count = 3, onIssuePage = false))
        assertEquals(MenuItem.Header("3 issues selected"), menu.first())
        val actions = menu.filterIsInstance<MenuItem.Entry>().map { it.action }
        assertFalse(IssueAction.Duplicate in actions)
        assertFalse(IssueAction.Open in actions)
        assertTrue(IssueAction.Archive in actions)
    }

    @Test
    fun theIssuesPageLeavesOutWhatItHasItself() {
        val actions = actions(MenuFacts(count = 1, onIssuePage = true, hasParent = true, subscribed = true))
        assertFalse(IssueAction.AssignToMe in actions)
        assertFalse(IssueAction.AddSubIssue in actions)
        assertFalse(IssueAction.Open in actions)
        assertTrue(IssueAction.RemoveParent in actions)
        assertTrue(IssueAction.Unsubscribe in actions)
    }

    @Test
    fun keysAreThoseOfWhereTheMenuIsOpen() {
        fun key(onPage: Boolean, action: IssueAction) =
            entries(MenuFacts(1, onPage)).first { it.action == action }.keys?.label(KeyStyle.Apple)
        assertEquals("⇧E", key(false, IssueAction.Estimate))
        assertEquals("E", key(true, IssueAction.Estimate))
        assertEquals("E", key(false, IssueAction.Archive))
        assertEquals(null, key(true, IssueAction.Archive))
        assertEquals("⌘⌫", key(false, IssueAction.Delete))
        assertEquals(null, key(false, IssueAction.AssignToMe))
    }

    @Test
    fun archivedIssuesOfferUnarchiveAndDeleteIsDestructive() {
        val entries = entries(MenuFacts(count = 2, onIssuePage = false, allArchived = true))
        assertTrue(entries.any { it.action == IssueAction.Unarchive })
        assertTrue(entries.single { it.action == IssueAction.Delete }.destructive)
    }

    @Test
    fun theCopyPageHasTheDesktopsKeys() {
        assertEquals(
            listOf("⇧⌘C", "⌥⌘L", "⇧⌘.", null),
            copyMenu().map { it.keys?.label(KeyStyle.Apple) }
        )
    }
}
