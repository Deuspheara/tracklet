package app.tavren.tracklet.feature.issues.list

import app.tavren.tracklet.data.Announcement
import app.tavren.tracklet.data.Announcements
import app.tavren.tracklet.data.IssueList
import app.tavren.tracklet.feature.issues.FakeActions
import app.tavren.tracklet.feature.issues.FakeBrowse
import app.tavren.tracklet.feature.issues.FakeDirectory
import app.tavren.tracklet.feature.issues.FakeIssues
import app.tavren.tracklet.feature.issues.FakeSession
import app.tavren.tracklet.feature.issues.issue
import app.tavren.tracklet.model.Completed
import app.tavren.tracklet.model.Failure
import app.tavren.tracklet.model.Favorite
import app.tavren.tracklet.model.FavoriteKind
import app.tavren.tracklet.model.Grouping
import app.tavren.tracklet.model.IssueEdit
import app.tavren.tracklet.model.IssueFilter
import app.tavren.tracklet.model.IssueGroup
import app.tavren.tracklet.model.IssueQuery
import app.tavren.tracklet.model.ListChoice
import app.tavren.tracklet.model.ListLayout
import app.tavren.tracklet.model.ListView
import app.tavren.tracklet.model.MyIssuesFilter
import app.tavren.tracklet.model.Ordering
import app.tavren.tracklet.model.Priority
import app.tavren.tracklet.model.SavedFilter
import app.tavren.tracklet.model.SavedView
import app.tavren.tracklet.model.StateKind
import app.tavren.tracklet.model.ViewDraft
import app.tavren.tracklet.model.ViewScope
import app.tavren.tracklet.model.served
import app.tavren.tracklet.presentation.CardMove
import app.tavren.tracklet.presentation.IssueProperty
import app.tavren.tracklet.presentation.commands.Command
import app.tavren.tracklet.presentation.menu.IssueAction
import app.tavren.tracklet.presentation.menu.MenuItem
import kotlin.test.AfterTest
import kotlin.test.BeforeTest
import kotlin.test.Test
import kotlin.test.assertEquals
import kotlin.test.assertFalse
import kotlin.test.assertIs
import kotlin.test.assertNull
import kotlin.test.assertTrue
import kotlinx.coroutines.CompletableDeferred
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.ExperimentalCoroutinesApi
import kotlinx.coroutines.flow.launchIn
import kotlinx.coroutines.launch
import kotlinx.coroutines.test.TestScope
import kotlinx.coroutines.test.UnconfinedTestDispatcher
import kotlinx.coroutines.test.resetMain
import kotlinx.coroutines.test.runTest
import kotlinx.coroutines.test.setMain

@OptIn(ExperimentalCoroutinesApi::class)
class IssueListViewModelTest {
    private val dispatcher = UnconfinedTestDispatcher()
    private val issues = FakeIssues()
    private val browse = FakeBrowse()
    private val actions = FakeActions()
    private val announcements = Announcements()

    @BeforeTest
    fun main() = Dispatchers.setMain(dispatcher)

    @AfterTest
    fun reset() = Dispatchers.resetMain()

    private fun test(subject: ListSubject = ListSubject.Mine, body: suspend TestScope.(IssueListViewModel) -> Unit) =
        runTest(dispatcher) {
            val sources = ListSources(issues, FakeDirectory(), FakeSession(), browse, actions, announcements)
            val model = IssueListViewModel(subject, sources)
            // The state is only kept current while someone looks.
            model.state.launchIn(backgroundScope)
            body(model)
        }

    private val groups = listOf(IssueGroup("In Progress", listOf("doing"), 1), IssueGroup("Todo", listOf("todo"), 1))

    private fun listed(vararg rows: Pair<String, String>, more: Boolean = false) =
        IssueList(rows.map { issue(it.first, it.second) }, groups, rows.size, hasMore = more, loaded = true)

    @Test
    fun rowsStandUnderTheServersHeadings() = test { model ->
        issues.lists.value = mapOf("assignee=me" to listed("1" to "todo", "2" to "doing"))

        val state = model.state.value
        assertEquals(listOf("In Progress", "Todo"), state.sections.map { it.name })
        assertEquals(StateKind.Started, state.sections.first().rows.single().status)
    }

    @Test
    fun theLastRowsOfTheListAreNearItsEnd() = test { model ->
        issues.lists.value = mapOf("assignee=me" to listed("1" to "todo", "2" to "doing"))

        // Shown under their headings, "2" (In Progress) stands above "1" (Todo).
        val state = model.state.value
        assertTrue(state.nearEnd("1", within = 1))
        assertFalse(state.nearEnd("2", within = 1))
        assertTrue(state.nearEnd("2", within = 10))
    }

    @Test
    fun onlyOneRequestForTheNextPageIsMadeAtATime() = test { model ->
        issues.lists.value = mapOf("assignee=me" to listed("1" to "todo", more = true))
        issues.gate = CompletableDeferred()

        model.loadMore()
        model.loadMore()
        issues.gate?.complete(Unit)

        assertEquals(listOf("assignee=me"), issues.more)
    }

    @Test
    fun aFailureKeepsWhatIsOnScreen() = test { model ->
        issues.lists.value = mapOf("assignee=me" to listed("1" to "todo"))
        issues.failure = Failure.Unreachable

        model.refresh()

        assertEquals(Failure.Unreachable, model.state.value.failure)
        assertEquals(1, model.state.value.sections.size)
    }

    @Test
    fun anotherListShowsItsOwnRowsAndAsksForThem() = test { model ->
        issues.lists.value = mapOf(
            "assignee=me" to listed("1" to "todo"),
            "creator=me" to listed("7" to "doing")
        )

        model.choose(MyIssuesFilter.Created)

        assertEquals(MyIssuesFilter.Created, model.state.value.filter)
        assertEquals(listOf("7"), model.state.value.sections.single().rows.map { it.id })
        assertTrue("creator=me" in issues.refreshed)
    }

    @Test
    fun aWayOfSeeingAListIsRememberedAndAsksItsOwnQuestion() = test { model ->
        val view = ListView(Grouping.Priority, completed = Completed.None)
        val narrowed = ListChoice(view, IssueFilter(priorities = setOf(Priority.Urgent)))
        val query = IssueQuery(assignee = "me", view = view, filter = narrowed.filter)
        issues.lists.value = mapOf(query.key to listed("3" to "todo"))

        model.see(narrowed)

        assertEquals(narrowed, issues.choices.value["my-issues.Assigned"])
        assertEquals(listOf("3"), model.state.value.sections.flatMap { it.rows }.map { it.id })
        assertTrue(query.key in issues.refreshed)

        // The other lists are seen their own way.
        model.choose(MyIssuesFilter.Created)
        assertEquals(ListChoice(), model.state.value.choice)
    }

    @Test
    fun aLongPressActsOnItsIssue() = test { model ->
        issues.lists.value = mapOf("assignee=me" to listed("1" to "todo", "2" to "doing"))

        model.open(ListOverlay.Actions("2"))
        assertEquals("2", model.state.value.acting?.id)
        model.open(ListOverlay.Property("2", IssueProperty.Priority))
        model.edit(IssueEdit.SetPriority(Priority.High))
        model.close()

        assertEquals(listOf<IssueEdit>(IssueEdit.SetPriority(Priority.High)), issues.edits)
        assertNull(model.state.value.acting)
    }

    @Test
    fun aTeamsListAsksForTheTeamAndCanBeKeptAtHand() = test(ListSubject.Team("team")) { model ->
        issues.lists.value = mapOf("team=team" to listed("4" to "todo"))

        assertEquals("Engineering", model.state.value.title)
        assertTrue("team=team" in issues.refreshed)

        model.toggleFavorite()

        assertEquals(listOf(Favorite(FavoriteKind.Team, "team", "Engineering")), browse.favorites.value)
        assertTrue(model.state.value.favorite)
    }

    @Test
    fun aSavedViewAsksWithItsOwnFilterLaidOutAsItSays() {
        val view = SavedView("v", "Urgent", "me", filter = "{}", layout = ListView(Grouping.Priority))
        browse.views.value = listOf(view)
        test(ListSubject.View("v")) { model ->
            val query = IssueQuery(saved = SavedFilter("v", "{}"), view = view.layout)

            assertTrue(query.key in issues.refreshed)
            assertEquals("Urgent", model.state.value.title)
            // The view narrows itself.
            assertEquals(false, model.state.value.narrows)
            assertEquals(view.layout, model.state.value.choice.view)
        }
    }

    @Test
    fun aListIsKeptAsAViewWithItsFilterAndLayout() = test(ListSubject.Team("team")) { model ->
        val said = mutableListOf<Announcement>()
        backgroundScope.launch { announcements.all.collect { said += it } }
        val filter = IssueFilter(setOf(StateKind.Done))
        model.see(ListChoice(ListView(Grouping.Priority), filter))
        model.open(ListOverlay.SaveView)

        model.saveView("  Done work ", ViewScope.Team)

        assertEquals(
            ViewDraft(null, "Done work", "team", true, filter to ListView(Grouping.Priority)),
            browse.savedViews.single()
        )
        assertNull(model.state.value.overlay)
        assertEquals("View saved", said.single().words)
    }

    @Test
    fun aViewOfTheirOwnCanBeRenamedAndLetGoButAnotherPersonsCannot() {
        val mine = SavedView("v", "Mine", "me", filter = "{}", shared = true)
        val theirs = SavedView("w", "Theirs", "someone", filter = "{}")
        browse.views.value = listOf(mine, theirs)
        test(ListSubject.View("v")) { model ->
            assertTrue(model.state.value.canEditView)
            model.saveView("Renamed", ViewScope.Me)
            model.deleteView()

            assertEquals(ViewDraft("v", "Renamed", null, false), browse.savedViews.single())
            assertEquals(listOf("v"), browse.deletedViews)
        }
        test(ListSubject.View("w")) { model -> assertFalse(model.state.value.canEditView) }
    }

    @Test
    fun aViewThatIsGoneSaysSo() {
        browse.views.value = emptyList()
        test(ListSubject.View("v")) { model ->
            assertTrue(model.state.value.missing)
            assertTrue("views" in browse.refreshed)
            assertEquals(emptyList(), issues.refreshed)
        }
    }

    private fun TestScope.three(model: IssueListViewModel) {
        issues.lists.value = mapOf("assignee=me" to listed("1" to "doing", "2" to "todo", "3" to "todo"))
        assertEquals(listOf("1", "2", "3"), model.state.value.order)
    }

    @Test
    fun theKeysMoveTheCursorAndOpenWhereItIs() = test { model ->
        three(model)

        assertEquals(ListKey.Done, model.key(Command.SelectNext))
        assertEquals("1", model.state.value.cursor)
        model.key(Command.SelectNext)
        model.key(Command.SelectNext)
        model.key(Command.SelectNext)
        assertEquals("3", model.state.value.cursor)
        model.key(Command.SelectPrevious)

        assertEquals(ListKey.Open("2"), model.key(Command.OpenIssue))
        assertEquals(ListKey.Compose, model.key(Command.CreateIssue))
        assertEquals(ListKey.Done, model.key(Command.ClearSelection))
        assertNull(model.state.value.cursor)
        // Nothing left to clear: Escape goes on, to go back.
        assertEquals(ListKey.Ignored, model.key(Command.ClearSelection))
    }

    @Test
    fun xShiftAndSelectAllSelectAndEscapeClears() = test { model ->
        three(model)
        model.key(Command.SelectNext)

        model.key(Command.ToggleSelect)
        model.key(Command.ExtendSelectionDown)
        assertEquals(setOf("1", "2"), model.state.value.selection.selected)
        assertEquals("2", model.state.value.cursor)

        model.key(Command.SelectAll)
        assertEquals(setOf("1", "2", "3"), model.state.value.selection.selected)
        model.key(Command.ClearSelection)
        assertEquals(emptySet(), model.state.value.selection.selected)
        assertEquals("2", model.state.value.cursor)
    }

    @Test
    fun shiftAndControlClicksSelectAndAPlainClickOpens() = test { model ->
        three(model)

        assertTrue(model.click("1", shift = false, primary = true))
        assertTrue(model.click("3", shift = true, primary = false))
        assertEquals(setOf("1", "2", "3"), model.state.value.selection.selected)
        assertTrue(model.click("2", shift = false, primary = true))
        assertEquals(setOf("1", "3"), model.state.value.selection.selected)
        assertFalse(model.click("2", shift = false, primary = false))
    }

    @Test
    fun aPropertyKeyOrTheBulkBarSetsItOnEverySelectedIssue() = test { model ->
        three(model)
        model.click("1", shift = false, primary = true)
        model.click("3", shift = false, primary = true)
        model.key(Command.SelectNext)
        model.key(Command.SelectNext)
        model.key(Command.SelectNext)

        // The cursor is on 3, which is selected: the key reaches the whole selection.
        model.key(Command.PickPriority)
        val over = assertIs<ListOverlay.Property>(model.state.value.overlay)
        assertEquals(IssueProperty.Priority, over.property)
        assertEquals(listOf("1", "3"), over.targets)
        // Keys do nothing while a card lies over the list.
        assertEquals(ListKey.Ignored, model.key(Command.SelectNext))

        model.edit(IssueEdit.SetPriority(Priority.High))
        assertEquals(listOf("1", "3"), issues.edited)

        model.close()
        model.pickForSelection(IssueProperty.Status)
        assertEquals(listOf("1", "3"), assertIs<ListOverlay.Property>(model.state.value.overlay).targets)
    }

    @Test
    fun theMenuOfARowOutsideTheSelectionIsForItAlone() = test { model ->
        three(model)
        model.click("1", shift = false, primary = true)

        model.menu("2")
        assertEquals(listOf("2"), assertIs<ListOverlay.Actions>(model.state.value.overlay).targets)
        model.close()
        model.menu("1")
        assertEquals(listOf("1"), assertIs<ListOverlay.Actions>(model.state.value.overlay).targets)
    }

    @Test
    fun theCursorFollowsFocusAndForgetsRowsNoLongerShown() = test { model ->
        three(model)
        model.point("3")
        model.click("3", shift = false, primary = true)
        assertEquals("3", model.state.value.cursor)

        issues.lists.value = mapOf("assignee=me" to listed("1" to "doing"))

        assertNull(model.state.value.cursor)
        assertTrue(model.state.value.selection.isEmpty)
    }

    @Test
    fun aChangeFromTheMenuReachesEverySelectedIssueAndKeepsTheirOtherLabels() = test { model ->
        val one = issue("1", "todo").copy(labelIds = listOf("bug"))
        val two = issue("2", "todo").copy(labelIds = listOf("ui"))
        issues.lists.value = mapOf("assignee=me" to IssueList(listOf(one, two), groups, 2, loaded = true))
        model.click("1", shift = false, primary = true)
        model.click("2", shift = false, primary = true)

        val header = model.state.value.rowMenu("1").first()
        assertEquals(MenuItem.Header("2 issues selected"), header)
        model.perform(IssueAction.Labels, "1")
        model.edit(IssueEdit.Labels(listOf("bug", "urgent")))
        assertEquals(
            listOf<Pair<String, IssueEdit>>(
                "1" to IssueEdit.Labels(listOf("bug", "urgent")),
                "2" to IssueEdit.Labels(listOf("ui", "urgent"))
            ),
            issues.editsBy
        )
    }

    @Test
    fun archivingSelectedIssuesOffersUndoAndLetsThemGo() = test { model ->
        issues.lists.value = mapOf("assignee=me" to listed("1" to "todo", "2" to "todo"))
        model.key(Command.SelectAll)
        val said = mutableListOf<Announcement>()
        backgroundScope.launch { announcements.all.collect { said += it } }

        model.perform(IssueAction.Archive, "2")
        assertEquals(listOf("archive 1 true", "archive 2 true"), actions.done)
        assertEquals("2 issues archived", said.single().words)
        assertTrue(model.state.value.selection.isEmpty)
        said.single().act()
        assertEquals(listOf("archive 1 false", "archive 2 false"), actions.done.drop(2))
    }

    @Test
    fun aListsMenuOffersOnlyWhatItCanDo() = test { model ->
        issues.lists.value = mapOf("assignee=me" to listed("1" to "todo"))

        val actions = model.state.value.rowMenu("1").filterIsInstance<MenuItem.Entry>().map { it.action }
        assertTrue(IssueAction.Status in actions && IssueAction.Archive in actions)
        assertFalse(IssueAction.Recurring in actions || IssueAction.Export in actions)
        assertEquals("ENG-1", model.clipboard(IssueAction.CopyId, "1"))
        assertEquals("https://server.test/app/demo/issue/ENG-1", model.clipboard(IssueAction.CopyUrl, "1"))
        assertTrue("/eng-1-" in model.clipboard(IssueAction.CopyBranch, "1").orEmpty())
    }

    @Test
    fun shiftVSwitchesToABoardWhoseArrowsGoAcrossItsColumns() = test { model ->
        three(model)
        issues.lists.value += BOARD to issues.lists.value.getValue("assignee=me")
        assertEquals(ListLayout.List, model.state.value.choice.view.layout)

        assertEquals(ListKey.Done, model.key(Command.ToggleListBoard))
        assertEquals(ListLayout.Board, model.state.value.choice.view.layout)

        // Columns: In Progress holds 1; Todo holds 2 and 3.
        model.key(Command.SelectNext)
        assertEquals("1", model.state.value.cursor)
        model.key(Command.ColumnRight)
        assertEquals("2", model.state.value.cursor)
        model.key(Command.SelectNext)
        assertEquals("3", model.state.value.cursor)
        // Down stops at the foot of the column, where a list would go on to the next.
        model.key(Command.SelectNext)
        assertEquals("3", model.state.value.cursor)
        model.key(Command.ColumnLeft)
        assertEquals("1", model.state.value.cursor)

        model.key(Command.ToggleListBoard)
        assertEquals(ListLayout.List, model.state.value.choice.view.layout)
    }

    @Test
    fun aBoardAsksTheServerForTheOrderCardsWerePutInAndNothingElseOfItsLayout() = test { model ->
        three(model)
        issues.lists.value += BOARD to issues.lists.value.getValue("assignee=me")
        model.key(Command.ToggleListBoard)

        assertEquals(listOf("1", "2", "3"), model.state.value.order)
        assertEquals(ListView(ordering = Ordering.Manual), model.state.value.choice.view.served())
    }

    private fun TestScope.board(model: IssueListViewModel) {
        three(model)
        issues.lists.value += BOARD to issues.lists.value.getValue("assignee=me")
        model.key(Command.ToggleListBoard)
        assertEquals(listOf("In Progress", "Todo"), model.state.value.columns.map { it.name })
    }

    @Test
    fun aCardPutInAnotherColumnTakesItsStatusIsRankedThereAndCanBeUndone() = test { model ->
        board(model)
        val said = mutableListOf<Announcement>()
        backgroundScope.launch { announcements.all.collect { said += it } }

        model.moveCard(CardMove("1", "Todo", 1))

        assertEquals(listOf<Pair<String, IssueEdit>>("1" to IssueEdit.State("todo")), issues.editsBy)
        assertEquals(listOf("place 1 2,3 1"), actions.done)
        val toast = said.single()
        assertEquals("ENG-1 moved to Todo", toast.words)
        assertEquals("Undo", toast.action)

        toast.act()
        assertEquals("1" to IssueEdit.State("doing"), issues.editsBy.last())
        assertEquals("place 1  0", actions.done.last())
    }

    @Test
    fun aCardPutElsewhereInItsOwnColumnIsOnlyRanked() = test { model ->
        board(model)
        val said = mutableListOf<Announcement>()
        backgroundScope.launch { announcements.all.collect { said += it } }

        model.moveCard(CardMove("2", "Todo", 1))

        assertEquals(emptyList<Pair<String, IssueEdit>>(), issues.editsBy)
        assertEquals(listOf("place 2 3 1"), actions.done)
        assertEquals(emptyList<Announcement>(), said)
    }

    @Test
    fun shiftAndAnArrowMoveTheCardUnderTheCursor() = test { model ->
        board(model)
        model.key(Command.SelectNext)

        model.key(Command.MoveCardRight)

        assertEquals(listOf<Pair<String, IssueEdit>>("1" to IssueEdit.State("todo")), issues.editsBy)
        assertEquals(listOf("place 1 2,3 0"), actions.done)
    }

    @Test
    fun aCardThatCouldNotBeRankedIsSaidNotToHaveMoved() = test { model ->
        board(model)
        val said = mutableListOf<Announcement>()
        backgroundScope.launch { announcements.all.collect { said += it } }
        actions.failure = Failure.Unreachable

        model.moveCard(CardMove("1", "Todo", 0))

        assertEquals(listOf("The card was not moved"), said.map { it.words })
    }

    @Test
    fun aRowDroppedOnAnotherGroupTakesItsStatusUnrankedAndCanBeUndone() = test { model ->
        three(model)
        assertEquals(listOf("In Progress", "Todo"), model.state.value.sections.map { it.key })
        val said = mutableListOf<Announcement>()
        backgroundScope.launch { announcements.all.collect { said += it } }

        model.dropOnGroup("1", "Todo")

        assertEquals(listOf<Pair<String, IssueEdit>>("1" to IssueEdit.State("todo")), issues.editsBy)
        assertEquals(emptyList<String>(), actions.done)
        val toast = said.single()
        assertEquals("ENG-1 moved to Todo", toast.words)

        toast.act()
        assertEquals("1" to IssueEdit.State("doing"), issues.editsBy.last())
        assertEquals(emptyList<String>(), actions.done)
    }

    @Test
    fun aRowDroppedOnItsOwnGroupOrOnNoneChangesNothing() = test { model ->
        three(model)

        model.dropOnGroup("2", "Todo")
        model.dropOnGroup("1", "Nowhere")

        assertEquals(emptyList<Pair<String, IssueEdit>>(), issues.editsBy)
    }

    @Test
    fun aRowDroppedOnAnotherWithAltBecomesItsSubIssueAndCanBeUndone() = test { model ->
        three(model)
        val said = mutableListOf<Announcement>()
        backgroundScope.launch { announcements.all.collect { said += it } }

        model.adopt("1", "2")

        assertEquals(listOf<Pair<String, IssueEdit>>("1" to IssueEdit.Parent("2")), issues.editsBy)
        val toast = said.single()
        assertEquals("ENG-1 is now a sub-issue of ENG-2", toast.words)
        toast.act()
        assertEquals("1" to IssueEdit.Parent(null), issues.editsBy.last())

        model.adopt("2", "2")
        assertEquals(2, issues.editsBy.size)
    }

    private companion object {
        /** What the fake lists a board's list under: the order cards were put in by hand. */
        const val BOARD = "assignee=me&view=Status,Manual,All,true"
    }

    @Test
    fun theFiguresBesideTheListAreShownAndHiddenByTheirKey() = test { model ->
        assertEquals(false, model.state.value.insights)
        assertEquals(ListKey.Done, model.key(Command.ToggleInsights))
        assertEquals(true, model.state.value.insights)
        model.toggleInsights()
        assertEquals(false, model.state.value.insights)
    }
}
