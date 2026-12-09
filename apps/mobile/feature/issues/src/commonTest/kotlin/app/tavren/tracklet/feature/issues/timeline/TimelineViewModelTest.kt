package app.tavren.tracklet.feature.issues.timeline

import app.tavren.tracklet.data.Announcements
import app.tavren.tracklet.data.TimelineRepository
import app.tavren.tracklet.feature.issues.FakeBrowse
import app.tavren.tracklet.feature.issues.FakeDirectory
import app.tavren.tracklet.model.Failure
import app.tavren.tracklet.model.Milestone
import app.tavren.tracklet.model.ProjectInfo
import app.tavren.tracklet.model.ProjectStatus
import app.tavren.tracklet.model.TrackletException
import app.tavren.tracklet.presentation.TimelineZoom
import app.tavren.tracklet.presentation.WallClock
import kotlin.test.AfterTest
import kotlin.test.BeforeTest
import kotlin.test.Test
import kotlin.test.assertEquals
import kotlin.test.assertNull
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.ExperimentalCoroutinesApi
import kotlinx.coroutines.flow.launchIn
import kotlinx.coroutines.test.TestScope
import kotlinx.coroutines.test.UnconfinedTestDispatcher
import kotlinx.coroutines.test.resetMain
import kotlinx.coroutines.test.runTest
import kotlinx.coroutines.test.setMain

private class FakeTimeline : TimelineRepository {
    val moved = mutableListOf<Triple<String, Long, Long>>()
    var failure: Failure? = null

    override suspend fun milestones() = listOf(Milestone("m", "a", "Beta", 20_800))

    override suspend fun setDates(projectId: String, startOn: Long, targetOn: Long) {
        failure?.let { throw TrackletException(it) }
        moved += Triple(projectId, startOn, targetOn)
    }
}

@OptIn(ExperimentalCoroutinesApi::class)
class TimelineViewModelTest {
    private val dispatcher = UnconfinedTestDispatcher()
    private val browse = FakeBrowse()
    private val timeline = FakeTimeline()
    private val announcements = Announcements()

    // 2026-12-06, a day counted since 1970-01-01.
    private val today = 20_798L

    private fun project(id: String, start: Long?, target: Long?) =
        ProjectInfo(id, "Project $id", "", ProjectStatus.Planned, startOn = start, targetOn = target)

    @BeforeTest
    fun main() = Dispatchers.setMain(dispatcher)

    @AfterTest
    fun reset() = Dispatchers.resetMain()

    private fun test(body: suspend TestScope.(TimelineViewModel) -> Unit) = runTest(dispatcher) {
        val model =
            TimelineViewModel(browse, FakeDirectory(), timeline, announcements, WallClock(now = { today * DAY }))
        model.state.launchIn(backgroundScope)
        body(model)
    }

    @Test
    fun projectsAreWaitedForThenShownWithAndWithoutDates() = test { model ->
        assertEquals(true, model.state.value.loading)
        browse.projects.value = listOf(project("b", null, null), project("a", 20_800, 20_830))
        assertEquals(false, model.state.value.loading)
        assertEquals(listOf("a"), model.state.value.rows.dated.map { it.id })
        assertEquals(listOf("b"), model.state.value.rows.undated.map { it.id })
        assertEquals(today, model.state.value.today)
    }

    @Test
    fun zoomAndSelectionAreKept() = test { model ->
        browse.projects.value = listOf(project("a", 20_800, 20_830))
        model.zoom(TimelineZoom.Year)
        model.select("a")
        assertEquals(TimelineZoom.Year, model.state.value.zoom)
        assertEquals("a", model.state.value.project?.id)
        model.select(null)
        assertNull(model.state.value.project)
    }

    @Test
    fun datesAreSentToTheServer() = test { model ->
        model.setDates("a", 10, 20)
        assertEquals(listOf(Triple("a", 10L, 20L)), timeline.moved)
    }

    @Test
    fun aRefusedChangeIsToldAndNothingElse() = test { model ->
        timeline.failure = Failure.Unreachable
        model.setDates("a", 10, 20)
        assertEquals(emptyList(), timeline.moved)
    }

    @Test
    fun aFailureIsShownWhenNothingCameYet() = test { model ->
        browse.failure = Failure.Unreachable
        model.refresh()
        assertEquals(Failure.Unreachable, model.state.value.failure)
    }
}

private const val DAY = 86_400_000L
