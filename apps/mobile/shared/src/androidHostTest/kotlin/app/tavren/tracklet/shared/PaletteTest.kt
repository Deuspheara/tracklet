package app.tavren.tracklet.shared

import app.tavren.tracklet.feature.search.Hit
import app.tavren.tracklet.feature.search.IssueStatus
import app.tavren.tracklet.model.Favorite
import app.tavren.tracklet.model.FavoriteKind
import app.tavren.tracklet.model.StateKind
import app.tavren.tracklet.presentation.commands.Command
import kotlin.test.Test
import kotlin.test.assertEquals
import kotlin.test.assertTrue

/** What the palette lists, and in which order, as the desktop's does. */
class PaletteTest {
    private val places = listOf(
        Favorite(FavoriteKind.Project, "p1", "Cart redesign") to "#f2994a",
        Favorite(FavoriteKind.View, "v1", "Bugs this week") to "",
        Favorite(FavoriteKind.Team, "t1", "Shop") to "#eb5757"
    )
    private val found = listOf(
        Hit(
            Favorite(FavoriteKind.Issue, "i7", "BTQ-7: Shared cart"),
            status = IssueStatus(StateKind.Started, "In Progress")
        ),
        Hit(Favorite(FavoriteKind.Project, "p1", "Cart redesign"))
    )

    @Test
    fun withAnIssueInFrontItsActionsComeFirst() {
        val items = paletteItems("", issueActions = true, places, found)

        assertEquals(PALETTE_ISSUE_ACTIONS.take(8).map { it.title }, items.map { it.title })
        assertEquals("Issue", items.first().group)
    }

    @Test
    fun withoutOneGoingSomewhereComesFirst() {
        val items = paletteItems("", issueActions = false, places, found)

        assertEquals(Command.GoInbox.title, items.first().title)
        assertTrue(items.none { it.group == "Issue" })
    }

    @Test
    fun typedWordsKeepTheBestMatchesAndTheIssuesFoundFollow() {
        val items = paletteItems("cart", issueActions = false, places, found)

        assertEquals(listOf("Cart redesign", "BTQ-7: Shared cart"), items.map { it.title })
        assertEquals(StateKind.Started, items.last().status)
        assertEquals(PaletteTarget.Open(found.first().target), items.last().target)
    }

    @Test
    fun oneCharacterDoesNotSearchTheIssues() {
        assertTrue(paletteItems("c", issueActions = false, places, found).none { it.group == "Issues" })
    }

    @Test
    fun eachEntryShowsItsKeys() {
        assertEquals(listOf("S"), paletteKeys(Command.PickStatus))
        assertEquals(listOf("G", "I"), paletteKeys(Command.GoInbox))
        assertEquals(listOf("Ctrl", "K"), paletteKeys(Command.OpenPalette))
    }
}
