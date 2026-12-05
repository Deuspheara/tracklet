package app.tavren.tracklet.presentation.layout

import app.tavren.tracklet.model.FavoriteKind
import kotlin.test.Test
import kotlin.test.assertEquals
import kotlin.test.assertNull

class PanesTest {
    private val team = OpenPage(FavoriteKind.Team, "t1")
    private val view = OpenPage(FavoriteKind.View, "v1")
    private val one = OpenPage(FavoriteKind.Issue, "ENG-1")
    private val two = OpenPage(FavoriteKind.Issue, "ENG-2")
    private val project = OpenPage(FavoriteKind.Project, "p1")

    @Test
    fun anIssueChosenInTheListTakesTheDetailsPlace() {
        val open = listOf(team, one, two)
        assertEquals(listOf(team, project), Panes.opening(open, project, Pane.List))
    }

    @Test
    fun aPageOpenedFromTheDetailGoesOverItOnce() {
        assertEquals(listOf(team, one, two), Panes.opening(listOf(team, one), two, Pane.Detail))
        assertEquals(listOf(team, one), Panes.opening(listOf(team, one), one, Pane.Detail))
        assertEquals(listOf(one, two), Panes.opening(listOf(one), two, Pane.Single))
    }

    @Test
    fun theListAndTheDetailAreFoundWhereverTheyWereOpened() {
        val open = listOf(team, one, view, two)
        assertEquals(view, Panes.list(open))
        assertEquals(one, Panes.detail(open))
        assertEquals(listOf(view, two), Panes.overDetail(open))
        assertNull(Panes.detail(listOf(team)))
        assertEquals(emptyList(), Panes.overDetail(listOf(team)))
    }

    @Test
    fun goingBackFromAPageClosesWhatWasOverIt() {
        assertEquals(listOf(team), Panes.closing(listOf(team, one, two), one))
        assertEquals(listOf(team, one), Panes.closing(listOf(team, one), project))
    }
}
