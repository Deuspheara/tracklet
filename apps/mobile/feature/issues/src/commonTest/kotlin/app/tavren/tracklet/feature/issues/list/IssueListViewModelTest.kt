package app.tavren.tracklet.feature.issues.list

import app.tavren.tracklet.data.IssueList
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
import app.tavren.tracklet.model.ListView
import app.tavren.tracklet.model.MyIssuesFilter
import app.tavren.tracklet.model.Priority
import app.tavren.tracklet.model.SavedFilter
import app.tavren.tracklet.model.SavedView
import app.tavren.tracklet.model.StateKind
import app.tavren.tracklet.presentation.IssueProperty
import kotlin.test.AfterTest
import kotlin.test.BeforeTest
import kotlin.test.Test
import kotlin.test.assertEquals
import kotlin.test.assertNull
import kotlin.test.assertTrue
import kotlinx.coroutines.CompletableDeferred
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.ExperimentalCoroutinesApi
import kotlinx.coroutines.flow.launchIn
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

    @BeforeTest
    fun main() = Dispatchers.setMain(dispatcher)

    @AfterTest
    fun reset() = Dispatchers.resetMain()

    private fun test(subject: ListSubject = ListSubject.Mine, body: suspend TestScope.(IssueListViewModel) -> Unit) =
        runTest(dispatcher) {
            val model = IssueListViewModel(subject, ListSources(issues, FakeDirectory(), FakeSession(), browse))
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
    fun aViewThatIsGoneSaysSo() {
        browse.views.value = emptyList()
        test(ListSubject.View("v")) { model ->
            assertTrue(model.state.value.missing)
            assertTrue("views" in browse.refreshed)
            assertEquals(emptyList(), issues.refreshed)
        }
    }
}
