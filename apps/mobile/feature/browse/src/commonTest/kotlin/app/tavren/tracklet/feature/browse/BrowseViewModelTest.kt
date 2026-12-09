package app.tavren.tracklet.feature.browse

import app.tavren.tracklet.data.Announcements
import app.tavren.tracklet.model.Failure
import app.tavren.tracklet.model.Favorite
import app.tavren.tracklet.model.FavoriteKind
import app.tavren.tracklet.model.NewProject
import app.tavren.tracklet.model.ProjectStatus
import kotlin.test.AfterTest
import kotlin.test.BeforeTest
import kotlin.test.Test
import kotlin.test.assertEquals
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.ExperimentalCoroutinesApi
import kotlinx.coroutines.launch
import kotlinx.coroutines.test.TestScope
import kotlinx.coroutines.test.UnconfinedTestDispatcher
import kotlinx.coroutines.test.resetMain
import kotlinx.coroutines.test.runTest
import kotlinx.coroutines.test.setMain

@OptIn(ExperimentalCoroutinesApi::class)
class BrowseViewModelTest {
    private val browse = FakeBrowse()
    private val directory = FakeDirectory()
    private val announcements = Announcements()

    @BeforeTest
    fun setUp() = Dispatchers.setMain(UnconfinedTestDispatcher())

    @AfterTest
    fun tearDown() = Dispatchers.resetMain()

    private fun TestScope.watching(section: BrowseSection): BrowseViewModel {
        val model = BrowseViewModel(section, browse, directory, announcements)
        backgroundScope.launch(UnconfinedTestDispatcher(testScheduler)) { model.state.collect {} }
        return model
    }

    private fun BrowseViewModel.named() = state.value.groups.map { group ->
        group.name to group.rows.map { "${it.target.name} ${it.detail}".trim() }
    }

    @Test
    fun aProjectIsMadeAsItWasFilledIn() = runTest {
        val project = NewProject("Delta", "", ProjectStatus.Planned, null, 20_000, null, "#5f64d5")

        watching(BrowseSection.Projects).create(project)

        assertEquals(listOf(project), browse.created)
    }

    @Test
    fun projectsStandUnderTheirStatusWithWhatIsUnderWayFirst() = runTest {
        browse.projects.value = projects

        val model = watching(BrowseSection.Projects)

        assertEquals(
            listOf(
                "In Progress" to listOf("Beacon 4/4"),
                "Planned" to listOf("Atlas 3/12"),
                "Completed" to listOf("Compass")
            ),
            model.named()
        )
    }

    @Test
    fun arrangingATableLeavesTheNarrowListAsItWas() = runTest {
        browse.projects.value = projects
        val model = watching(BrowseSection.Projects)

        model.arrange(ProjectArrangement(ProjectGrouping.None, statuses = setOf(ProjectStatus.Planned)))

        val state = model.state.value
        assertEquals(listOf("Atlas"), state.arranged.single().rows.map { it.target.name })
        assertEquals(listOf("In Progress", "Planned", "Completed"), state.groups.map { it.name })
    }

    @Test
    fun viewsSayWhoseTheyAre() = runTest {
        browse.views.value = views

        val model = watching(BrowseSection.Views)

        assertEquals(listOf("" to listOf("Mine this week Personal", "Triage ENG")), model.named())
    }

    @Test
    fun teamsAreListedByName() = runTest {
        val model = watching(BrowseSection.Teams)

        assertEquals(listOf("" to listOf("Design DES", "Engineering ENG")), model.named())
    }

    @Test
    fun whatIsKeptAtHandGoesByTheNameItHasNow() = runTest {
        browse.favorites.value = listOf(
            Favorite(FavoriteKind.Project, "p1", "Old name"),
            Favorite(FavoriteKind.Issue, "i", "ENG-1: Kept title")
        )

        val model = watching(BrowseSection.Favorites)

        assertEquals(listOf("" to listOf("Atlas", "ENG-1: Kept title")), model.named())
        assertEquals(false, model.state.value.loading)
    }

    @Test
    fun aListNotReceivedYetIsLoadingUntilItFails() = runTest {
        browse.failure = Failure.Unreachable

        val model = watching(BrowseSection.Projects)
        assertEquals(true, model.state.value.loading)

        model.refresh()

        assertEquals(false, model.state.value.loading)
        assertEquals(Failure.Unreachable, model.state.value.failure)
        assertEquals(listOf("projects true"), browse.refreshed)
    }
}
