package app.tavren.tracklet.feature.issues.page

import app.tavren.tracklet.feature.issues.issue
import app.tavren.tracklet.model.IssueDetail
import app.tavren.tracklet.presentation.IssueProperty
import app.tavren.tracklet.presentation.commands.Command
import kotlin.test.Test
import kotlin.test.assertEquals
import kotlin.test.assertFalse
import kotlin.test.assertTrue

/** An issue page's keys (TRK-218): the desktop's, through the shell. */
class PageKeysTest {
    private val opened = mutableListOf<Overlay>()
    private var left = 0
    private val actions = object : PageActions by NoActions {
        override fun open(overlay: Overlay) {
            opened += overlay
        }
    }
    private val routes = IssuePageRoutes({ left++ }, {}, {})
    private val shown = IssuePageState(page = IssueDetail(issue("1", "todo")), loading = false)

    @Test
    fun theLettersOpenWhatTheDesktopsDo() {
        assertTrue(pageKey(Command.PickStatus, shown, routes, actions))
        assertTrue(pageKey(Command.PickEstimate, shown, routes, actions))
        assertTrue(pageKey(Command.AddRelation, shown, routes, actions))
        assertTrue(pageKey(Command.AddSubIssue, shown, routes, actions))

        assertEquals(
            listOf(
                Overlay.Property(IssueProperty.Status),
                Overlay.Property(IssueProperty.Estimate),
                Overlay.RelationKinds,
                Overlay.SubIssue()
            ),
            opened
        )
    }

    @Test
    fun escapeLeavesAndNothingIsDoneUnderACardOrBeforeThePageIsThere() {
        assertTrue(pageKey(Command.CloseIssue, shown, routes, actions))
        assertEquals(1, left)

        val covered = shown.copy(doing = shown.doing.copy(overlay = Overlay.RelationKinds))
        assertFalse(pageKey(Command.PickStatus, covered, routes, actions))
        assertFalse(pageKey(Command.CloseIssue, covered, routes, actions))
        assertFalse(pageKey(Command.PickStatus, IssuePageState(), routes, actions))
        assertFalse(pageKey(Command.SelectNext, shown, routes, actions))
        assertEquals(emptyList(), opened)
    }
}
