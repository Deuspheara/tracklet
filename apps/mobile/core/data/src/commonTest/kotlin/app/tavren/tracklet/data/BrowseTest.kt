package app.tavren.tracklet.data

import app.tavren.tracklet.model.Change
import app.tavren.tracklet.model.Failure
import app.tavren.tracklet.model.Favorite
import app.tavren.tracklet.model.FavoriteKind
import app.tavren.tracklet.model.IssueQuery
import app.tavren.tracklet.model.NewIssue
import app.tavren.tracklet.model.PendingChange
import app.tavren.tracklet.model.ProjectInfo
import app.tavren.tracklet.model.ProjectStatus
import app.tavren.tracklet.model.SavedFilter
import app.tavren.tracklet.model.Shortcuts
import app.tavren.tracklet.model.TrackletException
import kotlin.test.Test
import kotlin.test.assertEquals
import kotlin.test.assertFailsWith
import kotlinx.coroutines.ExperimentalCoroutinesApi
import kotlinx.coroutines.flow.first
import kotlinx.coroutines.launch
import kotlinx.coroutines.test.advanceTimeBy
import kotlinx.coroutines.test.runCurrent
import kotlinx.coroutines.test.runTest

@OptIn(ExperimentalCoroutinesApi::class)
class BrowseTest {
    private val atlas = ProjectInfo("p", "Atlas", "", ProjectStatus.Planned)

    private fun App.browse() = DefaultBrowseRepository(api, places, fetches, watched, outbox)

    @Test
    fun whatWasReceivedOpensWithoutANetwork() = runTest {
        val app = App(this)
        app.api.projects = listOf(atlas)
        app.signIn()
        val browse = app.browse()
        assertEquals(null, browse.projects.first())

        browse.refreshProjects()
        app.api.failure = Failure.Unreachable

        assertEquals(listOf(atlas), browse.projects.first())
        assertFailsWith<TrackletException> { browse.refreshProjects(force = true) }
        assertEquals(listOf(atlas), browse.projects.first())
    }

    @Test
    fun aFreshListIsNotAskedForAgain() = runTest {
        val app = App(this)
        app.signIn()
        val browse = app.browse()
        app.api.asked.clear()

        browse.refreshProjects()
        browse.refreshProjects()
        browse.refreshViews()

        assertEquals(listOf("projects", "views"), app.api.asked)
    }

    private val team = Favorite(FavoriteKind.Team, "t", "Engineering")
    private val project = Favorite(FavoriteKind.Project, "p", "Atlas")

    @Test
    fun whatTheServerKeepsAtHandIsShown() = runTest {
        val app = App(this)
        app.api.shortcuts = Shortcuts(listOf(team), bar = "p")
        app.signIn()
        val browse = app.browse()
        backgroundScope.launch { browse.favorites.collect {} }
        runCurrent()

        assertEquals(listOf(team), browse.favorites.first())
        assertEquals("p", browse.pinned.first())
        // Known to the phone from now on, network or not.
        app.api.failure = Failure.Unreachable
        assertEquals(listOf(team), browse.favorites.first())
    }

    @Test
    fun whatIsKeptWithoutANetworkShowsAtOnceAndIsSentLater() = runTest {
        val app = App(this)
        app.signIn()
        val browse = app.browse()
        app.outbox.start()
        app.api.failure = Failure.Unreachable

        browse.toggleFavorite(team)
        browse.toggleFavorite(project)
        // Let go of under whatever it is called by then.
        browse.toggleFavorite(team.copy(name = "Eng"))
        browse.pin("p")
        runCurrent()

        assertEquals(listOf(project), browse.favorites.first())
        assertEquals("p", browse.pinned.first())

        app.api.failure = null
        app.api.asked.clear()
        app.outbox.retry()
        advanceTimeBy(60_000)
        runCurrent()

        assertEquals(Shortcuts(listOf(project), bar = "p"), app.api.shortcuts)
        assertEquals(
            listOf("set-favorite t true", "set-favorite p true", "set-favorite t false", "set-bar p"),
            app.api.asked.filter { it.startsWith("set-") }
        )
        browse.pin(null)
        runCurrent()
        assertEquals(null, browse.pinned.first())
        assertEquals(null, app.api.shortcuts.bar)
    }

    @Test
    fun aDraftIsNotGuessedIntoASavedViewsList() {
        val draft = NewIssue(id = "n", title = "New", teamId = "team")
        val pending = listOf(PendingChange("1", Change.CreateIssue(draft), 0))
        val view = IssueQuery(team = "team", saved = SavedFilter("v", "{}"))

        assertEquals(emptyList(), overlaid(null, view, pending, "me", null).issues)
        assertEquals(listOf("n"), overlaid(null, IssueQuery(team = "team"), pending, "me", null).issues.map { it.id })
    }
}
